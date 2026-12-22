mod archive;
mod documents;
mod files;

use self::archive::write_zip;
use self::documents::{build_contact_sheet, build_retouch_csv};
use self::files::{copy_photo, export_folder, files_to_copy, move_photo, sanitize_folder_name};
use crate::view::{ExportError, ExportOptions, ExportReport, ExportScope};
use crate::{Engine, EngineError, Result};
use cull_analysis::{XmpPayload, XmpSource};
use cull_types::{final_decision, ColorLabel, FileKind, FinalDecision, Flag, LabelLanguage, PhotoAsset, UserMark};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const FILE_LIST_NAME: &str = "selo-selection.txt";
pub const RETOUCH_CSV_NAME: &str = "selo-retouch-order.csv";
pub const CONTACT_SHEET_NAME: &str = "selo-contact-sheet.html";
pub const ZIP_ARCHIVE_NAME: &str = "selo-selected.zip";
type Item = (PhotoAsset, FinalDecision, UserMark, Option<cull_types::Assessment>, Option<PathBuf>);

fn matches_scope(decision: FinalDecision, scope: ExportScope) -> bool {
    match scope {
        ExportScope::Selected => decision == FinalDecision::Selected,
        ExportScope::SelectedAndAlternative => {
            matches!(decision, FinalDecision::Selected | FinalDecision::Alternative)
        }
    }
}

impl Engine {
    pub fn export_project(&self, project_id: &str, opts: &ExportOptions) -> Result<ExportReport> {
        let _awake = crate::system::KeepAwake::new("selo: exporting photos");
        let _export = crate::Counted::new(&self.exports);
        let project = self.project_row(project_id)?;
        let state = self.state(project_id)?;
        let items: Vec<Item> = {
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

        // RAW only: Lightroom and Bridge ignore a JPEG's sidecar.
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
        let mut asset_map: HashMap<String, PhotoAsset> =
            state.lock().assets.iter().map(|a| (a.id.clone(), a.clone())).collect();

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
            for (asset, ..) in items.iter().filter(|i| matches_scope(i.1, opts.scope)) {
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

        if opts.move_rejected.enabled {
            let name = sanitize_folder_name(&opts.move_rejected.folder_name);
            let mut moved_assets: Vec<PhotoAsset> = Vec::new();
            for (asset, ..) in items.iter().filter(|i| i.1 == FinalDecision::Rejected) {
                let asset = asset_map.get(&asset.id).unwrap_or(asset);
                match move_photo(asset, &name) {
                    Ok(moved) => {
                        report.moved += 1;
                        // At once: a crash later in the export must not lose where this photo went.
                        crate::log_failure(
                            "moved photo not saved",
                            self.store.lock().update_assets_batch(project_id, std::slice::from_ref(&moved)),
                        );
                        asset_map.insert(moved.id.clone(), moved.clone());
                        moved_assets.push(moved);
                    }
                    Err(e) => fail(&mut report, &asset.id, e.to_string()),
                }
            }
            self.replace_assets_batch(project_id, moved_assets)?;
        }

        let is_ko = self.language() == "ko";
        let delivered: Vec<&Item> = items.iter().filter(|i| matches_scope(i.1, opts.scope)).collect();

        if opts.file_list {
            let stems: Vec<&str> = delivered.iter().map(|i| i.0.stem.as_str()).collect();
            let path = project.root_path.join(FILE_LIST_NAME);
            match crate::pipeline::write_atomic(&path, format!("{}\n", stems.join(", ")).as_bytes()) {
                Ok(()) => report.file_list_path = Some(path.to_string_lossy().into_owned()),
                Err(e) => fail(&mut report, "", e.to_string()),
            }
        }

        if opts.retouch_csv {
            let path = project.root_path.join(RETOUCH_CSV_NAME);
            let csv = build_retouch_csv(&delivered, is_ko);
            match crate::pipeline::write_atomic(&path, csv.as_bytes()) {
                Ok(()) => report.csv_path = Some(path.to_string_lossy().into_owned()),
                Err(e) => fail(&mut report, "", e.to_string()),
            }
        }

        if opts.contact_sheet {
            let path = project.root_path.join(CONTACT_SHEET_NAME);
            let html = build_contact_sheet(&project.name, project.target_count, &delivered, is_ko);
            match crate::pipeline::write_atomic(&path, html.as_bytes()) {
                Ok(()) => report.contact_sheet_path = Some(path.to_string_lossy().into_owned()),
                Err(e) => fail(&mut report, "", e.to_string()),
            }
        }

        if opts.zip_selected.enabled {
            let dest_dir = opts
                .zip_selected
                .destination
                .as_deref()
                .map(PathBuf::from)
                .unwrap_or_else(|| project.root_path.clone());
            let zip_path = dest_dir.join(ZIP_ARCHIVE_NAME);
            let files: Vec<(&str, PathBuf)> = delivered
                .iter()
                .flat_map(|(asset, ..)| {
                    let current = asset_map.get(&asset.id).unwrap_or(asset);
                    let (media, _) =
                        files_to_copy(current, opts.zip_selected.include_raw, opts.zip_selected.include_jpeg);
                    media.into_iter().map(|path| (asset.id.as_str(), path))
                })
                .collect();
            match write_zip(&zip_path, &files) {
                Ok(unread) => {
                    if unread.len() < files.len() {
                        report.zip_path = Some(zip_path.to_string_lossy().into_owned());
                    }
                    report.errors.extend(unread);
                }
                Err(e) => fail(&mut report, "", e.to_string()),
            }
        }
        Ok(report)
    }

    pub(crate) fn replace_assets_batch(&self, project_id: &str, assets: Vec<PhotoAsset>) -> Result<()> {
        if assets.is_empty() {
            return Ok(());
        }
        self.store.lock().update_assets_batch(project_id, &assets)?;
        let state = self.state(project_id)?;
        let mut st = state.lock();
        let index: HashMap<String, usize> = st.assets.iter().enumerate().map(|(i, a)| (a.id.clone(), i)).collect();
        for asset in assets {
            if let Some(&i) = index.get(&asset.id) {
                st.assets[i] = asset;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::documents::csv_escape;
    use super::*;
    use cull_types::{FileKind, SourceFile};

    #[test]
    fn a_moved_photo_is_saved_before_the_next_one_moves() {
        let tmp = tempfile::tempdir().unwrap();
        let shoot = tmp.path().join("shoot");
        std::fs::create_dir_all(&shoot).unwrap();
        for name in ["A.jpg", "B.jpg"] {
            std::fs::write(shoot.join(name), b"jpeg").unwrap();
        }
        let engine = crate::testing::test_engine(tmp.path(), std::sync::Arc::new(crate::NullSink));
        let project = engine.open_folder(&shoot, false).unwrap().id;
        let ids: Vec<String> = engine.get_project(&project).unwrap().photos.into_iter().map(|p| p.id).collect();
        let reject = crate::view::MarkPatch { flag: Some(Flag::Reject), ..Default::default() };
        engine.set_marks(&project, &ids, reject).unwrap();
        // Stands for a crash after the first photo: nothing about the second one is saved.
        engine.store.lock().execute_for_tests(
            "CREATE TRIGGER crash BEFORE UPDATE ON photo WHEN OLD.rel_path = 'B.jpg'
             BEGIN SELECT RAISE(FAIL, 'crash'); END;",
        );
        let options = serde_json::from_value(serde_json::json!({
            "xmp": {
                "enabled": false,
                "rating": { "selected": 3, "toReview": 0, "rejected": -1 },
                "label": { "selected": "green", "toReview": "yellow", "rejected": "red" },
                "keepUserMarks": true
            },
            "copySelected": {
                "enabled": false, "destination": null, "includeRaw": true, "includeJpeg": true, "keepStructure": true
            },
            "moveRejected": { "enabled": true, "folderName": "_rejected" },
            "fileList": false
        }))
        .unwrap();
        assert!(engine.export_project(&project, &options).is_err());
        let saved = engine.store.lock().photos(&project).unwrap();
        assert_eq!(saved[0].primary.path.parent().unwrap().file_name().unwrap(), "_rejected");
    }

    #[test]
    fn studio_exports_csv_and_html() {
        let tmp = tempfile::tempdir().unwrap();
        let img = tmp.path().join("IMG_0001.JPG");
        std::fs::write(&img, b"jpeg-bytes-here").unwrap();
        let a = PhotoAsset {
            id: "1".into(),
            rel_path: "IMG_0001.JPG".into(),
            stem: "IMG_0001".into(),
            primary: SourceFile { path: img, kind: FileKind::Jpeg, size: 15, modified_ms: 1 },
            companions: vec![],
            xmp_sidecar: None,
        };
        let mark = UserMark {
            flag: Flag::Pick,
            rating: 5,
            label: ColorLabel::Green,
            retouch_note: "팔뚝 정리, 배경 사람 제거".into(),
            ..Default::default()
        };
        let entry = (a, FinalDecision::Selected, mark, None, None);
        let list = [&entry];

        let csv = build_retouch_csv(&list, true);
        assert!(csv.starts_with('\u{FEFF}'));
        assert!(csv.contains("IMG_0001.JPG"));
        assert!(csv.contains(",선택,"));
        assert!(csv.contains("\"팔뚝 정리, 배경 사람 제거\""));

        let csv_en = build_retouch_csv(&list, false);
        assert!(csv_en.contains("FileName,Path,Decision"));
        assert!(csv_en.contains(",Selected,"));

        assert_eq!(csv_escape("-5kg 팔뚝 정리"), "'-5kg 팔뚝 정리");
        assert_eq!(csv_escape("+밝게, 피부"), "\"'+밝게, 피부\"");

        assert!(!matches_scope(FinalDecision::Alternative, ExportScope::Selected));
        assert!(matches_scope(FinalDecision::Alternative, ExportScope::SelectedAndAlternative));
        assert!(!matches_scope(FinalDecision::Rejected, ExportScope::SelectedAndAlternative));

        let html = build_contact_sheet("본식 스냅", Some(50), &list, true);
        assert!(html.contains("본식 스냅"));
        assert!(html.contains("목표 50장"));
        assert!(html.contains("팔뚝 정리, 배경 사람 제거"));

        let html_en = build_contact_sheet("Wedding", Some(50), &list, false);
        assert!(html_en.contains("Selected 1 / target 50"));
    }
}
