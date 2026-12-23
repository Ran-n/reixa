/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/23 17:09:12.493188
+ Revised: 	2026/12/23 21:47:54.237799
*/

//! Gives the program file its icon, for Explorer, the taskbar and the Start menu.

const ICON: &str = "../../../assets/logo.ico";

fn main() {
    println!("cargo:rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon(ICON)
            .set("FileDescription", "Reixa")
            .set("ProductName", "Reixa")
            .set("CompanyName", "Breren");
        let done = resource.compile();
        done.unwrap_or_else(|e| panic!("could not put {ICON} in the program: {e}"));
    }
}
