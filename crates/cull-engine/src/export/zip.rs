//! Minimal ZIP writer (STORED entries, ZIP64 when needed): photos do not
//! compress, and each one is read only once from the NAS.

use super::ZIP_ARCHIVE_NAME;
use crate::{EngineError, Result};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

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

pub(super) fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &b in data {
        crc = CRC32_TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc
}

/// Write a standard ZIP (with automatic ZIP64 extension above 4 GB) using STORED entries
/// and single-pass streaming I/O (reads each source file once — halves NAS traffic).
pub(super) fn write_zip_stored(dest: &Path, files: &[PathBuf]) -> Result<()> {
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
