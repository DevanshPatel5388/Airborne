#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    std::process::exit(airborne_app::win::main());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The Airborne app runs on Windows. On this system use the airborne client or the Mac app.");
    std::process::exit(2);
}
