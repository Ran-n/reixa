/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/10 08:03:45.463315
+ Revised: 	2026/12/23 21:48:06.642347
*/

//! A plain error dialog, for the few failures that happen before the app has a window: a release
//! build has no console, so a message only printed would never be seen.

/// Shows `message` under `title` with an error icon and an OK button, and waits for the user.
/// Elsewhere than Windows it does nothing; the caller also logs and prints the message.
pub fn show_error_box(title: &str, message: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let wide = |text: &str| text.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (title, message) = (wide(title), wide(message));
        #[expect(unsafe_code, reason = "one reviewed Win32 call; see SAFETY")]
        // SAFETY: two null-terminated strings that outlive the call, and no owner window.
        unsafe {
            MessageBoxW(std::ptr::null_mut(), message.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
        }
    }
    #[cfg(not(windows))]
    let _ = (title, message);
}
