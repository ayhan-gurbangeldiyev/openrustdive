#[test]
fn public_version_matches_manifest() {
    assert_eq!(openrustdive_core::VERSION, env!("CARGO_PKG_VERSION"));
}
