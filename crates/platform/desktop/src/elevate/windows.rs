/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:19:51.665022
+ Revised: 	2026/12/24 23:34:00.429004
*/

//! The Win32 side of an elevated run: `ShellExecuteExW` with the `runas` verb, a wait, and the exit code.

use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Starts the program elevated, waits until it ends, closes its handle, and returns its exit code.
/// The wait has no time limit on purpose: the helper may be at the UAC prompt or half-way through
/// the copy, and there is no point at which it is safe to stop waiting for it while it may still
/// replace the program. Only the app's exit abandons the wait; the helper then finishes by itself.
pub fn run(program: &Path, parameters: &str) -> io::Result<u32> {
    let verb = wide(OsStr::new("runas"));
    let file = wide(program.as_os_str());
    let parameters = wide(OsStr::new(parameters));
    let process = start(&verb, &file, &parameters)?;
    let result = wait_for_exit(process);
    close(process);
    result
}

/// NUL-terminated UTF-16, as the Win32 string parameters need.
fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(Some(0)).collect()
}

fn start(verb: &[u16], file: &[u16], parameters: &[u16]) -> io::Result<HANDLE> {
    // SAFETY: an all-zero SHELLEXECUTEINFOW is valid (integers and null pointers); every field the call
    // reads is set below before it is made.
    #[expect(unsafe_code, reason = "a zeroed plain-data struct, filled in before ShellExecuteExW")]
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = u32::try_from(std::mem::size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0);
    // No error box of Windows' own (the prompt itself still shows): it would hold this call until somebody closes it,
    // and the app says what happened.
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.nShow = SW_SHOWNORMAL;
    // SAFETY: `info` is fully initialised, and every string pointer is a NUL-terminated UTF-16 buffer
    // that lives until this call returns. With SEE_MASK_NOCLOSEPROCESS the process handle returned is
    // ours to close. A declined prompt fails with ERROR_CANCELLED, which the caller maps.
    #[expect(unsafe_code, reason = "ShellExecuteExW is the one call that runs a program elevated")]
    let started = unsafe { ShellExecuteExW(&mut info) };
    if started == 0 {
        return Err(io::Error::last_os_error());
    }
    // A successful call can still hand back no process (the verb ran through another service).
    if info.hProcess.is_null() {
        return Err(io::Error::other("the administrator step started without a process to wait for"));
    }
    Ok(info.hProcess)
}

fn wait_for_exit(process: HANDLE) -> io::Result<u32> {
    // SAFETY: `process` is the handle ShellExecuteExW returned, and nothing has closed it yet.
    #[expect(unsafe_code, reason = "waits for the handle of the process started above")]
    let waited = unsafe { WaitForSingleObject(process, INFINITE) };
    if waited != WAIT_OBJECT_0 {
        return Err(io::Error::last_os_error());
    }
    let mut code = 0_u32;
    // SAFETY: `code` is a valid u32 that the call writes to, and the handle is still open.
    #[expect(unsafe_code, reason = "reads the exit code of the process waited for above")]
    let read = unsafe { GetExitCodeProcess(process, &mut code) };
    if read == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(code)
}

fn close(process: HANDLE) {
    // SAFETY: `process` is closed exactly once, here, after its last use.
    #[expect(unsafe_code, reason = "releases the process handle ShellExecuteExW returned")]
    let closed = unsafe { CloseHandle(process) };
    if closed == 0 {
        tracing::warn!(target: "reixa::update", error = %io::Error::last_os_error(), "a process handle wouldn't close");
    }
}
