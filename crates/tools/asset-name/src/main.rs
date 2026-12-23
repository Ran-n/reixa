/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:28.076744
+ Revised: 	2026/12/23 21:48:14.403046
*/

//! `reixa-asset-name [<target> [portable|setup]]`: a release file's name, from the same
//! function the updater uses, so the release workflow and the app can't disagree.
//! Without arguments it names this build's own portable file (a release build only).

use std::process::ExitCode;

use reixa_update::{Build, Form, Target, asset_name, build, current_version};

fn name(arguments: &[String]) -> Result<String, String> {
    if let Some(extra) = arguments.get(2) {
        return Err(format!("unexpected argument {extra:?}; usage: [<target> [portable|setup]]"));
    }
    let target = match arguments.first() {
        Some(key) => Target::from_key(key).ok_or_else(|| {
            let known: Vec<_> = Target::ALL.iter().map(|target| target.key()).collect();
            format!("unknown target {key:?}; known: {}", known.join(", "))
        })?,
        None => match build() {
            Build::Release(target) => target,
            Build::Source => return Err("this copy was built from source; name a target".to_owned()),
        },
    };
    let form = match arguments.get(1) {
        Some(key) => Form::from_key(key).ok_or_else(|| format!("unknown form {key:?}; use portable or setup"))?,
        None => Form::Portable,
    };
    Ok(asset_name(&current_version(), target, form))
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match name(&arguments) {
        Ok(name) => {
            println!("{name}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("reixa-asset-name: {message}");
            ExitCode::FAILURE
        }
    }
}
