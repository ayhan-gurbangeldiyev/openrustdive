#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn main() {
    ord_ax_lab::run()
}
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn main() {
    std::process::exit(2)
}
