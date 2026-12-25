use cull_types::{ExifInfo, FileKind, PhotoAsset, SourceFile};
use image::RgbImage;
use std::path::Path;

mod exif;
mod exif_write;
mod fastjpeg;
mod fault;
mod jpeg;
mod makernote;
mod pixels;
mod raw;
mod scan;
mod source;
mod tiff;

pub use scan::natural_cmp;

use crate::exif::MetaBuilder;
use fault::{guard, FResult, Fault};
use raw::{Container, PreviewFormat, RawProbe};
use source::{ByteSource, FileSource};

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("i/o error on {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("unsupported file format: {0}")]
    Unsupported(String),
    #[error("no embedded preview found in {0}")]
    NoPreview(String),
    #[error("corrupt image data in {path}: {reason}")]
    Corrupt { path: String, reason: String },
}

pub type Result<T> = std::result::Result<T, DecodeError>;

/// A sub-folder holding this file is never scanned, so exported photos are not imported again.
pub const EXPORT_MARKER: &str = ".pelli-instant-export";

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub recursive: bool,
    pub pair_raw_jpeg: bool,
    pub skip_dir_prefixes: Vec<String>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        ScanOptions {
            recursive: true,
            pair_raw_jpeg: true,
            skip_dir_prefixes: vec!["_selo".into(), "_pelli".into(), ".".into(), "@eadir".into()],
        }
    }
}

pub fn scan_folder(root: &Path, opts: &ScanOptions) -> Result<Vec<PhotoAsset>> {
    scan::scan_folder(root, opts)
}

pub fn read_exif(path: &Path) -> Result<ExifInfo> {
    read_exif_inner(path).map_err(|f| f.into_error(path))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewSource {
    EmbeddedJpeg,
    File,
}

#[derive(Debug, Clone)]
pub struct DecodedPreview {
    pub image: RgbImage,
    pub source: PreviewSource,
    pub source_width: u32,
    pub source_height: u32,
    pub exif: ExifInfo,
    /// The colour profile written in a JPEG file.
    pub icc: Option<Vec<u8>>,
}

pub fn load_preview(file: &SourceFile, min_long_edge: u32) -> Result<DecodedPreview> {
    load_preview_inner(file, min_long_edge).map_err(|f| f.into_error(&file.path))
}

/// The EXIF orientation is written in the returned JPEG, not applied to its pixels.
pub fn best_jpeg_bytes(file: &SourceFile) -> Result<Vec<u8>> {
    best_jpeg_bytes_inner(file).map_err(|f| f.into_error(&file.path))
}

/// The EXIF orientation is not applied.
pub fn decode_jpeg(data: &[u8], min_long_edge: u32) -> Result<RgbImage> {
    jpeg::decode_scaled(data, min_long_edge).map_err(|f| f.into_error(Path::new("<memory>")))
}

pub fn resize_long_edge(img: &RgbImage, long_edge: u32) -> RgbImage {
    let (w, h) = img.dimensions();
    if w.max(h) <= long_edge || long_edge == 0 {
        return img.clone();
    }
    let (nw, nh) = pixels::fit_long_edge(w, h, long_edge);
    pixels::resize_exact(img, nw, nh, fast_image_resize::FilterType::CatmullRom)
}

pub fn encode_jpeg(img: &RgbImage, quality: u8) -> Vec<u8> {
    pixels::encode_jpeg(img, quality, None)
}

/// The photo at the size of a screen, upright and with its colour profile.
pub fn screen_jpeg(file: &SourceFile, long_edge: u32, quality: u8) -> Result<Vec<u8>> {
    let p = load_preview(file, long_edge)?;
    Ok(pixels::encode_jpeg(&resize_long_edge(&p.image, long_edge), quality, p.icc.as_deref()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedPreview {
    pub offset: u64,
    pub len: u64,
    pub width: u32,
    pub height: u32,
    pub is_jpeg: bool,
}

#[derive(Debug, Clone)]
pub struct PreviewProbe {
    pub previews: Vec<EmbeddedPreview>,
    pub chosen: Option<EmbeddedPreview>,
    pub bytes_read: u64,
}

pub fn probe_previews(path: &Path, min_long_edge: u32) -> Result<PreviewProbe> {
    let run = || -> FResult<PreviewProbe> {
        let mut src = FileSource::open(path)?;
        let probe = probe_raw(&mut src)?;
        let conv = |p: &raw::Preview| EmbeddedPreview {
            offset: p.offset,
            len: p.len,
            width: p.width,
            height: p.height,
            is_jpeg: p.format == PreviewFormat::Jpeg,
        };
        Ok(PreviewProbe {
            previews: probe.previews.iter().map(conv).collect(),
            chosen: probe.cheapest_for(min_long_edge).map(conv),
            bytes_read: src.bytes_read(),
        })
    };
    run().map_err(|f| f.into_error(path))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handling {
    Jpeg,
    Image,
    Heif,
    Raw,
}

fn handling(head: &[u8], kind: Option<FileKind>) -> Handling {
    match raw::sniff(head) {
        Container::Jpeg => Handling::Jpeg,
        Container::Png => Handling::Image,
        Container::Heif => Handling::Heif,
        Container::Tiff if kind == Some(FileKind::Tiff) => Handling::Image,
        Container::Tiff | Container::Cr3 | Container::Raf | Container::Unknown => Handling::Raw,
    }
}

fn kind_of(path: &Path) -> Option<FileKind> {
    path.extension().and_then(|e| e.to_str()).and_then(FileKind::from_extension)
}

fn read_exif_inner(path: &Path) -> FResult<ExifInfo> {
    let mut src = FileSource::open(path)?;
    let head = src.read_upto(0, 64)?;
    match handling(&head, kind_of(path)) {
        Handling::Jpeg => {
            let len = src.len();
            let h = jpeg::read_header(&mut src, 0, len)?;
            Ok(jpeg_meta(&mut src, &h).finish(false))
        }
        Handling::Image => Ok(image_meta(&mut src, &head)?.finish(false)),
        Handling::Heif => Ok(heif_meta(path).finish(false)),
        Handling::Raw => match raw::probe(&mut src, false) {
            Ok(p) => Ok(p.meta.finish(true)),
            Err(Fault::Unsupported(_)) => Ok(ExifInfo { orientation: 1, ..Default::default() }),
            Err(e) => Err(e),
        },
    }
}

fn jpeg_meta(src: &mut dyn ByteSource, h: &jpeg::JpegHeader) -> MetaBuilder {
    let mut m = MetaBuilder::default();
    if let Some((off, len)) = h.exif {
        if let Ok(b) = src.read_at(off, len) {
            m.read_tiff_bytes(&b);
        }
    }
    if let Some((off, len)) = h.xmp {
        if let Ok(b) = src.read_at(off, len) {
            m.read_xmp(&b);
        }
    }
    m.image_dims = Some((h.width, h.height));
    m
}

fn image_meta(src: &mut dyn ByteSource, head: &[u8]) -> FResult<MetaBuilder> {
    let mut m = MetaBuilder::default();
    if raw::sniff(head) == Container::Png {
        let mut pos = 8u64;
        for _ in 0..4096 {
            let Ok(h) = src.read_at(pos, 8) else { break };
            let len = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as u64;
            match &h[4..8] {
                b"IHDR" if len >= 8 => {
                    let d = src.read_at(pos + 8, 8)?;
                    let w = u32::from_be_bytes([d[0], d[1], d[2], d[3]]);
                    let hh = u32::from_be_bytes([d[4], d[5], d[6], d[7]]);
                    m.image_dims = Some((w, hh));
                }
                b"eXIf" if len <= tiff::MAX_VALUE as u64 => {
                    if let Ok(b) = src.read_at(pos + 8, len as usize) {
                        m.read_tiff_bytes(&b);
                    }
                }
                b"IDAT" | b"IEND" => break,
                _ => {}
            }
            pos += 12 + len;
        }
    } else {
        let t = tiff::Tiff::parse(src, 0)?;
        let ifd0 = t.read_ifd(src, t.ifd0)?;
        m.read_tiff(src, &t, &ifd0);
        let w = ifd0.get(0x0100).and_then(|e| t.uint(src, e));
        let h = ifd0.get(0x0101).and_then(|e| t.uint(src, e));
        if let (Some(w), Some(h)) = (w, h) {
            m.image_dims = Some((w, h));
        }
    }
    Ok(m)
}

fn heif_meta(path: &Path) -> MetaBuilder {
    let mut m = MetaBuilder::default();
    let exif = std::fs::File::open(path).ok().and_then(|f| exif_container(&mut std::io::BufReader::new(f)));
    if let Some(buf) = exif {
        m.read_tiff_bytes(&buf);
    }
    m
}

fn exif_container(r: &mut std::io::BufReader<std::fs::File>) -> Option<Vec<u8>> {
    let reader = kamadak_exif::Reader::new();
    let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| reader.read_from_container(r))).ok()?;
    parsed.ok().map(|e| e.buf().to_vec())
}

fn upright(w: u32, h: u32, orientation: u8) -> (u32, u32) {
    if (5..=8).contains(&orientation) {
        (h, w)
    } else {
        (w, h)
    }
}

fn load_preview_inner(file: &SourceFile, min_long_edge: u32) -> FResult<DecodedPreview> {
    let path = &file.path;
    let mut src = FileSource::open(path)?;
    let head = src.read_upto(0, 64)?;
    match handling(&head, Some(file.kind)) {
        Handling::Jpeg => {
            let len = src.len();
            let h = jpeg::read_header(&mut src, 0, len)?;
            let exif = jpeg_meta(&mut src, &h).finish(false);
            let (sw, sh) = upright(h.width, h.height, exif.orientation);
            // The ~1616 px copy a camera stores in its JPEG (MPF) decodes 10x faster than the 24 MP image.
            if let Some(img) = mpf_preview(&mut src, &h, min_long_edge) {
                return Ok(DecodedPreview {
                    image: pixels::orient(img, exif.orientation),
                    source: PreviewSource::File,
                    source_width: sw,
                    source_height: sh,
                    exif,
                    icc: None,
                });
            }
            let data = src.read_at(0, usize::try_from(len).unwrap_or(usize::MAX))?;
            let img = jpeg::decode_scaled(&data, min_long_edge)?;
            Ok(DecodedPreview {
                image: pixels::orient(img, exif.orientation),
                source: PreviewSource::File,
                source_width: sw,
                source_height: sh,
                exif,
                icc: jpeg::icc_profile(&data),
            })
        }
        Handling::Image => match decode_image_file(path, &mut src, &head) {
            Ok((img, exif)) => {
                let (sw, sh) = upright(img.width(), img.height(), exif.orientation);
                let img = pixels::reduce_pow2(img, min_long_edge);
                Ok(DecodedPreview {
                    image: pixels::orient(img, exif.orientation),
                    source: PreviewSource::File,
                    source_width: sw,
                    source_height: sh,
                    exif,
                    icc: None,
                })
            }
            Err(e) if raw::sniff(&head) == Container::Tiff => {
                raw_preview(&mut src, min_long_edge).map_err(|raw_err| match raw_err {
                    Fault::NoPreview => e,
                    other => other,
                })
            }
            Err(e) => Err(e),
        },
        Handling::Heif => Err(heif_unsupported()),
        Handling::Raw => raw_preview(&mut src, min_long_edge),
    }
}

fn mpf_preview(src: &mut FileSource, h: &jpeg::JpegHeader, min_long_edge: u32) -> Option<RgbImage> {
    let (off, len) = h.mpf?;
    let index = src.read_at(off, len.min(64 * 1024)).ok()?;
    let ratio = h.width as f32 / h.height.max(1) as f32;
    for (at, size) in jpeg::mpf_previews(&index, off) {
        if size > src.len() / 2 || at.saturating_add(size) > src.len() {
            continue;
        }
        let Ok(bytes) = src.read_at(at, size as usize) else { continue };
        let Ok(ph) = jpeg::read_header_mem(&bytes) else { continue };
        let same_frame = ((ph.width as f32 / ph.height.max(1) as f32) / ratio - 1.0).abs() < 0.01;
        if ph.width.max(ph.height) >= min_long_edge && ph.width.max(ph.height) < h.width.max(h.height) && same_frame {
            match jpeg::decode_scaled(&bytes, min_long_edge) {
                Ok(img) => return Some(img),
                Err(e) => log::debug!("MPF preview at {at} undecodable: {e:?}"),
            }
        }
    }
    None
}

fn heif_unsupported() -> Fault {
    Fault::Unsupported("HEIF/HEIC decoding is not available (no permissive HEVC decoder)".into())
}

fn decode_image_file(path: &Path, src: &mut FileSource, head: &[u8]) -> FResult<(RgbImage, ExifInfo)> {
    let exif = image_meta(src, head)?.finish(false);
    let img = guard("image", || {
        let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(1 << 30);
        reader.limits(limits);
        let img = reader.decode().map_err(image_err)?;
        Ok(img.into_rgb8())
    })?;
    Ok((img, exif))
}

fn image_err(e: image::ImageError) -> Fault {
    match e {
        image::ImageError::IoError(e) => Fault::Io(e),
        image::ImageError::Unsupported(u) => Fault::Unsupported(u.to_string()),
        other => Fault::Corrupt(other.to_string()),
    }
}

fn probe_raw(src: &mut FileSource) -> FResult<RawProbe> {
    let probe = raw::probe(src, true)?;
    if probe.previews.is_empty() {
        return Err(match &probe.unsupported {
            Some(why) => Fault::Unsupported(why.clone()),
            None => Fault::NoPreview,
        });
    }
    Ok(probe)
}

fn raw_preview(src: &mut FileSource, min_long_edge: u32) -> FResult<DecodedPreview> {
    let probe = probe_raw(src)?;
    let exif = probe.meta.finish(true);
    let first = probe.cheapest_for(min_long_edge);
    let mut rest: Vec<&raw::Preview> =
        probe.previews.iter().filter(|p| first.is_none_or(|f| f.offset != p.offset)).collect();
    rest.sort_by_key(|p| std::cmp::Reverse(p.pixels()));
    let order = first.into_iter().chain(rest);

    let mut last = Fault::NoPreview;
    for p in order {
        match decode_preview(src, p, min_long_edge) {
            Ok(img) => {
                let (sw, sh) = upright(p.width, p.height, exif.orientation);
                log::debug!(
                    "preview {}x{} at {} ({} bytes, {:?}); {} bytes read",
                    p.width,
                    p.height,
                    p.offset,
                    p.len,
                    p.origin,
                    src.bytes_read()
                );
                return Ok(DecodedPreview {
                    image: pixels::orient(img, exif.orientation),
                    source: PreviewSource::EmbeddedJpeg,
                    source_width: sw,
                    source_height: sh,
                    exif,
                    icc: None,
                });
            }
            Err(e) => {
                log::debug!("preview at {} undecodable: {e:?}", p.offset);
                last = e;
            }
        }
    }
    Err(last)
}

fn decode_preview(src: &mut FileSource, p: &raw::Preview, min_long_edge: u32) -> FResult<RgbImage> {
    let bytes = src.read_at(p.offset, usize::try_from(p.len).unwrap_or(usize::MAX))?;
    match p.format {
        PreviewFormat::Jpeg => jpeg::decode_scaled(&bytes, min_long_edge),
        PreviewFormat::Rgb8 => {
            let img =
                RgbImage::from_raw(p.width, p.height, bytes).ok_or_else(|| Fault::corrupt("short RGB preview"))?;
            Ok(pixels::reduce_pow2(img, min_long_edge))
        }
    }
}

fn best_jpeg_bytes_inner(file: &SourceFile) -> FResult<Vec<u8>> {
    let path = &file.path;
    let mut src = FileSource::open(path)?;
    let head = src.read_upto(0, 64)?;
    match handling(&head, Some(file.kind)) {
        Handling::Jpeg => Ok(src.read_at(0, usize::try_from(src.len()).unwrap_or(usize::MAX))?),
        Handling::Image => match decode_image_file(path, &mut src, &head) {
            Ok((img, exif)) => reencode(&img, &exif),
            Err(e) if raw::sniff(&head) == Container::Tiff => {
                raw_best_jpeg(&mut src).map_err(|raw_err| match raw_err {
                    Fault::NoPreview => e,
                    other => other,
                })
            }
            Err(e) => Err(e),
        },
        Handling::Heif => Err(heif_unsupported()),
        Handling::Raw => raw_best_jpeg(&mut src),
    }
}

fn reencode(img: &RgbImage, exif: &ExifInfo) -> FResult<Vec<u8>> {
    let jpeg_bytes = pixels::encode_jpeg(img, 92, None);
    let h = jpeg::read_header_mem(&jpeg_bytes)?;
    Ok(with_exif(&jpeg_bytes, &h, exif))
}

fn with_exif(jpeg_bytes: &[u8], h: &jpeg::JpegHeader, exif: &ExifInfo) -> Vec<u8> {
    match jpeg::app1_segment(&exif_write::from_info(exif)) {
        Some(seg) => jpeg::set_exif_segment(jpeg_bytes, h, &seg),
        None => jpeg_bytes.to_vec(),
    }
}

fn raw_best_jpeg(src: &mut FileSource) -> FResult<Vec<u8>> {
    let probe = probe_raw(src)?;
    let exif = probe.meta.finish(true);
    let raw_orientation = probe.meta.orientation_tag();
    let mut previews: Vec<&raw::Preview> = probe.previews.iter().collect();
    previews.sort_by_key(|p| (std::cmp::Reverse(p.pixels()), p.format != PreviewFormat::Jpeg));
    let mut last = Fault::NoPreview;
    for p in previews {
        let bytes = src.read_at(p.offset, usize::try_from(p.len).unwrap_or(usize::MAX))?;
        let result = match p.format {
            PreviewFormat::Rgb8 => match RgbImage::from_raw(p.width, p.height, bytes) {
                Some(img) => reencode(&img, &exif),
                None => Err(Fault::corrupt("short RGB preview")),
            },
            PreviewFormat::Jpeg => fix_embedded_orientation(bytes, &exif, raw_orientation),
        };
        match result {
            Ok(b) => return Ok(b),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn fix_embedded_orientation(mut bytes: Vec<u8>, exif: &ExifInfo, raw_orientation: Option<u8>) -> FResult<Vec<u8>> {
    if let Some(end) = jpeg::stream_end(&bytes, 0) {
        bytes.truncate(end);
    }
    let h = jpeg::read_header_mem(&bytes)?;
    if h.exif.is_none() {
        return Ok(with_exif(&bytes, &h, exif));
    }
    match (jpeg::orientation_slot(&bytes, &h), raw_orientation) {
        (Some(slot), Some(o)) if slot.value != o as u16 => {
            let v = slot.endian.put_u16(o as u16);
            if let Some(dst) = bytes.get_mut(slot.pos..slot.pos + 2) {
                dst.copy_from_slice(&v);
            }
            Ok(bytes)
        }
        (None, Some(o)) if o != 1 => Ok(with_exif(&bytes, &h, exif)),
        _ => Ok(bytes),
    }
}

#[cfg(test)]
mod tests;
