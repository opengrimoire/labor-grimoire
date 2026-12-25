//! What the system lets the reader of files use. A small file can say that it is very large when it is unpacked.

pub(super) use system::apply;

#[cfg(windows)]
pub(super) use system::NO_WINDOW;

/// The most memory of the reader. A CV of 40 pages needs less than a fifth of it.
const MEMORY_BYTES: usize = 512 * 1024 * 1024;

#[cfg(unix)]
mod system {
    use std::io;

    use rustix::process::{Resource, Rlimit, setrlimit};

    use super::MEMORY_BYTES;

    /// The most seconds of work, for a reader whose app is gone.
    const CPU_SECONDS: u64 = 20;

    /// Limits this process until its end.
    pub fn apply() -> io::Result<()> {
        let limits = [
            (Resource::Data, MEMORY_BYTES as u64),
            (Resource::Cpu, CPU_SECONDS),
            // A copy of the memory on the disk would have the CV.
            (Resource::Core, 0),
        ];
        for (resource, most) in limits {
            let limit = Rlimit {
                current: Some(most),
                maximum: Some(most),
            };
            setrlimit(resource, limit)?;
        }
        #[cfg(target_os = "linux")]
        rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)?;
        Ok(())
    }
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Windows has no safe function to limit the memory of a process"
)]
mod system {
    use std::ffi::c_void;
    use std::io;

    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
        JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOB_OBJECT_LIMIT_PROCESS_TIME,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    use windows::Win32::System::Threading::{CREATE_NO_WINDOW, GetCurrentProcess};
    use windows::core::PCWSTR;

    use super::MEMORY_BYTES;

    /// The reader has no console window.
    pub const NO_WINDOW: u32 = CREATE_NO_WINDOW.0;

    /// The most work, in parts of 100 nanoseconds: 20 seconds.
    const CPU_TIME: i64 = 20 * 10_000_000;

    /// Limits this process until its end.
    pub fn apply() -> io::Result<()> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_PROCESS_TIME
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        limits.BasicLimitInformation.PerProcessUserTimeLimit = CPU_TIME;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        limits.ProcessMemoryLimit = MEMORY_BYTES;
        let size = u32::try_from(size_of_val(&limits)).map_err(io::Error::other)?;
        // SAFETY: the job is new, the pointer and the size are those of one local value that lives until the end of
        // the call, and the process is this one. The handle of the job stays open until the process ends.
        unsafe {
            let job = CreateJobObjectW(None, PCWSTR::null())?;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast::<c_void>(),
                size,
            )?;
            AssignProcessToJobObject(job, GetCurrentProcess())?;
        }
        Ok(())
    }
}
