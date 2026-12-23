use crate::{Acceleration, MlError, Result};
use ort::environment::Environment;
use ort::session::builder::{GraphOptimizationLevel, PrepackedWeights, SessionBuilder};
use ort::session::Session;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};

/// One runs while the next is being filled.
const GPU_SESSIONS: usize = 2;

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
    #[cfg(all(windows, feature = "directml"))]
    if spec.provider == Provider::DirectMl {
        use_directml(&mut b)?;
    }
    Ok(b)
}

/// ONNX Runtime alone would work on the GPU's graphics queue, where one batch of photos holds up the screen for up to
/// 75 ms. A compute queue runs beside it.
#[cfg(all(windows, feature = "directml"))]
fn use_directml(b: &mut SessionBuilder) -> std::result::Result<(), String> {
    use ort::ep::directml::{self, DMLSessionBuilderExt};
    use ort::AsPointer;
    use windows::core::Interface;
    use windows::Win32::Graphics::Direct3D12::{
        ID3D12CommandQueue, ID3D12Device, D3D12_COMMAND_LIST_TYPE_COMPUTE, D3D12_COMMAND_QUEUE_DESC,
        D3D12_COMMAND_QUEUE_FLAG_DISABLE_GPU_TIMEOUT,
    };
    use windows::Win32::AI::MachineLearning::DirectML::IDMLDevice;

    const NO_API: &str = "DirectML is not part of this build";
    // Laptops with two GPUs give the slow one by default.
    let gpu =
        ort::ep::DirectML::default().with_performance_preference(directml::PerformancePreference::HighPerformance);
    let chosen = rt(Session::builder(environment().map_err(|e| e.to_string())?))?;
    let chosen = rt(chosen.with_execution_providers([gpu.build().error_on_failure()]))?;
    let device = rt(chosen.dml_device().ok_or(NO_API)?)?.cast();
    let api = directml::api().ok_or(NO_API)?;
    let desc = D3D12_COMMAND_QUEUE_DESC {
        Type: D3D12_COMMAND_LIST_TYPE_COMPUTE,
        Flags: D3D12_COMMAND_QUEUE_FLAG_DISABLE_GPU_TIMEOUT,
        ..Default::default()
    };
    // SAFETY: `device` is the IDMLDevice of `chosen`, which outlives it here; the session options take their own
    // references to the device and the queue.
    unsafe {
        let device = IDMLDevice::from_raw_borrowed(&device).ok_or("DirectML gave no device")?;
        let parent: ID3D12Device = device.GetParentDevice().map_err(|e| e.to_string())?;
        let queue: ID3D12CommandQueue = parent.CreateCommandQueue(&desc).map_err(|e| e.to_string())?;
        let added = (api.SessionOptionsAppendExecutionProvider_DML1)(b.ptr_mut(), device.as_raw(), queue.as_raw());
        rt(ort::Error::result_from_status(added))
    }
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

/// Sessions of one model on the GPU, or on the CPU without one (or with one that refuses the model).
pub(crate) fn gpu_or_cpu(
    label: &'static str,
    src: ModelSource,
    acceleration: Acceleration,
    cpu: &ModelOpts<'_>,
    cpu_sessions: usize,
) -> Result<SessionPool> {
    if cfg!(feature = "directml") && acceleration == Acceleration::Auto {
        let o = ModelOpts { provider: Provider::DirectMl, intra_threads: 1, prepacked: None, dims: cpu.dims };
        match build_first(label, src.clone(), None, &o) {
            Ok((first, spec)) => {
                let fallback = Fallback { threads: cpu.intra_threads, sessions: cpu_sessions, pool: OnceLock::new() };
                let pool = SessionPool::new(Some(first), spec, None, GPU_SESSIONS);
                return Ok(SessionPool { fallback: Some(Box::new(fallback)), ..pool });
            }
            Err(e) => log::warn!("cull-ml: no accelerator ({e}), using the CPU"),
        }
    }
    let prepacked = PrepackedWeights::new();
    let (first, spec) = build_first(label, src, None, &ModelOpts { prepacked: Some(&prepacked), ..*cpu })?;
    Ok(SessionPool::new(Some(first), spec, Some(prepacked), cpu_sessions))
}

/// ONNX file of one ReLU.
const PROBE: &[u8] = b"\x08\x08\x12\x00:3\n\x0c\n\x01x\x12\x01y\"\x04Relu\x12\x01gZ\x0f\n\x01x\x12\n\n\x08\x08\x01\x12\x04\n\x02\x08\x01b\x0f\n\x01y\x12\n\n\x08\x08\x01\x12\x04\n\x02\x08\x01B\x04\n\x00\x10\x0e";

/// What the models will run on, without loading one of them.
pub fn accelerator(acceleration: Acceleration) -> &'static str {
    static GPU: OnceLock<bool> = OnceLock::new();
    let gpu = cfg!(feature = "directml")
        && acceleration == Acceleration::Auto
        && *GPU.get_or_init(|| {
            let o = ModelOpts { provider: Provider::DirectMl, ..ModelOpts::cpu(1) };
            build_first("probe", ModelSource::Memory(PROBE.into()), None, &o).is_ok()
        });
    if gpu { Provider::DirectMl } else { Provider::Cpu }.name()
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
    fallback: Option<Box<Fallback>>,
}

/// What replaces a pool on the GPU, once it has failed.
struct Fallback {
    threads: usize,
    sessions: usize,
    pool: OnceLock<SessionPool>,
}

impl SessionPool {
    pub(crate) fn new(
        first: Option<Session>,
        spec: SessionSpec,
        prepacked: Option<PrepackedWeights>,
        max: usize,
    ) -> SessionPool {
        SessionPool {
            spec,
            prepacked,
            max: max.max(1),
            state: Mutex::new(PoolState { total: first.iter().len(), idle: first.into_iter().collect() }),
            available: Condvar::new(),
            warming: Mutex::new(()),
            fallback: None,
        }
    }

    pub(crate) fn provider(&self) -> Provider {
        match &self.fallback {
            Some(f) if f.pool.get().is_some() => Provider::Cpu,
            _ => self.spec.provider,
        }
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

    /// A GPU that fails (driver reset, memory full) hands the model over to the CPU for good.
    pub(crate) fn with<R>(&self, f: impl Fn(&mut Session) -> Result<R>) -> Result<R> {
        let Some(fallback) = &self.fallback else { return self.run(&f) };
        if fallback.pool.get().is_none() {
            match self.run(&f) {
                Ok(r) => return Ok(r),
                Err(e) => log::warn!("cull-ml: {}: the GPU failed ({e}), using the CPU", self.spec.label),
            }
        }
        let cpu = fallback.pool.get_or_init(|| {
            let spec = SessionSpec { provider: Provider::Cpu, intra_threads: fallback.threads, ..self.spec.clone() };
            SessionPool::new(None, spec, Some(PrepackedWeights::new()), fallback.sessions)
        });
        cpu.run(&f)
    }

    fn run<R>(&self, f: &impl Fn(&mut Session) -> Result<R>) -> Result<R> {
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
    // Some GPUs overflow in fp16: as an error, it moves the model to the CPU.
    if !data.iter().all(|v| v.is_finite()) {
        return Err(MlError::Runtime(format!("model output {name}: not a number")));
    }
    Ok(data)
}

pub(crate) fn default_pool_size() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_probe_is_a_valid_model() {
        build_first("probe", ModelSource::Memory(PROBE.into()), None, &ModelOpts::cpu(1)).expect("loads");
        assert_eq!(accelerator(Acceleration::CpuOnly), "CPU");
    }
    use std::cell::Cell;

    #[test]
    fn a_gpu_that_fails_hands_over_to_the_cpu() {
        let dir = std::env::var_os("PELLI_CULL_MODELS")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models"));
        let Ok(Some(m)) = crate::manifest::load_verified(&dir, "face-blendshapes") else {
            eprintln!("SKIP: face_blendshapes_v2.onnx absent");
            return;
        };
        let src = ModelSource::Memory(m.bytes.into());
        let (first, spec) = build_first("test", src, None, &ModelOpts::cpu(1)).unwrap();
        let spec = SessionSpec { provider: Provider::DirectMl, ..spec };
        let fallback = Fallback { threads: 1, sessions: 1, pool: OnceLock::new() };
        let pool = SessionPool { fallback: Some(Box::new(fallback)), ..SessionPool::new(Some(first), spec, None, 1) };

        assert_eq!(pool.with(|_| Ok(1)).unwrap(), 1);
        assert_eq!(pool.provider(), Provider::DirectMl);
        let calls = Cell::new(0);
        let fails_once = |_: &mut Session| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                Err(MlError::Runtime("device removed".into()))
            } else {
                Ok(2)
            }
        };
        assert_eq!(pool.with(fails_once).unwrap(), 2, "the same photo, on the CPU");
        assert_eq!((calls.get(), pool.provider()), (2, Provider::Cpu));
        assert!(pool.with(|_| Err::<(), _>(MlError::Runtime("x".into()))).is_err(), "an error of the CPU is one");
    }
}
