//! Export of the cull: XMP sidecars, copy of the selection, move of the
//! rejects, file-name list. Originals are never modified or deleted.
//!
//! The folders the export fills (rejects folders, a copy destination that
//! was new or empty) get [`cull_decode::EXPORT_MARKER`], so the scan never
//! imports their photos again.

use crate::view::{ExportError, ExportOptions, ExportReport, ExportScope};
use crate::{Engine, EngineError, Result};
use base64::Engine as _;
use cull_analysis::{XmpPayload, XmpSource};
use cull_types::{
    final_decision, ColorLabel, FileKind, FinalDecision, Flag, LabelLanguage, PhotoAsset, SelectionStage, UserMark,
};
use std::fs::Metadata;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Name of the selection list written at the project root.
pub const FILE_LIST_NAME: &str = "selo-selection.txt";
/// Name of the retouching order CSV written at the project root.
pub const RETOUCH_CSV_NAME: &str = "selo-retouch-order.csv";
/// Name of the printable HTML contact sheet written at the project root.
pub const CONTACT_SHEET_NAME: &str = "selo-contact-sheet.html";
/// Name of the ZIP archive containing the chosen photos.
pub const ZIP_ARCHIVE_NAME: &str = "selo-selected.zip";
/// Largest modification-time difference of an earlier copy: FAT and exFAT
/// disks keep it to 2 s.
const MTIME_TOLERANCE: Duration = Duration::from_secs(2);

fn matches_scope(decision: FinalDecision, mark: &UserMark, scope: ExportScope) -> bool {
    if decision == FinalDecision::Rejected {
        return false;
    }
    match scope {
        ExportScope::Selected => decision == FinalDecision::Selected,
        ExportScope::SelectedAndAlternative => {
            matches!(decision, FinalDecision::Selected | FinalDecision::Alternative)
        }
        ExportScope::FinalOnly => mark.stage == SelectionStage::Final,
        ExportScope::ShortlistAndFinal => {
            matches!(mark.stage, SelectionStage::Shortlist | SelectionStage::Final)
        }
    }
}

fn stage_label(stage: SelectionStage, is_ko: bool) -> &'static str {
    if is_ko {
        match stage {
            SelectionStage::None => "선택",
            SelectionStage::Shortlist => "1차 찜",
            SelectionStage::Final => "최종 확정",
        }
    } else {
        match stage {
            SelectionStage::None => "Selected",
            SelectionStage::Shortlist => "Shortlist",
            SelectionStage::Final => "Final",
        }
    }
}

impl Engine {
    pub fn export_project(&self, project_id: &str, opts: &ExportOptions) -> Result<ExportReport> {
        let _awake = crate::system::KeepAwake::new("selo: exporting photos");
        let _export = crate::Counted::new(&self.exports);
        let project = self.project_row(project_id)?;
        let state = self.state(project_id)?;
        let items: Vec<(PhotoAsset, FinalDecision, UserMark, Option<cull_types::Assessment>, Option<PathBuf>)> = {
            let st = state.lock();
            st.assets
                .iter()
                .map(|a| {
                    let mark = st.marks.get(&a.id).cloned().unwrap_or_default();
                    let assessment = st.assessments.get(&a.id).cloned();
                    let thumb = st.analyses.get(&a.id).and_then(|r| r.thumb_path.clone());
                    let d = final_decision(assessment.as_ref().map(|x| x.verdict), &mark);
                    (a.clone(), d, mark, assessment, thumb)
                })
                .collect()
        };
        let mut report = ExportReport::default();
        let fail = |report: &mut ExportReport, id: &str, e: String| {
            report.errors.push(ExportError { photo_id: id.to_string(), message: e });
        };

        // 1. XMP sidecars, next to RAW files only: Lightroom Classic and Bridge
        //    read a JPEG's ratings inside the file and ignore a sidecar, so a
        //    JPEG shoot would only get thousands of useless `.xmp` files (the
        //    selection list covers it). A RAW + JPEG pair has the RAW as
        //    primary: its sidecar is the one Lightroom reads.
        if opts.xmp.enabled {
            let label_language = opts
                .xmp
                .label_language
                .unwrap_or_else(|| LabelLanguage::from_code(&self.language()).unwrap_or_default());
            let mut updated_assets: Vec<PhotoAsset> = Vec::new();
            for (asset, decision, mark, assessment, _) in items.iter().filter(|i| i.0.primary.kind == FileKind::Raw) {
                let use_user = opts.xmp.keep_user_marks;
                let own_rating = use_user && mark.rating > 0;
                let own_label = use_user && mark.label != ColorLabel::None;
                let own_flag = use_user && mark.flag != Flag::None;
                let rating = if own_rating { mark.rating as i8 } else { opts.xmp.rating.get(*decision) };
                let label = if own_label { mark.label } else { opts.xmp.label.get(*decision) };
                let source = |own: bool| if own { XmpSource::Photographer } else { XmpSource::Decision };
                let payload = XmpPayload {
                    rating: rating.clamp(-1, 5),
                    rating_source: source(own_rating),
                    label,
                    label_source: source(own_label),
                    label_language,
                    flag: match decision {
                        FinalDecision::Selected => Flag::Pick,
                        FinalDecision::Alternative | FinalDecision::ToReview => Flag::None,
                        FinalDecision::Rejected => Flag::Reject,
                    },
                    flag_source: source(own_flag),
                    assessment: assessment.clone(),
                };
                match cull_analysis::write_xmp_sidecar(&asset.primary.path, &payload) {
                    Ok(path) => {
                        report.xmp_written += 1;
                        if asset.xmp_sidecar.as_deref() != Some(path.as_path()) {
                            let mut updated = asset.clone();
                            updated.xmp_sidecar = Some(path);
                            updated_assets.push(updated);
                        }
                    }
                    Err(e) => fail(&mut report, &asset.id, e.to_string()),
                }
            }
            self.replace_assets_batch(project_id, updated_assets)?;
        }
        // Build O(1) lookup map after XMP sidecar updates.
        let mut asset_map: HashMap<String, PhotoAsset> =
            state.lock().assets.iter().map(|a| (a.id.clone(), a.clone())).collect();

        // 2. Copy the selection.
        if opts.copy_selected.enabled {
            let dest = opts
                .copy_selected
                .destination
                .as_deref()
                .map(PathBuf::from)
                .ok_or_else(|| EngineError::FolderNotFound("(no destination)".into()))?;
            let fresh = std::fs::read_dir(&dest).map_or(true, |mut d| d.next().is_none());
            if fresh {
                export_folder(&dest)?;
            }
            for (asset, ..) in items.iter().filter(|i| matches_scope(i.1, &i.2, opts.scope)) {
                let asset = asset_map.get(&asset.id).unwrap_or(asset);
                let (media, sidecar) =
                    files_to_copy(asset, opts.copy_selected.include_raw, opts.copy_selected.include_jpeg);
                let sub = if opts.copy_selected.keep_structure {
                    Path::new(&asset.rel_path).parent().map(Path::to_path_buf).unwrap_or_default()
                } else {
                    PathBuf::new()
                };
                match copy_photo(&media, sidecar.as_deref(), &asset.stem, &dest.join(sub)) {
                    Ok(()) => report.copied += 1,
                    Err(e) => fail(&mut report, &asset.id, e.to_string()),
                }
            }
        }

        // 3. Move the rejects into a sub-folder next to them.
        if opts.move_rejected.enabled {
            let name = sanitize_folder_name(&opts.move_rejected.folder_name);
            let mut moved_assets: Vec<PhotoAsset> = Vec::new();
            for (asset, ..) in items.iter().filter(|i| i.1 == FinalDecision::Rejected) {
                let asset = asset_map.get(&asset.id).unwrap_or(asset);
                match move_photo(asset, &name) {
                    Ok(moved) => {
                        report.moved += 1;
                        asset_map.insert(moved.id.clone(), moved.clone());
                        moved_assets.push(moved);
                    }
                    Err(e) => fail(&mut report, &asset.id, e.to_string()),
                }
            }
            self.replace_assets_batch(project_id, moved_assets)?;
        }

        // 4. File-name list for studios or Lightroom's filter ("Filename contains").
        let is_ko = self.language() == "ko";
        let delivered: Vec<&(PhotoAsset, FinalDecision, UserMark, Option<cull_types::Assessment>, Option<PathBuf>)> =
            items.iter().filter(|i| matches_scope(i.1, &i.2, opts.scope)).collect();

        if opts.file_list {
            let stems: Vec<&str> = delivered.iter().map(|i| i.0.stem.as_str()).collect();
            let path = project.root_path.join(FILE_LIST_NAME);
            match crate::pipeline::write_atomic(&path, format!("{}\n", stems.join(", ")).as_bytes()) {
                Ok(()) => report.file_list_path = Some(path.to_string_lossy().into_owned()),
                Err(e) => fail(&mut report, "", e.to_string()),
            }
        }

        // 5. Retouching Order CSV (UTF-8 BOM so Excel opens Korean cleanly).
        if opts.retouch_csv {
            let path = project.root_path.join(RETOUCH_CSV_NAME);
            let csv = build_retouch_csv(&delivered, is_ko);
            match crate::pipeline::write_atomic(&path, csv.as_bytes()) {
                Ok(()) => report.csv_path = Some(path.to_string_lossy().into_owned()),
                Err(e) => fail(&mut report, "", e.to_string()),
            }
        }

        // 6. Self-contained printable HTML Contact Sheet (print-to-PDF ready).
        if opts.contact_sheet {
            let path = project.root_path.join(CONTACT_SHEET_NAME);
            let html = build_contact_sheet(&project.name, project.target_count, &delivered, is_ko);
            match crate::pipeline::write_atomic(&path, html.as_bytes()) {
                Ok(()) => report.contact_sheet_path = Some(path.to_string_lossy().into_owned()),
                Err(e) => fail(&mut report, "", e.to_string()),
            }
        }

        // 7. ZIP archive of selected files (STORED method, single-pass streaming + ZIP64).
        if opts.zip_selected.enabled {
            let dest_dir = opts
                .zip_selected
                .destination
                .as_deref()
                .map(PathBuf::from)
                .unwrap_or_else(|| project.root_path.clone());
            let zip_path = dest_dir.join(ZIP_ARCHIVE_NAME);
            let files: Vec<PathBuf> = delivered
                .iter()
                .flat_map(|(asset, ..)| {
                    let asset = asset_map.get(&asset.id).unwrap_or(asset);
                    let (media, _) =
                        files_to_copy(asset, opts.zip_selected.include_raw, opts.zip_selected.include_jpeg);
                    media
                })
                .collect();
            match write_zip_stored(&zip_path, &files) {
                Ok(()) => report.zip_path = Some(zip_path.to_string_lossy().into_owned()),
                Err(e) => fail(&mut report, "", e.to_string()),
            }
        }
        self.track(
            "export_completed",
            serde_json::json!({
                "photos": items.len(),
                "xmp": opts.xmp.enabled,
                "copied": opts.copy_selected.enabled,
                "moved": opts.move_rejected.enabled,
            }),
        );
        Ok(report)
    }

    /// Update a batch of assets (new paths) in one SQLite transaction and in loaded state.
    pub(crate) fn replace_assets_batch(&self, project_id: &str, assets: Vec<PhotoAsset>) -> Result<()> {
        if assets.is_empty() {
            return Ok(());
        }
        self.store.lock().update_assets_batch(project_id, &assets)?;
        let state = self.state(project_id)?;
        let mut st = state.lock();
        let index: HashMap<String, usize> =
            st.assets.iter().enumerate().map(|(i, a)| (a.id.clone(), i)).collect();
        for asset in assets {
            if let Some(&i) = index.get(&asset.id) {
                st.assets[i] = asset;
            }
        }
        Ok(())
    }
}

/// The photo files to copy (RAW and/or JPEG twin) and its sidecar.
fn files_to_copy(asset: &PhotoAsset, include_raw: bool, include_jpeg: bool) -> (Vec<PathBuf>, Option<PathBuf>) {
    let all: Vec<&cull_types::SourceFile> = std::iter::once(&asset.primary).chain(asset.companions.iter()).collect();
    let paired = all.len() > 1;
    let mut media: Vec<PathBuf> = all
        .iter()
        .filter(|f| !paired || (f.kind == FileKind::Raw && include_raw) || (f.kind != FileKind::Raw && include_jpeg))
        .map(|f| f.path.clone())
        .collect();
    if media.is_empty() {
        media.push(asset.primary.path.clone());
    }
    (media, asset.xmp_sidecar.clone().filter(|x| x.exists()))
}

fn sanitize_folder_name(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '-' } else { c })
        .collect();
    let cleaned = cleaned.trim_matches('.').trim().to_string();
    if cleaned.is_empty() {
        "_selo_rejected".to_string()
    } else {
        cleaned
    }
}

/// Create `dir` (if needed) as a folder of the export: with
/// [`cull_decode::EXPORT_MARKER`] (hidden), so the scan skips it.
fn export_folder(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|e| EngineError::io(dir, e))?;
    let marker = dir.join(cull_decode::EXPORT_MARKER);
    if marker.exists() {
        return Ok(());
    }
    let mut file = std::fs::OpenOptions::new();
    file.write(true).create(true).truncate(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        file.attributes(FILE_ATTRIBUTE_HIDDEN);
    }
    let text = "Folder filled by selo: its analyses never import these photos again.\n\
                Delete this file to analyse them.\n";
    file.open(&marker)
        .and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()))
        .map_err(|e| EngineError::io(&marker, e))
}

/// What a copy target holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Free,
    /// An earlier copy of the same file (same size and modification time).
    Same,
    Other,
}

fn target_state(src: &Metadata, target: &Path) -> Target {
    let Ok(t) = std::fs::metadata(target) else { return Target::Free };
    let close = match (src.modified(), t.modified()) {
        (Ok(a), Ok(b)) => a.duration_since(b).unwrap_or_else(|e| e.duration()) <= MTIME_TOLERANCE,
        _ => false,
    };
    if t.len() == src.len() && close {
        Target::Same
    } else {
        Target::Other
    }
}

/// `src`'s file name with `-n` after the photo's `stem` (`n` = 0: as is).
fn numbered_name(src: &Path, stem: &str, n: u32) -> String {
    let name = src.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if n == 0 {
        return name;
    }
    let starts_with_stem =
        name.is_char_boundary(stem.len()) && name[..stem.len()].to_lowercase() == stem.to_lowercase();
    let cut = if starts_with_stem { stem.len() } else { name.find('.').unwrap_or(name.len()) };
    format!("{}-{n}{}", &name[..cut], &name[cut..])
}

/// Copy one photo's files into `dir` under one name for all of them: their
/// own (`IMG_1.CR3`, `IMG_1.JPG`, `IMG_1.xmp`), else the first free
/// `IMG_1-1.*`, `IMG_1-2.*`… Files already there from an earlier export
/// are kept, and the sidecar of such a copy is replaced when it changed
/// (new ratings).
fn copy_photo(media: &[PathBuf], sidecar: Option<&Path>, stem: &str, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|e| EngineError::io(dir, e))?;
    let meta = |p: &Path| std::fs::metadata(p).map_err(|e| EngineError::io(p, e));
    let media: Vec<(&Path, Metadata)> = media.iter().map(|p| Ok((p.as_path(), meta(p)?))).collect::<Result<_>>()?;
    let sidecar = sidecar.map(|p| Ok::<_, EngineError>((p, meta(p)?))).transpose()?;
    for n in 0..10_000 {
        let plan = |(src, m): &(&Path, Metadata)| {
            let target = dir.join(numbered_name(src, stem, n));
            let state = target_state(m, &target);
            (src.to_path_buf(), target, state)
        };
        let media_plan: Vec<(PathBuf, PathBuf, Target)> = media.iter().map(plan).collect();
        if media_plan.iter().any(|p| p.2 == Target::Other) {
            continue;
        }
        let earlier_copy = media_plan.iter().any(|p| p.2 == Target::Same);
        let sidecar_plan = sidecar.as_ref().map(plan);
        if sidecar_plan.as_ref().is_some_and(|p| p.2 == Target::Other && !earlier_copy) {
            continue; // someone else's sidecar
        }
        for (src, target, state) in media_plan.iter().chain(sidecar_plan.iter()) {
            if *state != Target::Same {
                copy_atomic(src, target)?;
            }
        }
        return Ok(());
    }
    Err(EngineError::io(&dir.join(stem), std::io::Error::new(std::io::ErrorKind::AlreadyExists, "no free file name")))
}

// ---------------------------------------------------------------------------
// Studio delivery exports: CSV, HTML Contact Sheet, pure-Rust STORED ZIP
// ---------------------------------------------------------------------------

fn csv_escape(field: &str) -> String {
    // Prevent Excel formula evaluation for retouching notes like "-5kg 팔뚝" or "+밝게".
    let safe: std::borrow::Cow<'_, str> =
        if field.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{field}").into() } else { field.into() };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe.into_owned()
    }
}

fn build_retouch_csv(
    items: &[&(PhotoAsset, FinalDecision, UserMark, Option<cull_types::Assessment>, Option<PathBuf>)],
    is_ko: bool,
) -> String {
    let header = if is_ko {
        "\u{FEFF}No,파일명,원본경로,단계,별점,보정요청사항\r\n"
    } else {
        "\u{FEFF}No,FileName,Path,Stage,Rating,RetouchNote\r\n"
    };
    let mut out = String::from(header);
    for (idx, (asset, _, mark, _, _)) in items.iter().enumerate() {
        let file_name = asset
            .primary
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| asset.rel_path.clone());
        let fields = [
            (idx + 1).to_string(),
            csv_escape(&file_name),
            csv_escape(&asset.rel_path),
            csv_escape(stage_label(mark.stage, is_ko)),
            mark.rating.to_string(),
            csv_escape(&mark.retouch_note),
        ];
        out.push_str(&fields.join(","));
        out.push_str("\r\n");
    }
    out
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn build_contact_sheet(
    project_name: &str,
    target_count: Option<u32>,
    items: &[&(PhotoAsset, FinalDecision, UserMark, Option<cull_types::Assessment>, Option<PathBuf>)],
    is_ko: bool,
) -> String {
    let quota = target_count
        .map(|n| if is_ko { format!(" / 목표 {n}장") } else { format!(" / target {n}") })
        .unwrap_or_default();
    let lang = if is_ko { "ko" } else { "en" };
    let sheet_suffix = if is_ko { "selo 셀렉 시트" } else { "selo contact sheet" };
    let summary_label = if is_ko {
        format!("선택 {}장{quota} · selo", items.len())
    } else {
        format!("Selected {}{quota} · selo", items.len())
    };
    let mut cards = String::new();
    for (idx, (asset, _, mark, _, thumb)) in items.iter().enumerate() {
        let file_name = asset
            .primary
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| asset.rel_path.clone());
        let img_html = thumb
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .map(|bytes| {
                let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                format!("<img src=\"data:image/jpeg;base64,{b64}\" alt=\"{}\" />", html_escape(&file_name))
            })
            .unwrap_or_else(|| "<div class=\"ph\">No preview</div>".to_string());
        let note_html = if mark.retouch_note.trim().is_empty() {
            String::new()
        } else {
            format!("<p class=\"note\">{}</p>", html_escape(mark.retouch_note.trim()))
        };
        let badge = if mark.stage != SelectionStage::None {
            format!("<span class=\"badge\">{}</span>", html_escape(stage_label(mark.stage, is_ko)))
        } else {
            String::new()
        };
        cards.push_str(&format!(
            "<article class=\"card\"><div class=\"thumb\">{img_html}<span class=\"idx\">#{}</span>{badge}</div><div class=\"meta\"><div class=\"name\">{}</div>{note_html}</div></article>\n",
            idx + 1,
            html_escape(&file_name),
        ));
    }
    format!(
        r#"<!DOCTYPE html>
<html lang="{lang}">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>{title} — {sheet_suffix}</title>
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; padding: 28px; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "Malgun Gothic", sans-serif; background: #fafafa; color: #18181b; }}
  header {{ display: flex; justify-content: space-between; align-items: baseline; border-bottom: 1px solid #e4e4e7; padding-bottom: 14px; margin-bottom: 22px; }}
  h1 {{ margin: 0; font-size: 20px; font-weight: 700; }}
  .summary {{ font-size: 13px; color: #52525b; }}
  .grid {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 14px; }}
  .card {{ background: #fff; border: 1px solid #e4e4e7; border-radius: 10px; overflow: hidden; break-inside: avoid; }}
  .thumb {{ position: relative; aspect-ratio: 4 / 3; background: #f4f4f5; display: flex; align-items: center; justify-content: center; overflow: hidden; }}
  .thumb img {{ width: 100%; height: 100%; object-fit: contain; }}
  .ph {{ font-size: 11px; color: #a1a1aa; }}
  .idx {{ position: absolute; left: 6px; top: 6px; background: rgba(0,0,0,0.68); color: #fff; font-size: 10px; font-weight: 600; padding: 2px 6px; border-radius: 999px; }}
  .badge {{ position: absolute; right: 6px; top: 6px; background: #dfa24e; color: #16110b; font-size: 10px; font-weight: 700; padding: 2px 7px; border-radius: 999px; }}
  .meta {{ padding: 8px 10px; }}
  .name {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11px; font-weight: 600; word-break: break-all; }}
  .note {{ margin: 5px 0 0; font-size: 11px; color: #8a5414; background: #fdf6ea; padding: 4px 6px; border-radius: 6px; line-height: 1.35; }}
  @media print {{ body {{ padding: 10px; background: #fff; }} .grid {{ grid-template-columns: repeat(4, 1fr); gap: 8px; }} }}
</style>
</head>
<body>
<header>
  <h1>{title}</h1>
  <div class="summary">{summary_label}</div>
</header>
<main class="grid">
{cards}
</main>
</body>
</html>
"#,
        lang = lang,
        title = html_escape(project_name),
        sheet_suffix = html_escape(sheet_suffix),
        summary_label = html_escape(&summary_label),
        cards = cards
    )
}

const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut j = 0;
        while j < 8 {
            c = if (c & 1) != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            j += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &b in data {
        crc = CRC32_TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc
}

/// Write a standard ZIP (with automatic ZIP64 extension above 4 GB) using STORED entries
/// and single-pass streaming I/O (reads each source file once — halves NAS traffic).
fn write_zip_stored(dest: &Path, files: &[PathBuf]) -> Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| EngineError::io(parent, e))?;
    }
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| ZIP_ARCHIVE_NAME.into());
    let tmp = dest.with_file_name(format!(".{name}.selo-tmp"));

    const ZIP32_LIMIT: u64 = 0xFFFF_FFFF;

    let result = (|| -> std::io::Result<()> {
        let mut out = std::io::BufWriter::with_capacity(256 * 1024, std::fs::File::create(&tmp)?);
        let mut buf = vec![0u8; 256 * 1024];
        let mut central: Vec<(Vec<u8>, u32, u64, u64)> = Vec::with_capacity(files.len());
        let mut used_names: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut offset: u64 = 0;

        for src in files {
            let mut src_file = std::fs::File::open(src)?;
            let expected_size = src_file.metadata()?.len();
            let base = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "photo".into());
            let mut entry_name = base.clone();
            let mut dup = 1u32;
            while !used_names.insert(entry_name.to_lowercase()) {
                let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "photo".into());
                let ext = src.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
                entry_name = format!("{stem}-{dup}{ext}");
                dup += 1;
            }
            let name_bytes = entry_name.into_bytes();
            let name_len = u16::try_from(name_bytes.len()).map_err(|_| std::io::Error::other("file name too long"))?;
            let need_z64_local = expected_size >= ZIP32_LIMIT;
            let local_extra_len: u16 = if need_z64_local { 20 } else { 0 };
            let ver_needed: u16 = if need_z64_local { 45 } else { 20 };

            // Local file header with placeholder CRC/size, patched after streaming.
            out.write_all(&0x0403_4B50u32.to_le_bytes())?;
            out.write_all(&ver_needed.to_le_bytes())?;
            out.write_all(&0x0800u16.to_le_bytes())?; // UTF-8 filename flag
            out.write_all(&0u16.to_le_bytes())?; // STORED
            out.write_all(&0u16.to_le_bytes())?; // mod time
            out.write_all(&0u16.to_le_bytes())?; // mod date
            out.write_all(&0u32.to_le_bytes())?; // placeholder CRC-32
            out.write_all(&0u32.to_le_bytes())?; // placeholder compressed size
            out.write_all(&0u32.to_le_bytes())?; // placeholder uncompressed size
            out.write_all(&name_len.to_le_bytes())?;
            out.write_all(&local_extra_len.to_le_bytes())?;
            out.write_all(&name_bytes)?;
            if need_z64_local {
                out.write_all(&0x0001u16.to_le_bytes())?; // ZIP64 extra tag
                out.write_all(&16u16.to_le_bytes())?; // data size
                out.write_all(&0u64.to_le_bytes())?; // placeholder uncompressed size
                out.write_all(&0u64.to_le_bytes())?; // placeholder compressed size
            }

            // Stream file contents once while computing CRC-32 and exact byte count.
            let mut crc_acc = 0xFFFF_FFFFu32;
            let mut size = 0u64;
            loop {
                let n = src_file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                crc_acc = crc32_update(crc_acc, &buf[..n]);
                out.write_all(&buf[..n])?;
                size += n as u64;
            }
            let crc = !crc_acc;
            if !need_z64_local && size >= ZIP32_LIMIT {
                return Err(std::io::Error::other("source file grew past 4 GiB while creating ZIP"));
            }
            let local_size_field: u32 = if need_z64_local { 0xFFFF_FFFF } else { size as u32 };

            // Patch CRC-32 and sizes in the local header without re-reading the source file.
            out.flush()?;
            let file = out.get_mut();
            file.seek(SeekFrom::Start(offset + 14))?;
            file.write_all(&crc.to_le_bytes())?;
            file.write_all(&local_size_field.to_le_bytes())?;
            file.write_all(&local_size_field.to_le_bytes())?;
            if need_z64_local {
                file.seek(SeekFrom::Start(offset + 30 + name_bytes.len() as u64 + 4))?;
                file.write_all(&size.to_le_bytes())?;
                file.write_all(&size.to_le_bytes())?;
            }
            file.seek(SeekFrom::End(0))?;

            central.push((name_bytes.clone(), crc, size, offset));
            offset += 30 + name_bytes.len() as u64 + local_extra_len as u64 + size;
        }

        let cd_start = offset;
        let mut cd_size: u64 = 0;
        let mut archive_needs_z64 = central.len() >= 0xFFFF || cd_start >= ZIP32_LIMIT;

        for (name_bytes, crc, size, local_offset) in &central {
            let name_len = name_bytes.len() as u16;
            let z64_size = *size >= ZIP32_LIMIT;
            let z64_off = *local_offset >= ZIP32_LIMIT;
            let mut extra = Vec::new();
            if z64_size || z64_off {
                archive_needs_z64 = true;
                let payload_len = (if z64_size { 16 } else { 0 }) + (if z64_off { 8 } else { 0 });
                extra.extend_from_slice(&0x0001u16.to_le_bytes());
                extra.extend_from_slice(&(payload_len as u16).to_le_bytes());
                if z64_size {
                    extra.extend_from_slice(&size.to_le_bytes());
                    extra.extend_from_slice(&size.to_le_bytes());
                }
                if z64_off {
                    extra.extend_from_slice(&local_offset.to_le_bytes());
                }
            }
            let ver: u16 = if extra.is_empty() { 20 } else { 45 };
            let sz32: u32 = if z64_size { 0xFFFF_FFFF } else { *size as u32 };
            let off32: u32 = if z64_off { 0xFFFF_FFFF } else { *local_offset as u32 };

            out.write_all(&0x0201_4B50u32.to_le_bytes())?;
            out.write_all(&ver.to_le_bytes())?;
            out.write_all(&ver.to_le_bytes())?;
            out.write_all(&0x0800u16.to_le_bytes())?; // UTF-8
            out.write_all(&0u16.to_le_bytes())?; // STORED
            out.write_all(&0u16.to_le_bytes())?;
            out.write_all(&0u16.to_le_bytes())?;
            out.write_all(&crc.to_le_bytes())?;
            out.write_all(&sz32.to_le_bytes())?;
            out.write_all(&sz32.to_le_bytes())?;
            out.write_all(&name_len.to_le_bytes())?;
            out.write_all(&(extra.len() as u16).to_le_bytes())?;
            out.write_all(&0u16.to_le_bytes())?; // comment len
            out.write_all(&0u16.to_le_bytes())?; // disk start
            out.write_all(&0u16.to_le_bytes())?; // internal attr
            out.write_all(&0u32.to_le_bytes())?; // external attr
            out.write_all(&off32.to_le_bytes())?;
            out.write_all(name_bytes)?;
            out.write_all(&extra)?;
            cd_size += 46 + name_bytes.len() as u64 + extra.len() as u64;
        }

        if cd_size >= ZIP32_LIMIT {
            archive_needs_z64 = true;
        }
        let count64 = central.len() as u64;
        if archive_needs_z64 {
            let z64_eocd_offset = cd_start + cd_size;
            // ZIP64 End of Central Directory Record (56 bytes)
            out.write_all(&0x0606_4B50u32.to_le_bytes())?;
            out.write_all(&44u64.to_le_bytes())?;
            out.write_all(&45u16.to_le_bytes())?;
            out.write_all(&45u16.to_le_bytes())?;
            out.write_all(&0u32.to_le_bytes())?;
            out.write_all(&0u32.to_le_bytes())?;
            out.write_all(&count64.to_le_bytes())?;
            out.write_all(&count64.to_le_bytes())?;
            out.write_all(&cd_size.to_le_bytes())?;
            out.write_all(&cd_start.to_le_bytes())?;
            // ZIP64 End of Central Directory Locator (20 bytes)
            out.write_all(&0x0706_4B50u32.to_le_bytes())?;
            out.write_all(&0u32.to_le_bytes())?;
            out.write_all(&z64_eocd_offset.to_le_bytes())?;
            out.write_all(&1u32.to_le_bytes())?;
        }

        let count16 = count64.min(0xFFFF) as u16;
        let cd_size32 = cd_size.min(ZIP32_LIMIT) as u32;
        let cd_start32 = cd_start.min(ZIP32_LIMIT) as u32;
        out.write_all(&0x0605_4B50u32.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&count16.to_le_bytes())?;
        out.write_all(&count16.to_le_bytes())?;
        out.write_all(&cd_size32.to_le_bytes())?;
        out.write_all(&cd_start32.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.flush()?;
        drop(out);

        std::fs::rename(&tmp, dest)
    })();

    result.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        EngineError::io(dest, e)
    })
}

/// Copy `src` to `target` through a hidden temporary file in the same
/// folder, renamed into place once complete (modification time kept): a
/// full disk or an unplugged drive never leaves a truncated file under the
/// photo's name.
fn copy_atomic(src: &Path, target: &Path) -> Result<()> {
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = target.with_file_name(format!(".{name}.pelli-tmp"));
    let result = (|| {
        std::fs::copy(src, &tmp)?;
        if let Ok(modified) = std::fs::metadata(src)?.modified() {
            let _ = std::fs::File::options().write(true).open(&tmp)?.set_modified(modified);
        }
        std::fs::rename(&tmp, target)
    })();
    result.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        EngineError::io(target, e)
    })
}

/// Move a photo's files (twins, sidecar) into `<their folder>/<folder>/`,
/// all or none: every target is checked first, and the files already moved
/// go back when one fails.
fn move_photo(asset: &PhotoAsset, folder: &str) -> Result<PhotoAsset> {
    let sidecar = asset.xmp_sidecar.as_deref().filter(|x| x.exists());
    let sources = std::iter::once(asset.primary.path.as_path())
        .chain(asset.companions.iter().map(|c| c.path.as_path()))
        .chain(sidecar);
    // Files already in a rejects folder stay where they are.
    let plan: Vec<(PathBuf, PathBuf)> = sources
        .filter_map(|p| {
            let dir = p.parent()?;
            if dir.file_name().is_some_and(|n| n.to_string_lossy() == folder) {
                return None;
            }
            Some((p.to_path_buf(), dir.join(folder).join(p.file_name()?)))
        })
        .collect();
    if let Some((_, target)) = plan.iter().find(|(_, t)| t.exists()) {
        return Err(EngineError::io(target, std::io::Error::new(std::io::ErrorKind::AlreadyExists, "file exists")));
    }
    for (i, (from, to)) in plan.iter().enumerate() {
        let moved = to.parent().map_or(Ok(()), export_folder).and_then(|()| move_file(from, to));
        if let Err(e) = moved {
            for (back_to, back_from) in plan[..i].iter().rev() {
                if let Err(undo) = move_file(back_from, back_to) {
                    log::error!("{} could not go back to {}: {undo}", back_from.display(), back_to.display());
                }
            }
            return Err(e);
        }
    }
    let new_path = |p: &Path| plan.iter().find(|(f, _)| f == p).map_or_else(|| p.to_path_buf(), |(_, t)| t.clone());
    let mut moved = asset.clone();
    moved.primary.path = new_path(&asset.primary.path);
    for c in &mut moved.companions {
        c.path = new_path(&c.path);
    }
    if let Some(x) = sidecar {
        moved.xmp_sidecar = Some(new_path(x));
    }
    Ok(moved)
}

/// Rename `from` to `to`. Across disks: copy, flush to the disk, check the
/// length, and only then delete the source.
fn move_file(from: &Path, to: &Path) -> Result<()> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            let copied = (|| {
                std::fs::copy(from, to)?;
                let out = std::fs::File::options().write(true).open(to)?;
                out.sync_all()?;
                if out.metadata()?.len() != std::fs::metadata(from)?.len() {
                    return Err(std::io::Error::other("incomplete copy"));
                }
                Ok(())
            })();
            if let Err(e) = copied {
                let _ = std::fs::remove_file(to);
                return Err(EngineError::io(to, e));
            }
            std::fs::remove_file(from).map_err(|e| {
                let _ = std::fs::remove_file(to);
                EngineError::io(from, e)
            })
        }
        Err(e) => Err(EngineError::io(from, e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cull_types::SourceFile;

    #[test]
    fn folder_names() {
        assert_eq!(sanitize_folder_name("  ../Rejets:2 "), "-Rejets-2");
        assert_eq!(sanitize_folder_name(""), "_selo_rejected");
    }

    #[test]
    fn studio_exports_csv_html_and_zip() {
        let tmp = tempfile::tempdir().unwrap();
        let img = write(&tmp.path().join("IMG_0001.JPG"), b"jpeg-bytes-here");
        let a = PhotoAsset {
            id: "1".into(),
            rel_path: "IMG_0001.JPG".into(),
            stem: "IMG_0001".into(),
            primary: SourceFile { path: img.clone(), kind: FileKind::Jpeg, size: 15, modified_ms: 1 },
            companions: vec![],
            xmp_sidecar: None,
        };
        let mark = UserMark {
            flag: Flag::Pick,
            rating: 5,
            label: ColorLabel::Green,
            stage: SelectionStage::Final,
            retouch_note: "팔뚝 정리, 배경 사람 제거".into(),
            ..Default::default()
        };
        let entry = (a, FinalDecision::Selected, mark, None, None);
        let list = [&entry];

        let csv = build_retouch_csv(&list, true);
        assert!(csv.starts_with('\u{FEFF}'));
        assert!(csv.contains("IMG_0001.JPG"));
        assert!(csv.contains("최종 확정"));
        assert!(csv.contains("\"팔뚝 정리, 배경 사람 제거\""));

        let csv_en = build_retouch_csv(&list, false);
        assert!(csv_en.contains("FileName,Path,Stage"));
        assert!(csv_en.contains(",Final,"));

        // Formula-like retouch notes are neutralized for Excel.
        assert_eq!(csv_escape("-5kg 팔뚝 정리"), "'-5kg 팔뚝 정리");
        assert_eq!(csv_escape("+밝게, 피부"), "\"'+밝게, 피부\"");

        // Rejected photos never match any delivery scope even if stage was set earlier.
        assert!(!matches_scope(FinalDecision::Rejected, &entry.2, ExportScope::FinalOnly));
        assert!(!matches_scope(FinalDecision::Rejected, &entry.2, ExportScope::ShortlistAndFinal));

        // Known IEEE CRC-32 test vector: "123456789" -> 0xCBF43926.
        assert_eq!(!crc32_update(0xFFFF_FFFF, b"123456789"), 0xCBF4_3926);

        let html = build_contact_sheet("본식 스냅", Some(50), &list, true);
        assert!(html.contains("본식 스냅"));
        assert!(html.contains("목표 50장"));
        assert!(html.contains("팔뚝 정리, 배경 사람 제거"));

        let html_en = build_contact_sheet("Wedding", Some(50), &list, false);
        assert!(html_en.contains("Selected 1 / target 50"));

        let zip_path = tmp.path().join("out.zip");
        write_zip_stored(&zip_path, &[img]).unwrap();
        let raw = std::fs::read(&zip_path).unwrap();
        assert_eq!(&raw[0..4], b"PK\x03\x04");
        assert!(raw.windows(15).any(|w| w == b"jpeg-bytes-here"));
    }

    fn write(path: &Path, data: &[u8]) -> PathBuf {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
        path.to_path_buf()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> =
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    #[test]
    fn copies_are_idempotent_and_conflicts_get_one_suffix_per_photo() {
        let tmp = tempfile::tempdir().unwrap();
        let raw = write(&tmp.path().join("a/IMG_1.CR3"), b"raw-a");
        let jpg = write(&tmp.path().join("a/IMG_1.JPG"), b"jpeg-a");
        let xmp = write(&tmp.path().join("a/IMG_1.xmp"), b"<x Rating=\"3\"/>");
        let dest = tmp.path().join("out");
        let media = [raw.clone(), jpg.clone()];
        copy_photo(&media, Some(&xmp), "IMG_1", &dest).unwrap();
        copy_photo(&media, Some(&xmp), "IMG_1", &dest).unwrap();
        assert_eq!(names(&dest), ["IMG_1.CR3", "IMG_1.JPG", "IMG_1.xmp"]);

        // Same name, same size, another camera: its own suffix, for all its files.
        let raw_b = write(&tmp.path().join("b/IMG_1.CR3"), b"raw-b");
        let jpg_b = write(&tmp.path().join("b/IMG_1.JPG"), b"jpeg-b");
        let xmp_b = write(&tmp.path().join("b/IMG_1.CR3.xmp"), b"<x Rating=\"3\"/>");
        let old = std::time::SystemTime::now() - Duration::from_secs(3600);
        for f in [&raw_b, &jpg_b] {
            std::fs::File::options().write(true).open(f).unwrap().set_modified(old).unwrap();
        }
        copy_photo(&[raw_b, jpg_b], Some(&xmp_b), "IMG_1", &dest).unwrap();
        assert_eq!(
            names(&dest),
            ["IMG_1-1.CR3", "IMG_1-1.CR3.xmp", "IMG_1-1.JPG", "IMG_1.CR3", "IMG_1.JPG", "IMG_1.xmp"]
        );
        assert_eq!(std::fs::read(dest.join("IMG_1-1.CR3")).unwrap(), b"raw-b");
    }

    #[test]
    fn a_changed_sidecar_replaces_the_earlier_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let raw = write(&tmp.path().join("IMG_1.CR3"), b"raw");
        let xmp = write(&tmp.path().join("IMG_1.xmp"), b"<x Rating=\"3\"/>");
        let dest = tmp.path().join("out");
        copy_photo(std::slice::from_ref(&raw), Some(&xmp), "IMG_1", &dest).unwrap();
        // New stars: same size, later modification time.
        std::fs::write(&xmp, b"<x Rating=\"5\"/>").unwrap();
        let later = std::time::SystemTime::now() + Duration::from_secs(60);
        std::fs::File::options().write(true).open(&xmp).unwrap().set_modified(later).unwrap();
        copy_photo(std::slice::from_ref(&raw), Some(&xmp), "IMG_1", &dest).unwrap();
        assert_eq!(names(&dest), ["IMG_1.CR3", "IMG_1.xmp"], "no temp file, no numbered copy");
        assert_eq!(std::fs::read(dest.join("IMG_1.xmp")).unwrap(), b"<x Rating=\"5\"/>");

        // A sidecar of another photo, alone at the destination, is never replaced.
        let other = tmp.path().join("other");
        write(&other.join("IMG_1.xmp"), b"someone else's");
        copy_photo(std::slice::from_ref(&raw), Some(&xmp), "IMG_1", &other).unwrap();
        assert_eq!(names(&other), ["IMG_1-1.CR3", "IMG_1-1.xmp", "IMG_1.xmp"]);
        assert_eq!(std::fs::read(other.join("IMG_1.xmp")).unwrap(), b"someone else's");
    }

    fn asset(dir: &Path, stem: &str, sidecar: bool) -> PhotoAsset {
        let file = |ext: &str, kind| SourceFile {
            path: write(&dir.join(format!("{stem}.{ext}")), ext.as_bytes()),
            kind,
            size: 3,
            modified_ms: 1,
        };
        PhotoAsset {
            id: stem.into(),
            rel_path: format!("{stem}.CR3"),
            stem: stem.into(),
            primary: file("CR3", FileKind::Raw),
            companions: vec![file("JPG", FileKind::Jpeg)],
            xmp_sidecar: sidecar.then(|| write(&dir.join(format!("{stem}.xmp")), b"xmp")),
        }
    }

    #[test]
    fn moves_are_all_or_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let a = asset(tmp.path(), "IMG_1", true);
        let moved = move_photo(&a, "_Rejets").unwrap();
        let rejects = tmp.path().join("_Rejets");
        assert_eq!(moved.primary.path, rejects.join("IMG_1.CR3"));
        assert_eq!(moved.companions[0].path, rejects.join("IMG_1.JPG"));
        assert_eq!(moved.xmp_sidecar.as_deref(), Some(rejects.join("IMG_1.xmp").as_path()));
        assert_eq!(names(&rejects), [cull_decode::EXPORT_MARKER, "IMG_1.CR3", "IMG_1.JPG", "IMG_1.xmp"]);
        // Again: already there, nothing to do.
        assert_eq!(move_photo(&moved, "_Rejets").unwrap().primary.path, moved.primary.path);

        // The JPEG twin's target is taken: nothing moves.
        let b = asset(tmp.path(), "IMG_2", true);
        write(&rejects.join("IMG_2.JPG"), b"someone else's");
        assert!(move_photo(&b, "_Rejets").is_err());
        for p in [&b.primary.path, &b.companions[0].path, b.xmp_sidecar.as_ref().unwrap()] {
            assert!(p.exists(), "{} left in place", p.display());
        }
        assert!(!rejects.join("IMG_2.CR3").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_move_puts_the_moved_files_back() {
        use std::os::unix::fs::PermissionsExt;
        // SAFETY: no arguments, no side effect.
        if unsafe { libc::geteuid() } == 0 {
            return; // root ignores folder permissions
        }
        let tmp = tempfile::tempdir().unwrap();
        let mut c = asset(tmp.path(), "IMG_3", false);
        // The twin sits in a read-only folder: it cannot leave it.
        let locked = tmp.path().join("locked");
        let twin = write(&locked.join("IMG_3.JPG"), b"jpg");
        std::fs::create_dir_all(locked.join("_Rejets")).unwrap();
        c.companions[0].path = twin.clone();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
        let result = move_photo(&c, "_Rejets");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err());
        assert!(c.primary.path.exists(), "the RAW went back");
        assert!(twin.exists());
        assert!(!tmp.path().join("_Rejets/IMG_3.CR3").exists());
    }
}
