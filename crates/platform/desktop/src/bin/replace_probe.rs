/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/09 17:10:26.849824
+ Revised: 	2026/12/23 21:48:06.036375
*/

//! Test helper: replaces its own program file with the file named on the command line. It is a
//! manual probe of the swap only: it checks nothing about the new file, so never ship its output.

fn main() {
    let Some(new_program) = std::env::args_os().nth(1) else {
        eprintln!("usage: reixa-replace-probe <new-program>");
        std::process::exit(2);
    };
    let program = match std::env::current_exe() {
        Ok(program) => program,
        Err(error) => {
            eprintln!("could not find this program: {error}");
            std::process::exit(1);
        }
    };
    let accept_all = |_: &std::path::Path| -> std::io::Result<()> { Ok(()) };
    match reixa_desktop::replace_program(&program, std::path::Path::new(&new_program), &accept_all) {
        Ok(aside) => {
            if let Err(error) = reixa_desktop::schedule_removal(&aside) {
                eprintln!("could not schedule the old program's removal: {error}");
            }
        }
        Err(error) => {
            eprintln!("could not replace: {error}");
            std::process::exit(1);
        }
    }
}
