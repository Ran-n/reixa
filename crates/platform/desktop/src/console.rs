/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:26.890361
+ Revised: 	2026/12/23 21:48:05.928389
*/

/// Lets a release build on Windows, which has no console of its own (so none opens beside the
/// window), print to the terminal it was started from, as `--version` and `--help` must.
/// Does nothing elsewhere, or when there is no such terminal.
pub fn attach_parent_console() {
    #[cfg(windows)]
    #[expect(unsafe_code, reason = "one reviewed Win32 call; see SAFETY")]
    // SAFETY: AttachConsole takes a plain process id and touches no memory of ours; it fails
    // harmlessly when the parent has no console or this process already has one.
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
    }
}
