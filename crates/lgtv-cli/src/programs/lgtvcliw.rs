//! lgtvcliw: `lgtvcli` without a console window, for shortcuts, Stream Deck and Task
//! Scheduler (like pythonw.exe; CLAUDE.md improvement 3).
//!
//! `windows_subsystem = "windows"` is Rust's /SUBSYSTEM:WINDOWS: Windows opens no console
//! for this program. Output reaches a redirect (`lgtvcliw -poweroff > out.txt`) or a
//! script that captures it; otherwise it is dropped (plan.md decision M9). The attribute
//! must sit at the top of a program's root file, which is why this file exists.
//! On Linux and macOS it is ignored, and `lgtvcliw` behaves exactly like `lgtvcli`
//! (it is not shipped there).

#![windows_subsystem = "windows"]

fn main() {
    lgtv_cli::main();
}
