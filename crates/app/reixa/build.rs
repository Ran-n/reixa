/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:09:12.493188
+ Revised: 	2026/12/23 17:09:12.493188
*/

//! Gives the program file its icon, for Explorer, the taskbar and the Start menu.

const ICON: &str = "../../../assets/logo.ico";

fn main() {
    println!("cargo:rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let done = winresource::WindowsResource::new().set_icon(ICON).compile();
        done.unwrap_or_else(|e| panic!("could not put {ICON} in the program: {e}"));
    }
}
