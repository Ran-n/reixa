/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:28.262011
+ Revised: 	2026/12/23 21:48:16.244455
*/

//! `reixa-sign`: see [`reixa_sign::USAGE`].

use std::path::Path;
use std::process::ExitCode;

use reixa_sign::{USAGE, keygen, keys, public, read_secret, sign_assets, verify_assets};
use reixa_update::current_version;
use reixa_update::signature::built_in_keys;

fn run(arguments: &[String]) -> Result<String, String> {
    let paths = |from: usize| -> Result<Vec<&Path>, String> {
        let list: Vec<&Path> = arguments[from..].iter().map(Path::new).collect();
        if list.is_empty() { Err(format!("no files given\n\n{USAGE}")) } else { Ok(list) }
    };
    let secret_at = |at: usize| arguments.get(at).ok_or_else(|| format!("no secret file given\n\n{USAGE}"));
    match arguments.first().map(String::as_str) {
        Some("keygen") => keygen(Path::new(secret_at(1)?)),
        Some("public") => Ok(public(&read_secret(secret_at(1)?)?)),
        Some("sign") => {
            let secret = read_secret(secret_at(1)?)?;
            Ok(sign_assets(&secret, &paths(2)?, &current_version())?.join("\n") + "\n")
        }
        Some("verify") => Ok(verify_assets(&paths(1)?, &current_version(), &built_in_keys())?.join("\n") + "\n"),
        Some("keys") => Ok(keys()),
        Some("--help" | "-h") => Ok(format!("{USAGE}\n")),
        Some(other) => Err(format!("unknown command {other:?}\n\n{USAGE}")),
        None => Err(USAGE.to_owned()),
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("reixa-sign: {message}");
            ExitCode::FAILURE
        }
    }
}
