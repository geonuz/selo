use crate::{MlError, Result};
use ort::environment::Environment;
use ort::session::builder::{GraphOptimizationLevel, PrepackedWeights, SessionBuilder};
use ort::session::Session;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Provider {
    Cpu,
    DirectMl,
}

impl Provider {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Provider::Cpu => "CPU",
            Provider::DirectMl => "DirectML",
        }
    }
}

static ENVIRONMENT: OnceLock<std::result::Result<Environment, String>> = OnceLock::new();

fn environment() -> Result<&'static Environment> {
    ENVIRONMENT
        .get_or_init(|| ort::init().with_name("pelli-cull").with_telemetry(false).build().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| MlError::Runtime(format!("cannot initialise ONNX Runtime: {e}")))
}

fn rt<T, R>(r: std::result::Result<T, ort::Error<R>>) -> std::result::Result<T, String> {
    r.map_err(|e| e.to_string())
}

#[derive(Clone)]
pub(crate) enum ModelSource {
    File(PathBuf),
    Memory(Arc<[u8]>),
}

#[derive(Clone)]
pub(crate) struct SessionSpec {
    pub label: &'static str,
    pub source: ModelSource,
    pub intra_threads: usize,
    pub provider: Provider,
    pub dims: &'static [(&'static str, i64)],
}

#[derive(Clone, Copy)]
pub(crate) struct ModelOpts<'a> {
    pub intra_threads: usize,
    pub provider: Provider,
    pub prepacked: Option<&'a PrepackedWeights>,
    pub dims: &'static [(&'static str, i64)],
}

impl<'a> ModelOpts<'a> {
    pub(crate) fn cpu(intra_threads: usize) -> ModelOpts<'a> {
        ModelOpts { intra_threads, provider: Provider::Cpu, prepacked: None, dims: &[] }
    }
}

fn builder(spec: &SessionSpec, prepacked: Option<&PrepackedWeights>) -> std::result::Result<SessionBuilder, String> {
    let env = environment().map_err(|e| e.to_string())?;
    let mut b = rt(Session::builder(env))?;
    b = rt(b.with_optimization_level(GraphOptimizationLevel::Level3))?;
    let intra = spec.intra_threads.max(1);
    b = rt(b.with_intra_threads(intra))?;
    b = rt(b.with_inter_threads(1))?;
    if intra > 1 {
        b = rt(b.with_intra_op_spinning(false))?;
    }
    if spec.provider == Provider::DirectMl {
        // Required by the DirectML execution provider.
        b = rt(b.with_memory_pattern(false))?;
        b = rt(b.with_parallel_execution(false))?;
    }
    if let Some(p) = prepacked {
        b = rt(b.with_prepacked_weights(p))?;
    }
    for (name, size) in spec.dims {
        b = rt(b.with_dimension_override(name, *size))?;
    }
    #[cfg(feature = "directml")]
    if spec.provider == Provider::DirectMl {
        b = rt(b.with_execution_providers([ort::ep::DirectML::default().build().error_on_failure()]))?;
    }
    Ok(b)
}

fn build(
    spec: &SessionSpec,
    bytes: Option<&[u8]>,
    prepacked: Option<&PrepackedWeights>,
) -> std::result::Result<Session, String> {
    let mut b = builder(spec, prepacked)?;
    match (bytes, &spec.source) {
        (Some(bytes), _) => rt(b.commit_from_memory(bytes)),
        (None, ModelSource::Memory(bytes)) => rt(b.commit_from_memory(bytes)),
        (None, ModelSource::File(path)) => rt(b.commit_from_file(path)),
    }
}

pub(crate) fn build_first(
    label: &'static str,
    source: ModelSource,
    bytes: Option<&[u8]>,
    o: &ModelOpts<'_>,
) -> Result<(Session, SessionSpec)> {
    let spec = SessionSpec { label, source, intra_threads: o.intra_threads, provider: o.provider, dims: o.dims };
    let session = build(&spec, bytes, o.prepacked).map_err(|e| MlError::Runtime(format!("{label}: {e}")))?;
    log::info!("cull-ml: {label} on {}", o.provider.name());
    Ok((session, spec))
}

struct PoolState {
    idle: Vec<Session>,
    total: usize,
}

pub(crate) struct SessionPool {
    spec: SessionSpec,
    prepacked: Option<PrepackedWeights>,
    max: usize,
    state: Mutex<PoolState>,
    available: Condvar,
    warming: Mutex<()>,
}

impl SessionPool {
    pub(crate) fn new(
        first: Session,
        spec: SessionSpec,
        prepacked: Option<PrepackedWeights>,
        max: usize,
    ) -> SessionPool {
        SessionPool {
            spec,
            prepacked,
            max: max.max(1),
            state: Mutex::new(PoolState { idle: vec![first], total: 1 }),
            available: Condvar::new(),
            warming: Mutex::new(()),
        }
    }

    pub(crate) fn provider(&self) -> Provider {
        self.spec.provider
    }

    fn lock(&self) -> MutexGuard<'_, PoolState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn checkout(&self) -> Result<Session> {
        let mut st = self.lock();
        loop {
            if let Some(s) = st.idle.pop() {
                return Ok(s);
            }
            if st.total < self.max {
                st.total += 1;
                drop(st);
                let pp = if self.spec.provider == Provider::Cpu { self.prepacked.as_ref() } else { None };
                return match build(&self.spec, None, pp) {
                    Ok(s) => Ok(s),
                    Err(e) => {
                        let mut st = self.lock();
                        st.total -= 1;
                        self.available.notify_one();
                        Err(MlError::Runtime(format!("{}: {e}", self.spec.label)))
                    }
                };
            }
            st = self.available.wait(st).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub(crate) fn warm(&self, n: usize) {
        let _one_at_a_time = self.warming.lock().unwrap_or_else(|e| e.into_inner());
        let missing = {
            let mut st = self.lock();
            let m = n.min(self.max).saturating_sub(st.total);
            st.total += m;
            m
        };
        if missing == 0 {
            return;
        }
        let pp = if self.spec.provider == Provider::Cpu { self.prepacked.as_ref() } else { None };
        let built: Vec<std::result::Result<Session, String>> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..missing).map(|_| s.spawn(|| build(&self.spec, None, pp))).collect();
            handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("panic".into()))).collect()
        });
        let mut st = self.lock();
        for r in built {
            match r {
                Ok(session) => st.idle.push(session),
                Err(e) => {
                    st.total -= 1;
                    log::warn!("cull-ml: {}: {e}", self.spec.label);
                }
            }
        }
        drop(st);
        self.available.notify_all();
    }

    fn checkin(&self, s: Session) {
        let mut st = self.lock();
        st.idle.push(s);
        drop(st);
        self.available.notify_one();
    }

    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut Session) -> Result<R>) -> Result<R> {
        struct Guard<'a> {
            pool: &'a SessionPool,
            session: Option<Session>,
        }
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                if let Some(s) = self.session.take() {
                    self.pool.checkin(s);
                }
            }
        }
        let mut guard = Guard { pool: self, session: Some(self.checkout()?) };
        match guard.session.as_mut() {
            Some(s) => f(s),
            None => Err(MlError::Runtime("session pool: no session".into())),
        }
    }
}

pub(crate) fn output_f32<'a>(
    outputs: &'a ort::session::SessionOutputs<'_>,
    name: &str,
    min_len: usize,
) -> Result<&'a [f32]> {
    let v = outputs.get(name).ok_or_else(|| MlError::Runtime(format!("missing model output {name}")))?;
    let (_, data) = v.try_extract_tensor::<f32>().map_err(|e| MlError::Runtime(format!("model output {name}: {e}")))?;
    if data.len() < min_len {
        return Err(MlError::Runtime(format!("model output {name}: {} values, expected {min_len}", data.len())));
    }
    Ok(data)
}

pub(crate) fn default_pool_size() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 32)
}
