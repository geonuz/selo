//! What a person decided in a project, in one JSON file: photos are named by their place in the folder, so the file
//! also fits a copy of the shoot in another folder.

use crate::pipeline::write_atomic;
use crate::{now_ms, Engine, EngineError, Result};
use cull_types::{CullSettings, UserMark};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

const FORMAT: &str = "selo-backup";
const VERSION: u32 = 1;
const DIR: &str = "backups";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Backup {
    format: String,
    version: u32,
    saved_at: i64,
    name: String,
    settings: CullSettings,
    target_count: Option<u32>,
    #[serde(default)]
    reviewer_a: String,
    #[serde(default)]
    reviewer_b: String,
    #[serde(default)]
    scene_labels: BTreeMap<u32, String>,
    photos: Vec<BackupPhoto>,
}

#[derive(Debug, Serialize, Deserialize)]
struct BackupPhoto {
    path: String,
    #[serde(flatten)]
    mark: UserMark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub path: String,
    pub name: String,
    pub saved_at: i64,
    /// Photos with a decision, stars, a label, a note or a vote.
    pub photos: usize,
    /// Those among them that this project does not have.
    pub missing: usize,
}

fn read(path: &Path) -> Result<Backup> {
    let bytes = std::fs::read(path).map_err(|e| EngineError::io(path, e))?;
    let bad = |message: String| EngineError::Remote { code: "badBackup".into(), message };
    let backup: Backup = serde_json::from_slice(&bytes).map_err(|e| bad(e.to_string()))?;
    if backup.format != FORMAT || backup.version > VERSION {
        return Err(bad(format!("{} {}", backup.format, backup.version)));
    }
    Ok(backup)
}

fn file_stamp(ms: i64) -> String {
    let utc = time::OffsetDateTime::from_unix_timestamp(ms / 1000).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    let t = utc.to_offset(time::UtcOffset::local_offset_at(utc).unwrap_or(time::UtcOffset::UTC));
    let (y, mo, d, h, m, s) = (t.year(), u8::from(t.month()), t.day(), t.hour(), t.minute(), t.second());
    format!("{y}{mo:02}{d:02}-{h:02}{m:02}{s:02}")
}

impl Engine {
    fn backup(&self, project_id: &str) -> Result<Backup> {
        let row = self.project_row(project_id)?;
        // Also the photos missing from the folder for now: their choices are kept, and would go with the project.
        let known = self.store.lock().known_photos(project_id)?;
        let state = self.state(project_id)?;
        let st = state.lock();
        let photos = known
            .into_iter()
            .filter_map(|a| Some(BackupPhoto { mark: st.marks.get(&a.id)?.clone(), path: a.rel_path }))
            .collect();
        Ok(Backup {
            format: FORMAT.into(),
            version: VERSION,
            saved_at: now_ms(),
            name: row.name,
            settings: row.settings,
            target_count: row.target_count,
            reviewer_a: row.reviewer_a,
            reviewer_b: row.reviewer_b,
            scene_labels: row.scene_labels,
            photos,
        })
    }

    pub fn backup_file_name(&self, project_id: &str) -> Result<String> {
        let name = self.project_row(project_id)?.name;
        let name: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
        Ok(format!("selo-backup-{name}-{}.json", file_stamp(now_ms())))
    }

    pub fn save_backup(&self, project_id: &str, path: &Path) -> Result<BackupInfo> {
        let backup = self.backup(project_id)?;
        write_atomic(path, &serde_json::to_vec_pretty(&backup)?)?;
        Ok(info(path, &backup, 0))
    }

    /// Before the choices of a project are erased or replaced.
    pub(crate) fn save_automatic_backup(&self, project_id: &str) -> Result<()> {
        let backup = self.backup(project_id)?;
        if backup.photos.iter().all(|p| p.mark == UserMark::default()) {
            return Ok(());
        }
        let path = self.backups_dir().join(format!(
            "{project_id}-{}-{:03}.json",
            file_stamp(backup.saved_at),
            backup.saved_at % 1000
        ));
        write_atomic(&path, &serde_json::to_vec_pretty(&backup)?)
    }

    fn backups_dir(&self) -> PathBuf {
        self.config.data_dir.join(DIR)
    }

    /// Where the automatic backups are, when this project has one.
    pub fn automatic_backups_of(&self, project_id: &str) -> Option<PathBuf> {
        let dir = self.backups_dir();
        let mut files = std::fs::read_dir(&dir).ok()?.flatten();
        files.any(|f| f.file_name().to_string_lossy().starts_with(project_id)).then_some(dir)
    }

    pub fn backup_info(&self, project_id: &str, path: &Path) -> Result<BackupInfo> {
        let backup = read(path)?;
        let known = self.store.lock().known_photos(project_id)?;
        let known: HashSet<String> = known.iter().map(|a| a.rel_path.to_lowercase()).collect();
        let missing = marked(&backup).filter(|p| !known.contains(&p.path.to_lowercase())).count();
        Ok(info(path, &backup, missing))
    }

    /// The project goes back to the choices in the file; photos without one there lose theirs.
    pub fn restore_backup(&self, project_id: &str, path: &Path) -> Result<()> {
        if self.is_running(project_id) {
            return Err(EngineError::AlreadyRunning);
        }
        let backup = read(path)?;
        self.save_automatic_backup(project_id)?;
        let mut row = self.project_row(project_id)?;
        let known = self.store.lock().known_photos(project_id)?;
        let state = self.state(project_id)?;
        let mut st = state.lock();
        let mut saved: HashMap<String, UserMark> =
            backup.photos.into_iter().map(|p| (p.path.to_lowercase(), p.mark)).collect();
        let marks: Vec<(String, UserMark)> = known
            .iter()
            .filter_map(|a| match saved.remove(&a.rel_path.to_lowercase()) {
                Some(mark) => Some((a.id.clone(), UserMark { rating: mark.rating.min(5), ..mark })),
                None => st.marks.contains_key(&a.id).then(|| (a.id.clone(), UserMark::default())),
            })
            .collect();
        row.settings = backup.settings;
        row.target_count = backup.target_count.filter(|&n| n > 0);
        row.reviewer_a = backup.reviewer_a;
        row.reviewer_b = backup.reviewer_b;
        row.scene_labels = backup.scene_labels;
        {
            let mut store = self.store.lock();
            store.save_marks(project_id, &marks, now_ms())?;
            store.upsert_project(&row)?;
        }
        st.marks.extend(marks);
        st.decide(&row.settings, row.target_count);
        let cached = st.cached_summary();
        drop(st);
        self.cache_summary(project_id, &cached);
        Ok(())
    }
}

fn marked(backup: &Backup) -> impl Iterator<Item = &BackupPhoto> {
    backup.photos.iter().filter(|p| p.mark != UserMark::default())
}

fn info(path: &Path, backup: &Backup, missing: usize) -> BackupInfo {
    BackupInfo {
        path: path.to_string_lossy().into_owned(),
        name: backup.name.clone(),
        saved_at: backup.saved_at,
        photos: marked(backup).count(),
        missing,
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::test_engine;
    use crate::view::MarkPatch;
    use crate::NullSink;
    use cull_types::Flag;
    use std::sync::Arc;

    #[test]
    fn choices_come_back_from_a_backup_even_in_another_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let shoot = |name: &str| {
            let folder = tmp.path().join(name);
            std::fs::create_dir_all(folder.join("Day 1")).unwrap();
            for file in ["Day 1/A.png", "B.png", "C.png"] {
                image::RgbImage::from_pixel(32, 24, image::Rgb([90; 3])).save(folder.join(file)).unwrap();
            }
            folder
        };
        let engine = test_engine(tmp.path(), Arc::new(NullSink));
        let first = engine.open_folder(&shoot("first"), true).unwrap().id;
        let mark = |project: &str, name: &str, patch: MarkPatch| {
            let photos = engine.get_project(project).unwrap().photos;
            let id = photos.iter().find(|p| p.file_name == name).unwrap().id.clone();
            engine.set_marks(project, &[id], patch).unwrap();
        };
        let marks = |project: &str| {
            let mut all: Vec<_> =
                engine.get_project(project).unwrap().photos.into_iter().map(|p| (p.rel_path, p.mark)).collect();
            all.sort_by(|a, b| a.0.cmp(&b.0));
            all
        };
        mark(&first, "A.png", MarkPatch { flag: Some(Flag::Reject), ..Default::default() });
        let note = Some("하늘 밝게".to_string());
        mark(&first, "B.png", MarkPatch { rating: Some(4), retouch_note: note, ..Default::default() });
        let wanted = marks(&first);
        let file = tmp.path().join("backup.json");
        let saved = engine.save_backup(&first, &file).unwrap();
        assert_eq!((saved.photos, saved.missing), (2, 0));

        // Back to the saved moment: later choices go, and stay in an automatic backup.
        mark(&first, "B.png", MarkPatch { rating: Some(1), ..Default::default() });
        mark(&first, "C.png", MarkPatch { flag: Some(Flag::Pick), ..Default::default() });
        let later = marks(&first);
        engine.restore_backup(&first, &file).unwrap();
        assert_eq!(marks(&first), wanted);
        let dir = engine.automatic_backups_of(&first).unwrap();
        let automatic = std::fs::read_dir(dir).unwrap().next().unwrap().unwrap().path();
        engine.restore_backup(&first, &automatic).unwrap();
        assert_eq!(marks(&first), later);

        let moved = shoot("moved");
        std::fs::remove_file(moved.join("B.png")).unwrap();
        let other = engine.open_folder(&moved, true).unwrap().id;
        assert!(engine.automatic_backups_of(&other).is_none());
        assert_eq!(engine.backup_info(&other, &file).unwrap().missing, 1);
        engine.restore_backup(&other, &file).unwrap();
        assert_eq!(marks(&other).last(), wanted.last());

        std::fs::write(&file, b"{}").unwrap();
        assert_eq!(engine.restore_backup(&other, &file).unwrap_err().code(), "badBackup");
    }

    #[test]
    fn choices_on_photos_missing_for_now_are_backed_up_too() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("shoot");
        std::fs::create_dir_all(folder.join("Day 1")).unwrap();
        for file in ["Day 1/A.png", "B.png"] {
            image::RgbImage::from_pixel(32, 24, image::Rgb([90; 3])).save(folder.join(file)).unwrap();
        }
        let engine = test_engine(tmp.path(), Arc::new(NullSink));
        let id = engine.open_folder(&folder, true).unwrap().id;
        let rating = |name: &str| {
            let photos = engine.get_project(&id).unwrap().photos;
            photos.iter().find(|p| p.file_name == name).unwrap().mark.rating
        };
        let photo = engine.get_project(&id).unwrap().photos.into_iter().find(|p| p.file_name == "A.png").unwrap().id;
        let rate = |stars: u8| MarkPatch { rating: Some(stars), ..Default::default() };
        engine.set_marks(&id, std::slice::from_ref(&photo), rate(5)).unwrap();
        let file = tmp.path().join("backup.json");
        engine.save_backup(&id, &file).unwrap();
        engine.set_marks(&id, &[photo], rate(2)).unwrap();

        // Opened without its sub-folders, the project no longer shows the rated photo.
        engine.open_folder(&folder, false).unwrap();
        assert_eq!(engine.get_project(&id).unwrap().photos.len(), 1);
        assert_eq!(engine.backup_info(&id, &file).unwrap().missing, 0);
        engine.restore_backup(&id, &file).unwrap();
        engine.open_folder(&folder, true).unwrap();
        assert_eq!(rating("A.png"), 5);

        engine.open_folder(&folder, false).unwrap();
        std::fs::remove_dir_all(engine.automatic_backups_of(&id).unwrap()).unwrap();
        engine.remove_project(&id).unwrap();
        engine.open_folder(&folder, true).unwrap();
        assert_eq!(rating("A.png"), 0);
        let dir = engine.automatic_backups_of(&id).expect("backed up before the removal");
        let file = std::fs::read_dir(dir).unwrap().next().unwrap().unwrap().path();
        engine.restore_backup(&id, &file).unwrap();
        assert_eq!(rating("A.png"), 5);
    }

    #[test]
    fn no_restore_during_an_analysis() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("shoot");
        std::fs::create_dir_all(&folder).unwrap();
        image::RgbImage::from_pixel(32, 24, image::Rgb([90; 3])).save(folder.join("A.png")).unwrap();
        let engine = test_engine(tmp.path(), Arc::new(NullSink));
        let id = engine.open_folder(&folder, true).unwrap().id;
        let file = tmp.path().join("backup.json");
        engine.save_backup(&id, &file).unwrap();
        engine.running.lock().insert(id.clone(), Arc::default());
        assert_eq!(engine.restore_backup(&id, &file).unwrap_err().code(), "alreadyRunning");
        engine.running.lock().remove(&id);
        engine.restore_backup(&id, &file).unwrap();
    }

    #[test]
    fn removing_a_project_leaves_a_backup_of_its_choices() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("shoot");
        std::fs::create_dir_all(&folder).unwrap();
        image::RgbImage::from_pixel(32, 24, image::Rgb([90; 3])).save(folder.join("A.png")).unwrap();
        let engine = test_engine(tmp.path(), Arc::new(NullSink));
        let id = engine.open_folder(&folder, true).unwrap().id;
        engine.remove_project(&id).unwrap();
        assert!(engine.automatic_backups_of(&id).is_none(), "nothing was chosen");

        engine.open_folder(&folder, true).unwrap();
        let photo = engine.get_project(&id).unwrap().photos[0].id.clone();
        engine.set_marks(&id, &[photo], MarkPatch { rating: Some(3), ..Default::default() }).unwrap();
        engine.remove_project(&id).unwrap();
        engine.open_folder(&folder, true).unwrap();
        assert_eq!(engine.get_project(&id).unwrap().photos[0].mark.rating, 0);
        let dir = engine.automatic_backups_of(&id).unwrap();
        let file = std::fs::read_dir(dir).unwrap().next().unwrap().unwrap().path();
        engine.restore_backup(&id, &file).unwrap();
        assert_eq!(engine.get_project(&id).unwrap().photos[0].mark.rating, 3);
    }
}
