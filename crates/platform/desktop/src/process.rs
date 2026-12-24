/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 18:56:36.709735
+ Revised: 	2026/12/24 23:47:31.609222
*/

//! Whether a process is still running, for the installer's pending note: a note whose setup is still
//! running must not be read as a setup that stopped.

use std::time::SystemTime;

/// What Windows says of a process id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    /// It runs, and started early enough to be the one asked about.
    Running,
    /// No such process, or one that has only taken over the id.
    Ended,
    /// A process has the id, but this one may not look at it: it is another account's, or an administrator's.
    Hidden,
}

/// Whether process `pid` is running and was started no later than `not_after` (plus a little slack,
/// for the clock). A process started after the note was written can only have reused the id, so it
/// doesn't count.
pub fn process_since(pid: u32, not_after: SystemTime) -> ProcessState {
    imp::state(pid, not_after)
}

#[cfg(windows)]
mod imp {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, FILETIME, GetLastError, HANDLE, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, WaitForSingleObject,
    };

    use super::ProcessState;

    /// Windows' file times count 100 ns from 1601; the Unix epoch is this many of them later.
    const EPOCH_DIFFERENCE_100NS: u64 = 116_444_736_000_000_000;
    /// The clock of the note's write and the process's start are read separately.
    const SLACK: Duration = Duration::from_secs(5);
    /// The access right to wait on a process handle (`SYNCHRONIZE`), named here to keep the features.
    const SYNCHRONIZE: u32 = 0x0010_0000;

    #[expect(unsafe_code, reason = "a few reviewed Win32 calls; see the SAFETY comments")]
    pub fn state(pid: u32, not_after: SystemTime) -> ProcessState {
        // SAFETY: the handle is only passed to the calls below and closed before returning.
        let handle: HANDLE = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, pid) };
        if handle.is_null() {
            // SAFETY: reads this thread's last error, which the call above set.
            let denied = unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
            return if denied { ProcessState::Hidden } else { ProcessState::Ended };
        }
        // SAFETY: `handle` is open; the FILETIME outputs are plain structs we own.
        let alive = unsafe { WaitForSingleObject(handle, 0) } == WAIT_TIMEOUT;
        let started = if alive { creation_time(handle) } else { None };
        // SAFETY: `handle` came from OpenProcess and isn't used after this.
        unsafe { CloseHandle(handle) };
        let same = started.is_some_and(|started| started <= not_after + SLACK);
        if same { ProcessState::Running } else { ProcessState::Ended }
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

    use super::ProcessState;

    pub fn state(_pid: u32, _not_after: SystemTime) -> ProcessState {
        ProcessState::Ended
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;

    #[cfg(windows)]
    #[test]
    fn this_process_is_running_and_started_before_now() {
        assert_eq!(process_since(std::process::id(), SystemTime::now()), ProcessState::Running);
    }

    #[cfg(windows)]
    #[test]
    fn a_process_started_after_the_note_is_not_the_setup() {
        let long_ago = SystemTime::now() - Duration::from_secs(3600);
        assert_eq!(process_since(std::process::id(), long_ago), ProcessState::Ended, "started after the note");
    }

    #[test]
    fn an_id_nobody_holds_is_not_running() {
        assert_eq!(process_since(u32::MAX, SystemTime::now()), ProcessState::Ended);
    }

    #[cfg(windows)]
    #[test]
    fn a_child_that_has_ended_is_not_running() {
        let mut child = std::process::Command::new("cmd").args(["/C", "exit 0"]).spawn().expect("a child");
        let pid = child.id();
        child.wait().expect("the child ends");
        assert_eq!(process_since(pid, SystemTime::now()), ProcessState::Ended);
    }
}
