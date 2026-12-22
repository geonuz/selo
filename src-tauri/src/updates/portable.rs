//! How the portable copy replaces itself with a new portable ZIP.
//!
//! Windows lets a running program and its libraries be renamed, but not
//! overwritten or deleted. So the new files are unpacked and tried in
//! `.update`, beside `selo.exe`, then trade places with the old ones; the next
//! start deletes the folder. Files the ZIP does not have, `data` first of all,
//! stay as they are.

use std::fs;
use std::io::{self, Cursor, Error};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

const WORK: &str = ".update";
/// The name of the app in the ZIP; the user may have renamed theirs.
const PROGRAM: &str = "selo.exe";
/// `selo.exe --self-check` starts and stops: it can run on this computer.
pub const SELF_CHECK: &str = "--self-check";
/// A virus scanner reads a new program before its first start.
const SELF_CHECK_LIMIT: Duration = Duration::from_secs(120);

/// The start-up clean-up and an update never share the folder.
static WORK_FOLDER: Mutex<()> = Mutex::new(());

fn work_folder() -> MutexGuard<'static, ()> {
    WORK_FOLDER.lock().unwrap_or_else(|e| e.into_inner())
}

/// A new version unpacked in `.update/new`, ready to replace this one.
pub struct Unpacked {
    folder: PathBuf,
    program: PathBuf,
    /// Relative to the folder of the app, `selo.exe` last.
    files: Vec<PathBuf>,
}

/// Unpacks `zip`, whose signature is already verified, beside `program`, the
/// running app, and checks that the new version starts.
pub fn unpack(zip: &[u8], program: &Path) -> io::Result<Unpacked> {
    let unpacked = extract(zip, program)?;
    if let Err(e) = self_check(&unpacked.fresh().join(PROGRAM)) {
        unpacked.discard();
        return Err(e);
    }
    Ok(unpacked)
}

fn extract(zip: &[u8], program: &Path) -> io::Result<Unpacked> {
    let _guard = work_folder();
    let folder = program.parent().ok_or_else(|| Error::other("the app has no folder"))?.to_path_buf();
    remove_folder(&folder.join(WORK))?;
    let mut unpacked = Unpacked { folder, program: program.to_path_buf(), files: Vec::new() };
    if let Err(e) = unpacked.extract_files(zip) {
        unpacked.discard();
        return Err(e);
    }
    Ok(unpacked)
}

impl Unpacked {
    fn fresh(&self) -> PathBuf {
        self.folder.join(WORK).join("new")
    }

    fn old(&self) -> PathBuf {
        self.folder.join(WORK).join("old")
    }

    fn extract_files(&mut self, zip: &[u8]) -> io::Result<()> {
        let mut archive = zip::ZipArchive::new(Cursor::new(zip)).map_err(Error::other)?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(Error::other)?;
            if entry.is_dir() {
                continue;
            }
            let file = entry.enclosed_name().and_then(|path| in_app_folder(&path));
            let file = file.ok_or_else(|| Error::other("unexpected file in the update"))?;
            let target = self.fresh().join(&file);
            create_parent(&target)?;
            io::copy(&mut entry, &mut fs::File::create(&target)?)?;
            self.files.push(file);
        }
        for needed in [PROGRAM, crate::PORTABLE_MARKER] {
            if !self.files.iter().any(|f| f == Path::new(needed)) {
                return Err(Error::other(format!("the update has no {needed}")));
            }
        }
        // Until the program itself changes, an interrupted update leaves the
        // old version, which offers the update again.
        self.files.sort_by_key(|f| f == Path::new(PROGRAM));
        Ok(())
    }

    /// Puts the new files in place of the old ones. On failure every file
    /// goes back where it was.
    pub fn replace(&self) -> io::Result<()> {
        let _guard = work_folder();
        let dropped = self.dropped_models();
        let mut moves: Vec<(PathBuf, PathBuf)> = Vec::new();
        let result = self.files.iter().try_for_each(|file| {
            let target = if file == Path::new(PROGRAM) { self.program.clone() } else { self.folder.join(file) };
            if target.exists() {
                move_file(&target, &self.old().join(file))?;
                moves.push((target.clone(), self.old().join(file)));
            }
            move_file(&self.fresh().join(file), &target)?;
            moves.push((self.fresh().join(file), target));
            Ok(())
        });
        if let Err(e) = result {
            let mut restored = true;
            for (from, to) in moves.iter().rev() {
                if let Err(e) = move_file(to, from) {
                    restored = false;
                    log::error!("Could not put a file back after a failed update: {e}");
                }
            }
            if restored {
                let _ = fs::remove_dir_all(self.folder.join(WORK));
            }
            return Err(e);
        }
        for model in dropped {
            if let Err(e) = move_file(&self.folder.join(&model), &self.old().join(&model)) {
                log::warn!("Could not remove a model selo no longer uses: {e}");
            }
        }
        Ok(())
    }

    /// The models this version came with and the new one does not.
    fn dropped_models(&self) -> Vec<PathBuf> {
        let manifest = fs::read(self.folder.join("models/manifest.json")).unwrap_or_default();
        let manifest: serde_json::Value = serde_json::from_slice(&manifest).unwrap_or_default();
        let names = manifest["models"].as_array().into_iter().flatten().filter_map(|m| m["file"].as_str());
        names
            .filter(|name| Path::new(name).file_name().is_some_and(|f| f == *name))
            .map(|name| Path::new("models").join(name))
            .filter(|model| !self.files.contains(model) && self.folder.join(model).is_file())
            .collect()
    }

    pub fn discard(&self) {
        let _ = fs::remove_dir_all(self.folder.join(WORK));
    }
}

/// Where a file of the ZIP goes: everything sits in one `selo` folder there.
/// `None` for what an update must never write.
fn in_app_folder(path: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    parts.next()?;
    let file = parts.as_path();
    let first = match file.components().next()? {
        Component::Normal(first) => first,
        _ => return None,
    };
    let kept = first.eq_ignore_ascii_case("data") || first.eq_ignore_ascii_case(WORK);
    (!kept).then(|| file.to_path_buf())
}

fn create_parent(path: &Path) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)
}

/// Renames a file; a virus scanner may hold it for a moment.
fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    create_parent(to)?;
    let mut tries = 1;
    loop {
        match fs::rename(from, to) {
            Err(e) if tries < 5 && e.kind() != io::ErrorKind::NotFound => tries += 1,
            result => return result,
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn remove_folder(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn self_check(program: &Path) -> io::Result<()> {
    let mut process = Command::new(program).arg(SELF_CHECK).spawn()?;
    let started = Instant::now();
    loop {
        if let Some(status) = process.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(Error::other(format!("the new version does not start ({status})")))
            };
        }
        if started.elapsed() > SELF_CHECK_LIMIT {
            let _ = process.kill();
            let _ = process.wait();
            return Err(Error::other("the new version does not start"));
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Deletes what the last update left. The previous version may still be
/// closing.
pub fn clean_up(program: &Path) {
    let Some(work) = program.parent().map(|folder| folder.join(WORK)) else { return };
    let _guard = work_folder();
    for _ in 0..20 {
        if remove_folder(&work).is_ok() {
            return;
        }
        thread::sleep(Duration::from_millis(500));
    }
    log::warn!("The files of the previous version could not be deleted; the next start tries again");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.add_directory("selo/", zip::write::SimpleFileOptions::default()).unwrap();
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn write(folder: &Path, file: &str, text: &str) {
        create_parent(&folder.join(file)).unwrap();
        fs::write(folder.join(file), text).unwrap();
    }

    fn read(folder: &Path, file: &str) -> String {
        fs::read_to_string(folder.join(file)).unwrap()
    }

    /// Version 1, with the user's data and a file of theirs.
    fn copy_in(folder: &Path) {
        write(folder, "selo.exe", "app 1");
        write(folder, "portable.txt", "1");
        write(
            folder,
            "models/manifest.json",
            r#"{"models":[{"file":"a.onnx"},{"file":"b.onnx"},{"file":"../x.txt"}]}"#,
        );
        write(folder, "models/a.onnx", "a 1");
        write(folder, "models/b.onnx", "b 1");
        write(folder, "models/mine.onnx", "mine");
        write(folder, "data/library.sqlite", "projects");
        write(folder, "x.txt", "x");
    }

    fn version_2() -> Vec<u8> {
        zip_of(&[
            ("selo/selo.exe", "app 2"),
            ("selo/portable.txt", "2"),
            ("selo/new.dll", "dll 2"),
            ("selo/models/manifest.json", "{}"),
            ("selo/models/a.onnx", "a 2"),
        ])
    }

    #[test]
    fn an_update_replaces_the_app_and_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        copy_in(folder);
        let unpacked = extract(&version_2(), &folder.join("selo.exe")).unwrap();
        assert_eq!(read(folder, "selo.exe"), "app 1", "nothing changes before it is asked");
        assert_eq!(unpacked.files.last().unwrap(), Path::new("selo.exe"));
        unpacked.replace().unwrap();

        assert_eq!(read(folder, "selo.exe"), "app 2");
        assert_eq!(read(folder, "new.dll"), "dll 2");
        assert_eq!(read(folder, "models/a.onnx"), "a 2");
        assert!(!folder.join("models/b.onnx").exists(), "a model the new version dropped");
        assert_eq!(read(folder, "models/mine.onnx"), "mine");
        assert_eq!(read(folder, "data/library.sqlite"), "projects");
        assert_eq!(read(folder, "x.txt"), "x");

        clean_up(&folder.join("selo.exe"));
        assert!(!folder.join(WORK).exists());
    }

    #[test]
    fn a_renamed_app_keeps_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        write(folder, "photos.exe", "app 1");
        extract(&version_2(), &folder.join("photos.exe")).unwrap().replace().unwrap();
        assert_eq!(read(folder, "photos.exe"), "app 2");
        assert!(!folder.join("selo.exe").exists());
    }

    #[test]
    fn a_failed_update_puts_every_file_back() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        copy_in(folder);
        let unpacked = extract(&version_2(), &folder.join("selo.exe")).unwrap();
        // The last step fails, with every other file already replaced.
        fs::remove_file(unpacked.fresh().join("selo.exe")).unwrap();
        assert!(unpacked.replace().is_err());

        assert_eq!(read(folder, "selo.exe"), "app 1");
        assert_eq!(read(folder, "portable.txt"), "1");
        assert_eq!(read(folder, "models/a.onnx"), "a 1");
        assert_eq!(read(folder, "models/b.onnx"), "b 1");
        assert!(!folder.join("new.dll").exists());
        assert!(!folder.join(WORK).exists());
    }

    #[test]
    fn a_zip_that_is_not_the_app_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("selo.exe");
        let whole = [("selo/selo.exe", "app"), ("selo/portable.txt", "")];
        for extra in ["selo/data/library.sqlite", "selo/Data/x", "selo/.update/x", "selo/../../x", "loose.txt"] {
            let mut files = whole.to_vec();
            files.push((extra, "x"));
            assert!(extract(&zip_of(&files), &program).is_err(), "{extra}");
        }
        assert!(extract(&zip_of(&whole[..1]), &program).is_err(), "not a portable copy");
        assert!(extract(b"not a zip", &program).is_err());
        assert!(!dir.path().join(WORK).exists());
    }

    #[cfg(windows)]
    #[test]
    fn the_new_version_must_start() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        copy_in(folder);
        assert!(unpack(&version_2(), &folder.join("selo.exe")).is_err(), "a text file is no program");
        assert_eq!(read(folder, "selo.exe"), "app 1");
        assert!(!folder.join(WORK).exists());
    }
}
