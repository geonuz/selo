use crate::store::{AnalysisRow, ProjectRow};
use crate::view::{reason_key, AnalysisSummary, DecisionCounts, PhotoView};
use crate::{now_ms, Engine, EngineError, ProjectState, Result, ANALYSIS_EDGE, THUMB_EDGE};
use cull_types::{
    final_decision, ExifInfo, FaceObservation, FileKind, FinalDecision, MlObservations, NormRect, PhotoAsset,
    Precision, Progress, SourceFile, Stage, TechnicalMetrics,
};
use image::RgbImage;
use parking_lot::Mutex;
use serde::Serialize;
use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const EYE_OPEN_THRESHOLD: f32 = 0.5;
const METRICS_ONLY: &str = "metrics-only";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DecisionMove {
    id: String,
    thumb_url: String,
    from: FinalDecision,
    to: FinalDecision,
}

struct Step<'a> {
    stage: Stage,
    done: u32,
    total: u32,
    session_done: u32,
    session_total: u32,
    counts: Option<DecisionCounts>,
    moves: Option<&'a [DecisionMove]>,
}

impl Step<'_> {
    fn at(stage: Stage) -> Self {
        Step { stage, done: 0, total: 0, session_done: 0, session_total: 0, counts: None, moves: None }
    }
}

struct Run<'a> {
    todo: &'a [(PhotoAsset, Need)],
    models: Option<&'a cull_ml::ModelSet>,
    maximum: Option<&'a cull_ml::MaximumModels>,
    precision: Precision,
    models_id: &'a str,
    started: Instant,
}

fn move_priority(from: FinalDecision, to: FinalDecision) -> u8 {
    use FinalDecision::*;
    match (from, to) {
        (Selected, Alternative) | (Alternative, Selected) => 0,
        (_, Selected) => 1,
        (Selected, _) => 2,
        (_, Alternative) => 3,
        _ => 4,
    }
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| EngineError::io(parent, e))?;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("tmp{}.{seq}", std::process::id()));
    if let Err(e) = std::fs::write(&tmp, bytes) {
        let _ = std::fs::remove_file(&tmp);
        return Err(EngineError::io(&tmp, e));
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(EngineError::io(path, e));
    }
    Ok(())
}

pub fn face_focus_region(f: &FaceObservation) -> NormRect {
    let b = f.bbox;
    NormRect { x: b.x + b.w * 0.15, y: b.y + b.h * 0.15, w: b.w * 0.7, h: b.h * 0.55 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    Full,
    ThumbOnly,
}

fn work_to_do(
    assets: &[PhotoAsset],
    analyses: &HashMap<String, AnalysisRow>,
    models_id: &str,
) -> Vec<(PhotoAsset, Need)> {
    assets
        .iter()
        .filter_map(|a| {
            let need = match analyses.get(&a.id) {
                Some(r)
                    if r.file_size == a.primary.size
                        && r.file_mtime == a.primary.modified_ms
                        && r.metrics.is_some()
                        && r.models == models_id =>
                {
                    if r.thumb_path.as_ref().is_some_and(|p| p.exists()) {
                        return None;
                    }
                    Need::ThumbOnly
                }
                _ => Need::Full,
            };
            Some((a.clone(), need))
        })
        .collect()
}

fn analysed_in_run(todo: &[(PhotoAsset, Need)], analyses: &HashMap<String, AnalysisRow>, since_ms: i64) -> u32 {
    todo.iter()
        .filter(|(_, need)| *need == Need::Full)
        .filter(|(a, _)| analyses.get(&a.id).is_some_and(|r| r.metrics.is_some() && r.analyzed_at >= since_ms))
        .count() as u32
}

struct Decoded {
    preview: cull_decode::DecodedPreview,
    file: SourceFile,
}

fn decode(asset: &PhotoAsset) -> std::result::Result<Decoded, cull_decode::DecodeError> {
    match cull_decode::load_preview(&asset.primary, ANALYSIS_EDGE) {
        Ok(p) => Ok(Decoded { preview: p, file: asset.primary.clone() }),
        Err(e) => {
            for c in asset.companions.iter().filter(|c| c.kind != FileKind::Raw) {
                if let Ok(p) = cull_decode::load_preview(c, ANALYSIS_EDGE) {
                    return Ok(Decoded { preview: p, file: c.clone() });
                }
            }
            Err(e)
        }
    }
}

fn thumb_path(engine: &Engine, project_id: &str, photo_id: &str) -> std::path::PathBuf {
    engine.project_cache_dir(project_id).join(format!("{photo_id}.t.jpg"))
}

fn write_thumb(engine: &Engine, project_id: &str, photo_id: &str, img: &image::RgbImage) -> Option<std::path::PathBuf> {
    let small = cull_decode::resize_long_edge(img, THUMB_EDGE);
    let path = thumb_path(engine, project_id, photo_id);
    match write_atomic(&path, &cull_decode::encode_jpeg(&small, 82)) {
        Ok(()) => Some(path),
        Err(e) => {
            log::warn!("thumbnail write failed: {e}");
            None
        }
    }
}

/// An unplugged drive or a locked file must not erase earlier results.
fn failed_row(
    asset: &PhotoAsset,
    models: &str,
    err: String,
    state: &Mutex<ProjectState>,
    exif: impl FnOnce() -> Option<ExifInfo>,
) -> AnalysisRow {
    let previous = state.lock().analyses.get(&asset.id).filter(|r| r.metrics.is_some()).cloned();
    if let Some(mut row) = previous {
        log::warn!("{}: {err}; previous analysis kept", asset.rel_path);
        row.thumb_path = row.thumb_path.filter(|p| p.exists());
        return row;
    }
    AnalysisRow {
        photo_id: asset.id.clone(),
        file_size: asset.primary.size,
        file_mtime: asset.primary.modified_ms,
        models: models.to_string(),
        exif: exif(),
        metrics: None,
        faces: Vec::new(),
        aesthetic: None,
        embedding: None,
        search_embedding: None,
        subject: None,
        thumb_path: None,
        error: Some(err),
        duration_ms: 0,
        analyzed_at: now_ms(),
    }
}

const MEASURED_FACES: usize = 8;

pub fn analyze_image_with_detail(
    img: &RgbImage,
    models: Option<&cull_ml::ModelSet>,
    maximum: Option<&cull_ml::MaximumModels>,
    detail: &dyn Fn(u32) -> Option<RgbImage>,
) -> (TechnicalMetrics, MlObservations, Option<String>) {
    let metrics = cull_analysis::compute_metrics(img);
    let cell: OnceCell<Option<RgbImage>> = OnceCell::new();
    let get = |long: u32| cell.get_or_init(|| detail(long)).as_ref();
    let (mut ml, warning) = match models {
        Some(m) => {
            match maximum.map_or_else(|| m.analyze_with_detail(img, &get), |x| m.analyze_maximum(x, img, &get)) {
                Ok(ml) => (ml, None),
                Err(e) => (MlObservations::default(), Some(format!("ml: {e}"))),
            }
        }
        None => (MlObservations::default(), None),
    };
    if let Some(subject) = ml.subject.as_mut() {
        let (focus, over) = cull_analysis::subject_measures(img, subject);
        subject.sharpness = focus;
        subject.ev_over = over;
    }
    let ratio = |w: u32, h: u32| w as f32 / h.max(1) as f32;
    let fine = cell.get().and_then(Option::as_ref).filter(|d| {
        d.width() > img.width() && (ratio(d.width(), d.height()) / ratio(img.width(), img.height()) - 1.0).abs() < 0.01
    });
    let focus_img;
    let focus_src = if img.width().max(img.height()) >= 2 * crate::ANALYSIS_EDGE {
        focus_img = cull_decode::resize_long_edge(img, img.width().max(img.height()) / 2);
        &focus_img
    } else {
        img
    };
    let to_1440 = 1440.0 / img.width().max(img.height()).max(1) as f32;
    for (k, face) in ml.faces.iter_mut().enumerate() {
        if face.sharpness.is_none() {
            let iod = {
                let [r, l] = [face.landmarks[0], face.landmarks[1]];
                (((l.x - r.x) * img.width() as f32).powi(2) + ((l.y - r.y) * img.height() as f32).powi(2)).sqrt()
            };
            let src = match fine {
                Some(d) if iod * to_1440 < cull_analysis::EYE_FOCUS_IOD_PX => d,
                _ => img,
            };
            face.sharpness = cull_analysis::eye_sharpness(src, face)
                .or_else(|| Some(cull_analysis::region_sharpness(focus_src, face_focus_region(face))));
        }
        if k < MEASURED_FACES {
            if let Some((median, clipped)) = cull_analysis::skin_exposure(img, face) {
                face.skin_luma = Some(median);
                face.skin_clipped = Some(clipped);
            }
        }
    }
    (metrics, ml, warning)
}

pub fn load_detail(asset: &PhotoAsset, preview_long: u32, long_edge: u32) -> Option<RgbImage> {
    let twins = asset.companions.iter().filter(|c| c.kind == FileKind::Jpeg);
    for file in std::iter::once(&asset.primary).chain(twins) {
        if let Ok(d) = cull_decode::load_preview(file, long_edge) {
            if d.image.width().max(d.image.height()) as f32 >= 1.25 * preview_long as f32 {
                return Some(d.image);
            }
        }
    }
    None
}

/// Totals of the photos of the shoot, once decided.
fn summarise(st: &ProjectState, project_id: &str, duration: Duration, precision: Precision) -> AnalysisSummary {
    let mut reasons: BTreeMap<String, u32> = BTreeMap::new();
    let mut failed = 0;
    for a in &st.assets {
        failed += u32::from(st.analyses.get(&a.id).is_some_and(|r| r.metrics.is_none()));
        for r in st.assessments.get(&a.id).iter().flat_map(|x| &x.reasons) {
            *reasons.entry(reason_key(*r)).or_default() += 1;
        }
    }
    AnalysisSummary {
        project_id: project_id.to_string(),
        analyzed: st.analyzed_count(),
        failed,
        duration_ms: duration.as_millis() as u64,
        counts: st.counts(),
        reasons,
        groups: st.groups.len() as u32,
        precision,
    }
}

pub(crate) struct AnalysisJob<'a> {
    pub(crate) engine: &'a Arc<Engine>,
    pub(crate) project: ProjectRow,
    pub(crate) cancel: Arc<AtomicBool>,
}

impl AnalysisJob<'_> {
    fn emit_progress(&self, started: Instant, step: Step) {
        let Step { stage, done, total, session_done, session_total, counts, moves } = step;
        let elapsed = started.elapsed().as_secs_f32().max(0.001);
        let rate = session_done as f32 / elapsed;
        let remaining = session_total.saturating_sub(session_done);
        let eta = (rate > 0.0 && remaining > 0).then(|| (remaining as f32 / rate * 1000.0) as u64);
        let p = Progress { stage, done, total, current: None, photos_per_second: rate, eta_ms: eta };
        let mut v = serde_json::to_value(p).unwrap_or_default();
        v["projectId"] = self.project.id.clone().into();
        if let Some(c) = counts {
            v["counts"] = serde_json::to_value(c).unwrap_or_default();
        }
        if let Some(m) = moves {
            if !m.is_empty() {
                v["moves"] = serde_json::to_value(m).unwrap_or_default();
            }
        }
        self.engine.events().emit("analysis-progress", v);
    }

    fn wants_maximum(&self) -> bool {
        self.engine.settings.read().precision == Precision::Maximum
    }

    pub(crate) fn run(self) -> Result<AnalysisSummary> {
        let _awake = crate::system::KeepAwake::new("selo: analysing photos");
        let engine = self.engine;
        let pid = self.project.id.clone();
        let started = Instant::now();
        let started_ms = now_ms();
        let state = engine.state(&pid)?;

        self.emit_progress(started, Step::at(Stage::Scanning));
        let assets = engine.scan_project(&pid, &self.project.root_path, self.project.recursive)?;
        engine.store.lock().sync_photos(&pid, &assets)?;
        {
            let mut st = state.lock();
            st.assets = engine.store.lock().photos(&pid)?;
        }

        let models = engine.models();
        let wants_maximum = models.is_some() && self.wants_maximum();
        if wants_maximum && engine.maximum_ready() {
            self.emit_progress(started, Step::at(Stage::Loading));
        }
        let maximum = if wants_maximum { engine.maximum_models() } else { None };
        let precision = if maximum.is_some() { Precision::Maximum } else { Precision::Standard };
        let models_id = match (&models, &maximum) {
            (Some(m), Some(x)) => m.models_id_maximum(x),
            (Some(m), None) => m.models_id(),
            (None, _) => METRICS_ONLY.to_string(),
        };
        let todo = {
            let st = state.lock();
            work_to_do(&st.assets, &st.analyses, &models_id)
        };
        log::info!("analysis of {pid}: {} photo(s) to process, models {models_id}", todo.len());

        let run = Run {
            todo: &todo,
            models: models.as_deref(),
            maximum: maximum.as_deref(),
            precision,
            models_id: &models_id,
            started,
        };
        let result = self.analyse(&state, &run);
        drop(maximum);
        engine.release_maximum_models();
        if let Ok(summary) = &result {
            let photos = analysed_in_run(&todo, &state.lock().analyses, started_ms);
            if photos > 0 {
                let saved =
                    engine.store.lock().save_run(&pid, photos, summary.duration_ms, summary.precision, now_ms());
                if let Err(e) = saved {
                    log::warn!("analysis run not saved: {e}");
                }
            }
        }
        result
    }

    fn analyse(&self, state: &Mutex<ProjectState>, run: &Run) -> Result<AnalysisSummary> {
        let &Run { todo, models, maximum, precision, models_id, started } = run;
        let engine = self.engine;
        let pid = self.project.id.as_str();
        let session_total = todo.len() as u32;
        let (project_total, already_done, initial_counts) = {
            let st = state.lock();
            let pt = st.assets.len() as u32;
            let done0 = pt.saturating_sub(session_total);
            (pt.max(session_total), done0, (done0 > 0).then(|| st.counts()))
        };
        if already_done > 0 {
            self.emit_progress(
                started,
                Step {
                    done: already_done,
                    total: project_total,
                    session_total,
                    counts: initial_counts,
                    ..Step::at(Stage::Analyzing)
                },
            );
        }
        // A RAW with a sidecar keeps the ratings another tool wrote there.
        let with_sidecar: HashSet<&str> =
            todo.iter().filter(|(a, _)| a.xmp_sidecar.is_some()).map(|(a, _)| a.id.as_str()).collect();
        let threads = match maximum {
            Some(x) => engine.worker_threads().min(x.max_workers()),
            None => engine.worker_threads(),
        };
        let background = engine.settings.read().background;
        if let Some(m) = models {
            m.prepare_for(threads, precision);
        }
        if let Some(x) = maximum {
            x.prepare(threads);
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("cull-worker-{i}"))
            .start_handler(move |_| crate::system::set_worker_priority(background))
            .build()
            .map_err(|e| EngineError::Remote { code: "threads".into(), message: e.to_string() })?;

        let (tx, rx) = crossbeam_channel::bounded::<AnalysisRow>(512);
        std::thread::scope(|scope| -> Result<()> {
            let next_idx = AtomicUsize::new(0);
            scope.spawn(move || {
                pool.broadcast(|_| {
                    let tx = tx.clone();
                    loop {
                        if self.cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        let Some((asset, need)) = todo.get(idx) else {
                            break;
                        };
                        let row = std::panic::catch_unwind(AssertUnwindSafe(|| {
                            self.process(asset, *need, models, maximum, models_id, state)
                        }))
                        .unwrap_or_else(|_| {
                            log::error!("analysis of {} panicked", asset.rel_path);
                            failed_row(asset, models_id, "internal error".into(), state, || None)
                        });
                        if tx.send(row).is_err() {
                            break;
                        }
                    }
                });
                drop(tx);
            });

            let mut session_done = 0u32;
            let mut batch: Vec<AnalysisRow> = Vec::new();
            let mut pending_views: Vec<String> = Vec::new();
            let mut last_flush = Instant::now();
            let mut last_decide = Instant::now() - Duration::from_secs(2);
            let mut prev_decisions: HashMap<String, FinalDecision> = {
                let st = state.lock();
                st.assets
                    .iter()
                    .filter_map(|a| {
                        let assessment = st.assessments.get(&a.id)?;
                        let mark = st.marks.get(&a.id).cloned().unwrap_or_default();
                        Some((a.id.clone(), final_decision(Some(assessment.verdict), &mark)))
                    })
                    .collect()
            };
            let mut failure: Option<EngineError> = None;
            loop {
                let msg = rx.recv_timeout(Duration::from_millis(200));
                let disconnected = matches!(msg, Err(crossbeam_channel::RecvTimeoutError::Disconnected));
                if failure.is_some() {
                    // Keep receiving: a worker blocked on a full channel would never stop.
                    if disconnected {
                        break;
                    }
                    continue;
                }
                if let Ok(row) = msg {
                    session_done += 1;
                    pending_views.push(row.photo_id.clone());
                    batch.push(row);
                }
                let flush_due = batch.len() >= 64 || last_flush.elapsed() > Duration::from_millis(400);
                let has_work = !batch.is_empty() || (disconnected && !pending_views.is_empty());
                if (flush_due || disconnected) && has_work {
                    let seeded = if batch.is_empty() {
                        Vec::new()
                    } else {
                        let from_camera = |id: &str| !with_sidecar.contains(id);
                        match engine.store.lock().save_analyses(pid, &batch, from_camera, now_ms()) {
                            Ok(seeded) => seeded,
                            Err(e) => {
                                log::error!("analysis results not saved: {e}");
                                self.cancel.store(true, Ordering::Relaxed);
                                failure = Some(e);
                                continue;
                            }
                        }
                    };
                    let mut st = state.lock();
                    for row in batch.drain(..) {
                        st.analyses.insert(row.photo_id.clone(), row);
                    }
                    for (id, mark) in seeded {
                        st.marks.entry(id).or_insert(mark);
                    }
                    let decide_interval = match st.analyses.len() {
                        0..=499 => Duration::from_millis(850),
                        500..=1499 => Duration::from_millis(2000),
                        _ => Duration::from_millis(4000),
                    };
                    let decided_now = last_decide.elapsed() > decide_interval || disconnected;
                    let mut live_counts = None;
                    let mut moves: Vec<DecisionMove> = Vec::new();
                    let mut emitted_views: Vec<PhotoView> = Vec::new();
                    if decided_now {
                        st.decide(&self.project.settings, self.project.target_count);
                        last_decide = Instant::now();
                        live_counts = Some(st.counts());
                        let mut changed: Vec<(u8, DecisionMove)> = Vec::new();
                        for a in &st.assets {
                            let Some(assessment) = st.assessments.get(&a.id) else { continue };
                            let mark = st.marks.get(&a.id).cloned().unwrap_or_default();
                            let next = final_decision(Some(assessment.verdict), &mark);
                            if let Some(&prev) = prev_decisions.get(&a.id) {
                                if prev != next {
                                    if let Some(thumb) = st.analyses.get(&a.id).and_then(|r| r.thumb_path.as_ref()) {
                                        changed.push((
                                            move_priority(prev, next),
                                            DecisionMove {
                                                id: a.id.clone(),
                                                thumb_url: engine.url_for(thumb),
                                                from: prev,
                                                to: next,
                                            },
                                        ));
                                    }
                                }
                            }
                            prev_decisions.insert(a.id.clone(), next);
                        }
                        changed.sort_by_key(|(prio, _)| *prio);
                        moves = changed.into_iter().take(3).map(|(_, m)| m).collect();

                        let ids: HashSet<String> = pending_views.drain(..).collect();
                        emitted_views = st
                            .assets
                            .iter()
                            .filter(|a| ids.contains(&a.id))
                            .map(|a| engine.photo_view(&st, a))
                            .collect();
                    }
                    drop(st);
                    for view in emitted_views {
                        engine.events().emit("analysis-photo", serde_json::json!({ "projectId": pid, "photo": view }));
                    }
                    last_flush = Instant::now();
                    self.emit_progress(
                        started,
                        Step {
                            done: already_done + session_done,
                            total: project_total,
                            session_done,
                            session_total,
                            counts: live_counts,
                            moves: (!moves.is_empty()).then_some(moves.as_slice()),
                            ..Step::at(Stage::Analyzing)
                        },
                    );
                }
                if disconnected {
                    break;
                }
            }
            failure.map_or(Ok(()), Err)
        })?;

        let cancelled = self.cancel.load(Ordering::Relaxed);
        self.emit_progress(
            started,
            Step {
                done: project_total,
                total: project_total,
                session_done: session_total,
                session_total,
                ..Step::at(Stage::Grouping)
            },
        );
        let latest = engine.store.lock().project(pid)?.unwrap_or_else(|| self.project.clone());
        let (summary, cached_summary) = {
            let mut st = state.lock();
            st.decide(&latest.settings, latest.target_count);
            (summarise(&st, pid, started.elapsed(), precision), st.cached_summary())
        };
        let analyzed_at = if !cancelled { Some(now_ms()) } else { None };
        let new_precision = if summary.analyzed > 0 { Some(precision) } else { None };
        {
            let store = engine.store.lock();
            store.finish_analysis(pid, analyzed_at, new_precision)?;
            store.save_project_summary(pid, Some(&cached_summary))?;
        }
        engine.invalidate_cache_size();
        self.emit_progress(
            started,
            Step {
                done: project_total,
                total: project_total,
                session_done: session_total,
                session_total,
                counts: Some(summary.counts),
                ..Step::at(Stage::Done)
            },
        );
        engine.events().emit("analysis-done", serde_json::to_value(&summary)?);
        Ok(summary)
    }

    fn process(
        &self,
        asset: &PhotoAsset,
        need: Need,
        models: Option<&cull_ml::ModelSet>,
        maximum: Option<&cull_ml::MaximumModels>,
        models_id: &str,
        state: &Mutex<ProjectState>,
    ) -> AnalysisRow {
        let t0 = Instant::now();
        let decoded = match decode(asset) {
            Ok(d) => d,
            Err(e) => {
                return failed_row(asset, models_id, e.to_string(), state, || {
                    cull_decode::read_exif(&asset.primary.path).ok()
                })
            }
        };
        let thumb = write_thumb(self.engine, &self.project.id, &asset.id, &decoded.preview.image);
        if need == Need::ThumbOnly {
            if let Some(mut row) = state.lock().analyses.get(&asset.id).cloned() {
                row.thumb_path = thumb;
                return row;
            }
        }
        let mut exif = decoded.preview.exif.clone();
        if decoded.file.path != asset.primary.path {
            if let Ok(e) = cull_decode::read_exif(&asset.primary.path) {
                exif = e;
            }
        }
        if exif.width.is_none() {
            exif.width = Some(decoded.preview.source_width);
            exif.height = Some(decoded.preview.source_height);
        }
        let preview_long = decoded.preview.image.width().max(decoded.preview.image.height());
        let detail = |long: u32| load_detail(asset, preview_long, long);
        let (metrics, ml, warning) = analyze_image_with_detail(&decoded.preview.image, models, maximum, &detail);
        AnalysisRow {
            photo_id: asset.id.clone(),
            file_size: asset.primary.size,
            file_mtime: asset.primary.modified_ms,
            // Without a model name the next analysis tries this photo again.
            models: if warning.is_some() { String::new() } else { models_id.to_string() },
            exif: Some(exif),
            metrics: Some(metrics),
            embedding: ml.embedding,
            search_embedding: ml.search_embedding,
            subject: ml.subject,
            faces: ml.faces,
            aesthetic: ml.aesthetic,
            thumb_path: thumb,
            error: warning,
            duration_ms: t0.elapsed().as_millis() as u64,
            analyzed_at: now_ms(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn asset(id: &str, size: u64) -> PhotoAsset {
        PhotoAsset {
            id: id.into(),
            rel_path: format!("{id}.jpg"),
            stem: id.into(),
            primary: SourceFile {
                path: PathBuf::from(format!("{id}.jpg")),
                kind: FileKind::Jpeg,
                size,
                modified_ms: 1,
            },
            companions: vec![],
            xmp_sidecar: None,
        }
    }

    fn row(id: &str, size: u64, models: &str, measured: bool) -> AnalysisRow {
        AnalysisRow {
            photo_id: id.into(),
            file_size: size,
            file_mtime: 1,
            models: models.into(),
            exif: None,
            metrics: measured.then(TechnicalMetrics::default),
            faces: vec![],
            aesthetic: None,
            embedding: None,
            search_embedding: None,
            subject: None,
            thumb_path: None,
            error: (!measured).then(|| "unreadable".into()),
            duration_ms: 1,
            analyzed_at: 1,
        }
    }

    #[test]
    fn only_new_or_changed_photos_are_analysed_again() {
        let assets = vec![
            asset("new", 10),
            asset("done", 10),
            asset("changed", 20),
            asset("failed", 10),
            asset("old", 10),
            asset("no-ml", 10),
        ];
        let analyses: HashMap<String, AnalysisRow> = [
            row("done", 10, "m2", true),
            row("changed", 10, "m2", true),
            row("failed", 10, "m2", false),
            row("old", 10, "m1", true),
            row("no-ml", 10, "", true),
        ]
        .into_iter()
        .map(|r| (r.photo_id.clone(), r))
        .collect();
        let todo = work_to_do(&assets, &analyses, "m2");
        let needs: Vec<(&str, Need)> = todo.iter().map(|(a, n)| (a.id.as_str(), *n)).collect();
        assert_eq!(
            needs,
            [
                ("new", Need::Full),
                ("done", Need::ThumbOnly),
                ("changed", Need::Full),
                ("failed", Need::Full),
                ("old", Need::Full),
                ("no-ml", Need::Full)
            ]
        );
        let mut after = analyses.clone();
        for id in ["changed", "old"] {
            after.get_mut(id).unwrap().analyzed_at = 5;
        }
        assert_eq!(analysed_in_run(&todo, &after, 5), 2);
        assert_eq!(analysed_in_run(&todo, &analyses, 5), 0);
    }

    #[test]
    fn the_summary_counts_measured_and_failed_photos() {
        let mut st = ProjectState {
            assets: vec![asset("measured", 1), asset("failed", 1), asset("waiting", 1)],
            ..Default::default()
        };
        for r in [row("measured", 1, "m", true), row("failed", 1, "m", false)] {
            st.analyses.insert(r.photo_id.clone(), r);
        }
        st.decide(&cull_types::CullSettings::default(), None);
        let reasons = st.assessments["measured"].reasons.len();
        let s = summarise(&st, "p", Duration::from_millis(1500), Precision::Standard);
        assert_eq!((s.analyzed, s.failed, s.duration_ms, s.groups), (1, 1, 1500, 0));
        let c = s.counts;
        assert_eq!(c.selected + c.alternative + c.to_review + c.rejected, 1);
        assert!(reasons > 0, "a photo without detail has a defect");
        assert_eq!(s.reasons.values().sum::<u32>() as usize, reasons);
    }

    #[test]
    fn maximum_precision_and_search_work_without_paywall() {
        let tmp = tempfile::tempdir().unwrap();
        let engine = crate::testing::test_engine(tmp.path(), Arc::new(crate::NullSink));
        let shoot = tmp.path().join("shoot");
        std::fs::create_dir_all(&shoot).unwrap();
        let jpeg = cull_decode::encode_jpeg(&RgbImage::from_pixel(32, 24, image::Rgb([90, 120, 150])), 80);
        std::fs::write(shoot.join("IMG_0001.jpg"), &jpeg).unwrap();
        let project = engine.open_folder(&shoot, false).unwrap();
        engine
            .set_settings(crate::settings::SettingsPatch { precision: Some(Precision::Maximum), ..Default::default() })
            .unwrap();
        let job = || AnalysisJob {
            engine: &engine,
            project: engine.project_row(&project.id).unwrap(),
            cancel: Arc::new(AtomicBool::new(false)),
        };
        assert!(job().wants_maximum(), "unlocked");
        assert_eq!(engine.search(&project.id, "신부 부케").unwrap_err().code(), "modelsMissing", "no paywall gate");
        engine
            .set_settings(crate::settings::SettingsPatch { precision: Some(Precision::Standard), ..Default::default() })
            .unwrap();
        assert!(!job().wants_maximum());
    }

    #[test]
    fn a_save_error_ends_the_run_instead_of_blocking_it() {
        let tmp = tempfile::tempdir().unwrap();
        let shoot = tmp.path().join("shoot");
        std::fs::create_dir_all(&shoot).unwrap();
        let jpeg = cull_decode::encode_jpeg(&RgbImage::from_pixel(32, 24, image::Rgb([90, 120, 150])), 80);
        for i in 0..700 {
            std::fs::write(shoot.join(format!("IMG_{i:04}.jpg")), &jpeg).unwrap();
        }
        let engine = Engine::open(crate::EngineConfig {
            data_dir: tmp.path().join("data"),
            cache_dir: tmp.path().join("cache"),
            models_dir: tmp.path().join("no-models"),
            pack_dir: None,
            url_mapper: Arc::new(|p: &Path| p.display().to_string()),
            events: Arc::new(crate::NullSink),
        })
        .unwrap();
        engine.set_worker_threads(Some(2));
        let project = engine.open_folder(&shoot, false).unwrap();
        engine.store.lock().execute_for_tests(
            "CREATE TRIGGER full BEFORE INSERT ON analysis BEGIN SELECT RAISE(FAIL, 'database or disk is full'); END;",
        );
        let (tx, rx) = std::sync::mpsc::channel();
        let e = engine.clone();
        std::thread::spawn(move || tx.send(e.analyze_blocking(&project.id, cull_types::CullSettings::default())));
        let result = rx.recv_timeout(Duration::from_secs(60)).expect("the analysis ended");
        assert!(matches!(result, Err(EngineError::Db(_))), "{result:?}");
    }
}
