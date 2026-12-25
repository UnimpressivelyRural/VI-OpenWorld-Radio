// New in VI OpenWorld Radio, written by an AI (Claude).

//! ow_radio_setup.log, next to the program: what the app was doing, so that a crash can be traced. Started afresh at
//! each launch. No sign-in, links or playlist names go into it.

use std::io::Write;
use std::path::PathBuf;

fn path() -> Option<PathBuf> { Some(std::env::current_exe().ok()?.with_file_name("ow_radio_setup.log")) }

pub fn note(text: &str) {
    let Some(path) = path() else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = writeln!(f, "{text}"); }
}

pub fn start() {
    if let Some(path) = path() { let _ = std::fs::remove_file(path); }
    note(concat!("VI OpenWorld Radio Setup ", env!("CARGO_PKG_VERSION")));
    std::panic::set_hook(Box::new(|p| note(&format!("panic: {p}"))));
}
