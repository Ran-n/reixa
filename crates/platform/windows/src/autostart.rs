/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:13.869303
+ Revised: 	2026/12/23 12:45:13.869303
*/

//! Starting with Windows, for this user only.

use std::io;

use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

use crate::{text, wide};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NOT_FOUND: u32 = 2;

/// The command Windows runs for `name` at logon.
#[must_use]
pub fn command(name: &str) -> Option<String> {
    let (key, name) = (wide(KEY), wide(name));
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: the names end in a zero, and `size` is the buffer's size in bytes.
    let status = unsafe {
        let out = buffer.as_mut_ptr().cast();
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            out,
            &raw mut size,
        )
    };
    (status == 0).then(|| text(&buffer))
}

/// Makes Windows run `command` at logon, or stops it with `None`.
///
/// # Errors
/// When the registry refuses.
pub fn set(name: &str, command: Option<&str>) -> io::Result<()> {
    let (key, name) = (wide(KEY), wide(name));
    // SAFETY: the names and the value end in a zero, and the size given is the value's, in bytes.
    let status = unsafe {
        match command.map(wide) {
            Some(value) => {
                let size = size_of_val(value.as_slice()) as u32;
                RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, value.as_ptr().cast(), size)
            }
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()),
        }
    };
    match status {
        0 => Ok(()),
        NOT_FOUND if command.is_none() => Ok(()),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}
