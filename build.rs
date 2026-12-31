fn main() {
    println!("cargo:rerun-if-changed=assets");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/owl.rc", embed_resource::NONE).manifest_required().unwrap();
        if std::env::var_os("CARGO_FEATURE_PAGE").is_some() { owl_for_the_page(); }
    }
}
/// The owl on the settings page is this very library, compiled once more as WebAssembly.
fn owl_for_the_page() {
    for p in ["src", "page/owl"] { println!("cargo:rerun-if-changed={p}"); }
    let var = |n: &str| std::env::var(n).unwrap(); let out = std::path::PathBuf::from(var("OUT_DIR")); let dir = out.join("page");
    let mut c = std::process::Command::new(var("CARGO")); c.current_dir(var("CARGO_MANIFEST_DIR")).args(["build", "--release", "--locked", "--target", "wasm32-unknown-unknown", "--manifest-path", "page/owl/Cargo.toml", "--target-dir"]).arg(&dir);
    // What was asked of this build is not meant for that one.
    for (k, _) in std::env::vars_os() { if k.to_str().is_some_and(|k| k.starts_with("CARGO_") && k != "CARGO_HOME" && !k.starts_with("CARGO_HTTP") && !k.starts_with("CARGO_NET") || k == "RUSTFLAGS" || k == "TARGET" || k == "RUSTC_WORKSPACE_WRAPPER") { c.env_remove(k); } }
    let ok = c.env("RUSTFLAGS", "-C target-feature=+simd128").status().is_ok_and(|s| s.success());
    assert!(ok, "the settings page needs the owl as WebAssembly: rustup target add wasm32-unknown-unknown");
    std::fs::copy(dir.join("wasm32-unknown-unknown/release/owl_page.wasm"), out.join("owl.wasm")).unwrap();
}
