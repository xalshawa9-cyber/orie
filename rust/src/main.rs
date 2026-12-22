#![cfg_attr(windows, windows_subsystem = "windows")]

// The parts without Windows types are built and tested everywhere.
#[cfg_attr(not(windows), allow(dead_code))]
mod address;
#[cfg_attr(not(windows), allow(dead_code))]
mod bridge;
#[cfg_attr(not(windows), allow(dead_code))]
mod model;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    win::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Orie is a Windows-only WebView2 application.");
}
