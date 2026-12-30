#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() { win::main() }

#[cfg(not(windows))]
fn main() { eprintln!("Owl Cursor is a Windows app. On other systems, try: cargo run --example preview"); }
