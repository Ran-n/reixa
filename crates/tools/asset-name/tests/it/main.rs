/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:28.127127
+ Revised: 	2026/12/23 21:48:15.387595
*/

use std::process::Command;

const TOOL: &str = env!("CARGO_BIN_EXE_reixa-asset-name");

fn run(arguments: &[&str], target: Option<&str>) -> (bool, String) {
    let mut command = Command::new(TOOL);
    command.args(arguments).env_remove("REIXA_RELEASE_TARGET");
    if let Some(target) = target {
        command.env("REIXA_RELEASE_TARGET", target);
    }
    let output = command.output().unwrap();
    let text = if output.status.success() { output.stdout } else { output.stderr };
    (output.status.success(), String::from_utf8_lossy(&text).trim().to_owned())
}

/// A release build (the debug override stands in for one) prints its own portable file's name.
#[test]
fn a_release_build_prints_its_own_name() {
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(run(&[], Some("windows-x86_64")), (true, format!("reixa-{version}-windows-x86_64-portable.exe")));
}

#[test]
fn names_any_target_and_form() {
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(run(&["windows-x86_64", "setup"], None), (true, format!("reixa-{version}-windows-x86_64-setup.exe")));
    assert_eq!(run(&["windows-x86_64"], None), (true, format!("reixa-{version}-windows-x86_64-portable.exe")));
}

#[test]
fn wrong_inputs_give_a_reason() {
    assert!(run(&[], None).1.contains("built from source"));
    assert!(run(&["plan9"], None).1.contains("unknown target"));
    assert!(run(&["linux-x86_64"], None).1.contains("unknown target"), "only Windows is supported");
    assert!(run(&["windows-x86_64", "zip"], None).1.contains("unknown form"));
    assert!(run(&["windows-x86_64", "setup", "junk"], None).1.contains("unexpected argument"));
}
