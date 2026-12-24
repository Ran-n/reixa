/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/24 23:19:05.139413
+ Revised: 	2026/12/24 23:19:05.139413
*/

//! The running mark of the whole computer: a mutex that programs in other people's sessions can see.

use std::io;
use std::ptr::{from_ref, null_mut};

use windows_sys::Win32::Foundation::{HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_sys::Win32::System::Threading::CreateMutexExW;

/// The right to look at a mutex and wait for it, and nothing more.
const SYNCHRONIZE: u32 = 0x0010_0000;
/// Everybody may look, administrators and the system may do anything. Without it only the account that made the mutex
/// could open it, and another person's copy would go unseen.
const EVERYBODY_LOOKS: &str = "D:(A;;0x100000;;;WD)(A;;GA;;;BA)(A;;GA;;;SY)";

/// Creates the mutex, or opens the one another copy made. It asks only to look, so a copy of another account that came
/// first is no obstacle.
pub fn create(name: &str) -> io::Result<isize> {
    let descriptor = Descriptor::read(EVERYBODY_LOOKS)?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    let name = wide(name);
    #[expect(unsafe_code, reason = "one reviewed Win32 call; see SAFETY")]
    // SAFETY: the attributes, their descriptor and the null-terminated name outlive the call.
    let handle: HANDLE = unsafe { CreateMutexExW(from_ref(&attributes), name.as_ptr(), 0, SYNCHRONIZE) };
    if handle.is_null() { Err(io::Error::last_os_error()) } else { Ok(handle as isize) }
}

/// A security descriptor Windows allocated, freed when dropped.
struct Descriptor(PSECURITY_DESCRIPTOR);

impl Descriptor {
    fn read(rights: &str) -> io::Result<Self> {
        let rights = wide(rights);
        let mut descriptor = null_mut();
        #[expect(unsafe_code, reason = "one reviewed Win32 call; see SAFETY")]
        // SAFETY: a null-terminated text, and an output pointer of ours that receives the block to free.
        let read = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                rights.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            )
        };
        if read == 0 { Err(io::Error::last_os_error()) } else { Ok(Self(descriptor)) }
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        #[expect(unsafe_code, reason = "one reviewed Win32 call; see SAFETY")]
        // SAFETY: the block came from the call in `read` and isn't used after this.
        unsafe {
            LocalFree(self.0);
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_of_the_whole_computer_can_be_held_by_two_copies() {
        let name = format!(r"Global\reixa-test-{}", std::process::id());
        create(&name).expect("the first copy");
        create(&name).expect("a second one, which may only look");
    }
}
