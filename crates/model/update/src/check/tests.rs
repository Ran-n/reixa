/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:25.233691
+ Revised: 	2026/12/23 21:47:56.906068
*/

use super::*;
use crate::target::{Form, Target, asset_name, checksum_name, signature_name};

pub(super) const TARGET: Target = Target::WindowsX86_64;
pub(super) const PORTABLE: Want = Want { build: Build::Release(TARGET), form: Form::Portable };
pub(super) const SETUP: Want = Want { build: Build::Release(TARGET), form: Form::Setup };

pub(super) fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

pub(super) fn asset(name: &str, source: &str) -> Asset {
    Asset { name: name.to_owned(), url: format!("https://{source}/{name}") }
}

/// A release with this target's three files in each form, unless some are left out.
pub(super) fn release(text: &str, source: &str, leave_out: &[&str]) -> Release {
    let names: Vec<String> = [Form::Portable, Form::Setup]
        .into_iter()
        .flat_map(|form| {
            let name = asset_name(&version(text), TARGET, form);
            [name.clone(), checksum_name(&name), signature_name(&name), format!("{name}.sig")]
        })
        .collect();
    let assets = names
        .iter()
        .filter(|candidate| !leave_out.iter().any(|left| candidate.ends_with(left)))
        .map(|name| asset(name, source))
        .collect();
    Release { version: version(text), page: format!("https://{source}/page"), assets }
}

mod asking;
mod deciding;
