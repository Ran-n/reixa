/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:45:14.059409
+ Revised: 	2026/12/23 12:45:14.059409
*/

//! The running programs and who started them.

use std::collections::HashMap;

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

use crate::text;

/// Deep enough for a terminal, its shell and what runs in it; also ends a loop made by a reused id.
const MAX_DEPTH: usize = 6;

pub struct Processes {
    names: HashMap<u32, String>,
    children: HashMap<u32, Vec<u32>>,
}

impl Processes {
    pub fn now() -> Self {
        let mut all = Self { names: HashMap::new(), children: HashMap::new() };
        // SAFETY: the snapshot is closed below, and `entry` has its size set as the calls require.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return all;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snapshot, &raw mut entry);
            while more != 0 {
                all.names.insert(entry.th32ProcessID, text(&entry.szExeFile).to_lowercase());
                all.children.entry(entry.th32ParentProcessID).or_default().push(entry.th32ProcessID);
                more = Process32NextW(snapshot, &raw mut entry);
            }
            CloseHandle(snapshot);
        }
        all
    }

    pub fn name(&self, pid: u32) -> String {
        self.names.get(&pid).cloned().unwrap_or_default()
    }

    /// The names of the programs started by `pid`, and by those.
    pub fn inside(&self, pid: u32) -> Vec<String> {
        let mut names = Vec::new();
        let mut level = vec![pid];
        for _ in 0..MAX_DEPTH {
            level = level.iter().filter_map(|p| self.children.get(p)).flatten().copied().filter(|p| *p != 0).collect();
            names.extend(level.iter().map(|p| self.name(*p)));
        }
        names.sort();
        names.dedup();
        names
    }
}
