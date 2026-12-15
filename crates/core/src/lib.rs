//! Shared project metadata. No device or model access is implemented.
#![forbid(unsafe_code)]

/// Version of the core library from its Cargo manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
