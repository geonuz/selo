use crate::view::ExportError;
use crate::{EngineError, Result};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufWriter, Error, Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

/// ZIP dates are local times, from 1980 to 2107.
fn zip_date(file: &File) -> Option<DateTime> {
    let modified = file.metadata().ok()?.modified().ok()?;
    let utc = time::OffsetDateTime::from(modified);
    let t = utc.to_offset(time::UtcOffset::local_offset_at(utc).unwrap_or(time::UtcOffset::UTC));
    DateTime::from_date_and_time(
        u16::try_from(t.year()).ok()?,
        t.month().into(),
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
    )
    .ok()
}

fn free_name(src: &Path, used: &mut HashSet<String>) -> String {
    let text = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().into_owned());
    let mut name = text(src.file_name()).unwrap_or_else(|| "photo".into());
    let stem = text(src.file_stem()).unwrap_or_else(|| "photo".into());
    let ext = text(src.extension()).map(|e| format!(".{e}")).unwrap_or_default();
    let mut n = 1;
    while !used.insert(name.to_lowercase()) {
        name = format!("{stem}-{n}{ext}");
        n += 1;
    }
    name
}

/// Photos are already compressed: they are stored as they are. `files` are photo ids and paths.
/// A photo that cannot be read is left out and returned; without any readable photo, no archive is written.
pub(super) fn write_zip(dest: &Path, files: &[(&str, PathBuf)]) -> Result<Vec<ExportError>> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| EngineError::io(parent, e))?;
    }
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dest.with_file_name(format!(".{name}.selo-tmp"));
    let result = (|| -> std::io::Result<Vec<ExportError>> {
        let mut zip = ZipWriter::new(BufWriter::with_capacity(256 * 1024, File::create(&tmp)?));
        let mut buf = vec![0u8; 256 * 1024];
        let mut used = HashSet::new();
        let mut added = 0;
        let mut unread = Vec::new();
        let mut fail = |id: &str, src: &Path, e: Error| {
            unread.push(ExportError { photo_id: id.to_string(), message: EngineError::io(src, e).to_string() });
        };
        'files: for (id, src) in files {
            let (mut file, size) = match File::open(src).and_then(|f| Ok((f.metadata()?.len(), f))) {
                Ok((size, f)) => (f, size),
                Err(e) => {
                    fail(id, src, e);
                    continue;
                }
            };
            let options = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored)
                .large_file(size >= u32::MAX as u64)
                .last_modified_time(zip_date(&file).unwrap_or_default());
            zip.start_file(free_name(src, &mut used), options).map_err(Error::other)?;
            loop {
                match file.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => zip.write_all(&buf[..n])?,
                    Err(e) => {
                        zip.abort_file().map_err(Error::other)?;
                        fail(id, src, e);
                        continue 'files;
                    }
                }
            }
            added += 1;
        }
        zip.finish().map_err(Error::other)?.into_inner().map_err(|e| e.into_error())?;
        if added == 0 {
            std::fs::remove_file(&tmp)?;
        } else {
            std::fs::rename(&tmp, dest)?;
        }
        Ok(unread)
    })();
    result.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        EngineError::io(dest, e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_archive_keeps_names_dates_and_bytes_and_reports_a_missing_photo() {
        let tmp = tempfile::tempdir().unwrap();
        let write = |rel: &str, bytes: &[u8]| {
            let path = tmp.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let first = write("a/IMG_1.JPG", b"first");
        let taken = time::Date::from_calendar_date(2024, time::Month::May, 18).unwrap().midnight().assume_utc()
            + time::Duration::hours(12);
        File::options().write(true).open(&first).unwrap().set_modified(taken.into()).unwrap();
        let files = [
            ("1", first),
            ("gone", tmp.path().join("a/IMG_2.JPG")),
            ("3", write("b/img_1.jpg", b"second")),
            ("4", write("신부.jpg", b"third")),
        ];
        let dest = tmp.path().join("out.zip");
        let unread = write_zip(&dest, &files).unwrap();
        assert_eq!(unread.iter().map(|e| e.photo_id.as_str()).collect::<Vec<_>>(), ["gone"]);
        assert!(unread[0].message.contains("IMG_2.JPG"));

        let mut archive = zip::ZipArchive::new(File::open(&dest).unwrap()).unwrap();
        for (name, bytes) in [("IMG_1.JPG", &b"first"[..]), ("img_1-1.jpg", b"second"), ("신부.jpg", b"third")] {
            let mut content = Vec::new();
            archive.by_name(name).unwrap().read_to_end(&mut content).unwrap();
            assert_eq!(content, bytes, "{name}");
        }
        assert_eq!(archive.len(), 3);
        let date = archive.by_name("IMG_1.JPG").unwrap().last_modified().unwrap();
        assert_eq!((date.year(), date.month()), (2024, 5));
        assert!((17..=19).contains(&date.day()));
    }

    #[test]
    fn no_archive_without_a_readable_photo() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("out.zip");
        assert_eq!(write_zip(&dest, &[("1", tmp.path().join("gone.jpg"))]).unwrap().len(), 1);
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
    }
}
