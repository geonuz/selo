use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
use windows_sys::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GlobalMemoryStatusEx, RelationProcessorCore, MEMORYSTATUSEX,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_NORMAL,
};

pub const PLATFORM: &str = "windows";

fn half_cores(cores: usize) -> usize {
    (cores / 2).max(2)
}

pub fn background_threads() -> usize {
    half_cores(cpu_cores()).clamp(1, 32)
}

/// Background work gets below-normal priority.
pub fn set_worker_priority(background: bool) {
    let priority = if background { THREAD_PRIORITY_BELOW_NORMAL } else { THREAD_PRIORITY_NORMAL };
    // SAFETY: the pseudo-handle of the current thread is always valid.
    unsafe {
        SetThreadPriority(GetCurrentThread(), priority);
    }
}

pub fn total_memory_bytes() -> Option<u64> {
    // SAFETY: plain C struct, `dwLength` set as the API requires.
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut status) != 0).then_some(status.ullTotalPhys)
    }
}

pub fn cpu_cores() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
}

/// Two photos at once on the two threads of a core take longer than one after the other.
pub fn physical_cores() -> usize {
    let mut len = 0u32;
    // SAFETY: without a buffer the call only writes the size it needs.
    unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut len) };
    // u64 for the alignment of the records.
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    let base = buf.as_mut_ptr();
    // SAFETY: `buf` holds `len` bytes.
    if unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, base.cast(), &mut len) } == 0 {
        return cpu_cores();
    }
    let (mut at, mut cores) = (0, 0);
    while at < len as usize {
        // SAFETY: Windows wrote whole records, one per core; `Size` leads to the next one.
        at += unsafe { (*base.cast::<u8>().add(at).cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>()).Size } as usize;
        cores += 1;
    }
    cores.clamp(1, cpu_cores())
}

pub fn arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else if cfg!(target_arch = "x86_64") {
        "x64"
    } else {
        std::env::consts::ARCH
    }
}

pub struct KeepAwake {
    /// Not `Send`: Windows ties the request to the calling thread.
    _thread: std::marker::PhantomData<*const ()>,
}

impl KeepAwake {
    pub fn new(_reason: &str) -> KeepAwake {
        // SAFETY: plain call that only sets flags of the current thread.
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
        }
        KeepAwake { _thread: std::marker::PhantomData }
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        // SAFETY: as in `new`, on the same thread (the guard is not `Send`).
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computer() {
        const GIB: u64 = 1024 * 1024 * 1024;
        assert_eq!((half_cores(10), half_cores(2)), (5, 2));
        assert!(total_memory_bytes().is_some_and(|m| m > GIB));
        assert!((1..=32).contains(&background_threads()));
        std::thread::spawn(|| set_worker_priority(true)).join().unwrap();
    }

    #[test]
    fn keep_awake_begins_and_ends() {
        std::thread::spawn(|| drop(KeepAwake::new("test"))).join().unwrap();
    }
}
