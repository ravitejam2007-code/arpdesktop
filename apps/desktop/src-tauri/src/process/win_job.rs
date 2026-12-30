//! Windows Job Object process-tree management for controlled command execution.
//! Ensures child processes and all their descendants are terminated together on
//! cancellation, timeout, or application shutdown.

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::os::windows::io::AsRawHandle;

    use crate::errors::{AppError, ErrorCode};

    type Handle = *mut c_void;
    type Bool = i32;

    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: u32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;

    #[repr(C)]
    struct JobObjectBasicLimitInformation {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    struct IoCounters {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[repr(C)]
    struct JobObjectExtendedLimitInformation {
        basic_limit_information: JobObjectBasicLimitInformation,
        io_info: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    extern "system" {
        fn CreateJobObjectW(lp_job_attributes: *const c_void, lp_name: *const u16) -> Handle;
        fn SetInformationJobObject(
            h_job: Handle,
            job_object_information_class: u32,
            lp_job_object_information: *const c_void,
            cb_job_object_information_length: u32,
        ) -> Bool;
        fn AssignProcessToJobObject(h_job: Handle, h_process: Handle) -> Bool;
        fn TerminateJobObject(h_job: Handle, u_exit_code: u32) -> Bool;
        fn CloseHandle(h_object: Handle) -> Bool;
    }

    pub struct JobObjectGuard {
        handle: Handle,
    }

    // SAFETY: Windows Job Object handles are kernel-thread-safe for TerminateJobObject / CloseHandle.
    unsafe impl Send for JobObjectGuard {}
    unsafe impl Sync for JobObjectGuard {}

    impl JobObjectGuard {
        pub fn create_and_assign(child: &std::process::Child) -> Result<Self, AppError> {
            let proc_raw = child.as_raw_handle();

            // SAFETY: CreateJobObjectW with null security attributes & null name creates an anonymous job.
            let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if job.is_null() {
                return Err(AppError::new(
                    ErrorCode::ToolFailure,
                    "Failed to create Windows Job Object for process-tree containment.",
                    false,
                ));
            }

            let mut info: JobObjectExtendedLimitInformation = unsafe { std::mem::zeroed() };
            info.basic_limit_information.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            let set_ok = unsafe {
                SetInformationJobObject(
                    job,
                    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
                    (&raw const info).cast(),
                    size_of::<JobObjectExtendedLimitInformation>() as u32,
                )
            };
            if set_ok == 0 {
                unsafe {
                    CloseHandle(job);
                }
                return Err(AppError::new(
                    ErrorCode::ToolFailure,
                    "Failed to configure KILL_ON_JOB_CLOSE on Windows Job Object.",
                    false,
                ));
            }

            let assigned = unsafe { AssignProcessToJobObject(job, proc_raw as Handle) };
            if assigned == 0 {
                unsafe {
                    CloseHandle(job);
                }
                return Err(AppError::new(
                    ErrorCode::ToolFailure,
                    "Failed to assign child process to Windows Job Object.",
                    false,
                ));
            }

            Ok(Self { handle: job })
        }

        pub fn terminate_tree(&self) -> Result<(), AppError> {
            let ok = unsafe { TerminateJobObject(self.handle, 1) };
            if ok == 0 {
                return Err(AppError::new(
                    ErrorCode::ToolFailure,
                    "TerminateJobObject failed while stopping process tree.",
                    false,
                ));
            }
            Ok(())
        }
    }

    impl Drop for JobObjectGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = std::ptr::null_mut();
            }
        }
    }
}

#[cfg(not(windows))]
mod win {
    use crate::errors::AppError;
    pub struct JobObjectGuard;
    impl JobObjectGuard {
        pub fn create_and_assign(_child: &tokio::process::Child) -> Result<Self, AppError> {
            Ok(Self)
        }
        pub fn terminate_tree(&self) -> Result<(), AppError> {
            Ok(())
        }
    }
}

pub use win::JobObjectGuard;
