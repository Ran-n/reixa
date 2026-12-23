/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:56:36.709735
+ Revised: 	2026/12/23 21:48:07.863749
*/

//! Whether a process is still running, for the installer's pending note: a note whose setup is still
//! running must not be read as a setup that stopped.

use std::time::SystemTime;

/// Whether process `pid` is running and was started no later than `not_after` (plus a little slack,
/// for the clock). A process started after the note was written can only have reused the id, so it
/// doesn't count. Any failure to ask is "not running", which the caller logs.
pub fn process_running_since(pid: u32, not_after: SystemTime) -> bool {
    imp::running(pid, not_after)
}

#[cfg(windows)]
mod imp {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, WaitForSingleObject,
    };

    /// Windows' file times count 100 ns from 1601; the Unix epoch is this many of them later.
    const EPOCH_DIFFERENCE_100NS: u64 = 116_444_736_000_000_000;
    /// The clock of the note's write and the process's start are read separately.
    const SLACK: Duration = Duration::from_secs(5);
    /// The access right to wait on a process handle (`SYNCHRONIZE`), named here to keep the features.
    const SYNCHRONIZE: u32 = 0x0010_0000;

    #[expect(unsafe_code, reason = "a few reviewed Win32 calls; see the SAFETY comments")]
    pub fn running(pid: u32, not_after: SystemTime) -> bool {
        // SAFETY: the handle is only passed to the calls below and closed before returning.
        let handle: HANDLE = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, pid) };
        if handle.is_null() {
            return false;
        }
        // SAFETY: `handle` is open; the FILETIME outputs are plain structs we own.
        let alive = unsafe { WaitForSingleObject(handle, 0) } == WAIT_TIMEOUT;
        let started = if alive { creation_time(handle) } else { None };
        // SAFETY: `handle` came from OpenProcess and isn't used after this.
        unsafe { CloseHandle(handle) };
        started.is_some_and(|started| started <= not_after + SLACK)
    }

    #[expect(unsafe_code, reason = "GetProcessTimes; see the SAFETY comment")]
    fn creation_time(handle: HANDLE) -> Option<SystemTime> {
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
        // SAFETY: `handle` is a live process handle; each output points at a FILETIME we own.
        let ok = unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) };
        if ok == 0 {
            return None;
        }
        let hundreds = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
        let since_epoch = hundreds.checked_sub(EPOCH_DIFFERENCE_100NS)?;
        Some(UNIX_EPOCH + Duration::from_nanos(since_epoch.saturating_mul(100)))
    }
}

#[cfg(not(windows))]
mod imp {
    use std::time::SystemTime;

    pub fn running(_pid: u32, _not_after: SystemTime) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;

    #[cfg(windows)]
    #[test]
    fn this_process_is_running_and_started_before_now() {
        assert!(process_running_since(std::process::id(), SystemTime::now()));
    }

    #[cfg(windows)]
    #[test]
    fn a_process_started_after_the_note_is_not_the_setup() {
        let long_ago = SystemTime::now() - Duration::from_secs(3600);
        assert!(!process_running_since(std::process::id(), long_ago), "started after the note");
    }

    #[test]
    fn an_id_nobody_holds_is_not_running() {
        assert!(!process_running_since(u32::MAX, SystemTime::now()));
    }

    #[cfg(windows)]
    #[test]
    fn a_child_that_has_ended_is_not_running() {
        let mut child = std::process::Command::new("cmd").args(["/C", "exit 0"]).spawn().expect("a child");
        let pid = child.id();
        child.wait().expect("the child ends");
        assert!(!process_running_since(pid, SystemTime::now()));
    }
}
