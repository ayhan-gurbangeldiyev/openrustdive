#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
fn main() {
    mac::launch();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("This developer preview requires Apple Silicon macOS.");
    std::process::exit(2);
}
