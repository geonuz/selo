//! Download of the pack's files: resumed where it stopped, each file checked
//! against its SHA-256 then renamed into place.

use super::{part_path, stamp, ModelPackState};
use crate::redact::redact;
use crate::Engine;
use cull_ml::PackFile;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Attempts per file (network errors resume; a checksum mismatch starts the
/// file over).
pub(super) const ATTEMPTS_PER_FILE: usize = 3;
const READ_CHUNK: usize = 256 * 1024;

/// Why a download stopped.
#[derive(Debug)]
pub(super) enum Stop {
    Cancelled,
    /// `model`: manifest id of the file that failed, when one did.
    Failed {
        code: &'static str,
        message: String,
        model: Option<String>,
    },
}

fn failed(code: &'static str, message: impl Into<String>) -> Stop {
    Stop::Failed { code, message: message.into(), model: None }
}

impl Stop {
    /// The failure of file `f`.
    pub(super) fn of(self, f: &PackFile) -> Stop {
        match self {
            Stop::Failed { code, message, model: None } => Stop::Failed { code, message, model: Some(f.id.clone()) },
            other => other,
        }
    }
}

fn io_stop(path: &Path, e: std::io::Error) -> Stop {
    if e.kind() == std::io::ErrorKind::StorageFull {
        failed("diskFull", format!("{}: {e}", path.display()))
    } else {
        failed("internal", format!("{}: {e}", path.display()))
    }
}

/// Optional base URL override (`SELO_MODELS_BASE_URL` or `PELLI_MODELS_BASE_URL`):
/// downloads every pack file from `<base>/<file name>` (useful for local mirrors
/// or self-hosted releases).
pub(super) fn custom_base_url() -> Option<String> {
    for var in ["SELO_MODELS_BASE_URL", "PELLI_MODELS_BASE_URL"] {
        if let Ok(base) = std::env::var(var) {
            let base = base.trim().trim_end_matches('/');
            if base.starts_with("http://") || base.starts_with("https://") {
                return Some(base.to_string());
            }
        }
    }
    None
}

/// File name → URL.
pub(super) type Urls = HashMap<String, String>;

fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig};
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .user_agent(format!("selo/{} ({})", env!("CARGO_PKG_VERSION"), crate::system::platform()))
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .proxy(ureq::Proxy::try_from_env())
        .build()
        .into()
}

/// Progress of a download, shared by the files.
struct Progress {
    received: u64,
    total: u64,
    /// Bytes per second, smoothed.
    rate: Option<f64>,
    window: (Instant, u64),
}

impl Progress {
    fn add(&mut self, n: u64) {
        self.received += n;
        let elapsed = self.window.0.elapsed().as_secs_f64();
        if elapsed >= 0.5 {
            let r = (self.received - self.window.1) as f64 / elapsed;
            self.rate = Some(self.rate.map_or(r, |old| 0.6 * r + 0.4 * old));
            self.window = (Instant::now(), self.received);
        }
    }
}

impl Engine {
    /// Download every missing file (worker thread).
    pub(super) fn download_files(&self, urls: &Urls) -> std::result::Result<(), Stop> {
        let p = &self.pack;
        let agent = agent();
        let progress = Mutex::new(Progress {
            received: p.received(),
            total: p.total(),
            rate: None,
            window: (Instant::now(), p.received()),
        });
        for f in &p.files {
            let dest = p.dir.join(&f.file);
            if stamp(&dest).is_some_and(|s| s.size == f.size) {
                continue; // complete (its checksum is verified when preparing)
            }
            let mut attempts = 0;
            loop {
                if p.cancel.load(Ordering::SeqCst) {
                    return Err(Stop::Cancelled);
                }
                let Some(url) = urls.get(&f.file) else {
                    if f.optional {
                        log::info!("Maximum pack: optional model {} has no URL; skipping", f.file);
                        break;
                    }
                    return Err(failed("unsupported", format!("{}: no download URL", f.file)).of(f));
                };
                match self.fetch(&agent, f, url, &progress) {
                    Ok(()) => break,
                    Err(Stop::Cancelled) => return Err(Stop::Cancelled),
                    Err(Stop::Failed { code: "notFound", message, .. }) if f.optional => {
                        log::info!(
                            "Maximum pack: optional model {} not hosted yet ({message}); continuing with core Maximum models",
                            f.file
                        );
                        let _ = std::fs::remove_file(part_path(&p.dir, f));
                        break;
                    }
                    Err(e @ Stop::Failed { code: "diskFull" | "notFound", .. }) => return Err(e.of(f)),
                    Err(e) => {
                        log::warn!("Maximum pack: {}: {}", f.file, redact(&format!("{e:?}")));
                        attempts += 1;
                        if attempts == ATTEMPTS_PER_FILE {
                            return Err(e.of(f));
                        }
                        std::thread::sleep(p.retry_delay * attempts as u32);
                    }
                }
            }
        }
        Ok(())
    }

    /// One attempt at one file from one URL: resume its part, verify,
    /// rename into place.
    fn fetch(
        &self,
        agent: &ureq::Agent,
        f: &PackFile,
        url: &str,
        progress: &Mutex<Progress>,
    ) -> std::result::Result<(), Stop> {
        let p = &self.pack;
        let part = part_path(&p.dir, f);
        let mut have = stamp(&part).map(|s| s.size).unwrap_or(0);
        if have > f.size {
            let _ = std::fs::remove_file(&part);
            progress.lock().received -= have.min(f.size);
            have = 0;
        }
        if have < f.size {
            let resp = agent
                .get(url)
                .header("Range", format!("bytes={have}-"))
                .header("Accept-Encoding", "identity")
                .call()
                .map_err(|e| failed("offline", e.to_string()))?;
            let status = resp.status().as_u16();
            let append = match status {
                206 => true,
                200 => false,
                416 => {
                    // The server has nothing past `have`: start over.
                    let _ = std::fs::remove_file(&part);
                    progress.lock().received -= have;
                    return Err(failed("internal", format!("HTTP 416 for {} at {have}", f.file)));
                }
                401 | 403 | 404 | 410 => return Err(failed("notFound", format!("HTTP {status} for {}", f.file))),
                s => return Err(failed("internal", format!("HTTP {s} for {}", f.file))),
            };
            if !append && have > 0 {
                progress.lock().received -= have;
                have = 0;
            }
            let mut out = std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .append(append)
                .truncate(!append)
                .open(&part)
                .map_err(|e| io_stop(&part, e))?;
            let mut body = resp.into_body().into_reader();
            let mut buf = vec![0u8; READ_CHUNK];
            loop {
                if p.cancel.load(Ordering::SeqCst) {
                    let _ = out.flush();
                    return Err(Stop::Cancelled);
                }
                let n = match body.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) => {
                        let _ = out.flush();
                        return Err(failed("offline", e.to_string()));
                    }
                };
                let n = n.min((f.size - have) as usize);
                out.write_all(&buf[..n]).map_err(|e| io_stop(&part, e))?;
                have += n as u64;
                let state = {
                    let mut pr = progress.lock();
                    pr.add(n as u64);
                    ModelPackState::Downloading {
                        received_bytes: pr.received.min(pr.total),
                        total_bytes: pr.total,
                        bytes_per_second: pr.rate.map(|r| r.round()),
                    }
                };
                self.set_pack_state(state, true);
                if have >= f.size {
                    break;
                }
            }
            out.flush().map_err(|e| io_stop(&part, e))?;
            drop(out);
            if have < f.size {
                return Err(failed("offline", format!("{}: connection closed at {have} of {} bytes", f.file, f.size)));
            }
        }
        let sha = cull_ml::sha256_file(&part).map_err(|e| io_stop(&part, e))?;
        if !sha.eq_ignore_ascii_case(&f.sha256) {
            let _ = std::fs::remove_file(&part);
            progress.lock().received -= f.size;
            return Err(failed("checksum", format!("{} does not match its checksum", f.file)));
        }
        let dest = p.dir.join(&f.file);
        std::fs::rename(&part, &dest).map_err(|e| io_stop(&dest, e))?;
        Ok(())
    }
}
