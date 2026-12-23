/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 12:55:21.646872
+ Revised: 	2026/12/23 22:16:49.155483
*/

//! The program's entry: `--version`, `--quit`, the administrator's run of an update, or the app itself.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.first().map(String::as_str) {
        Some("--version") => reixa::run::print_version(),
        Some("--quit") => reixa::run::ask_to_quit(),
        // before any window, log file or running copy's mark: it may run as another account
        Some(flag) if flag == reixa_update::REPLACE_FLAG => {
            reixa::updating::replace_installed(arguments.get(1).map(std::path::PathBuf::from))
        }
        _ => reixa::run::run(&arguments),
    }
}
