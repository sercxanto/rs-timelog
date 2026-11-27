use std::path::Path;

use tauri_build::{Attributes, WindowsAttributes};

fn main() {
    let target = |key: &str| std::env::var(key).unwrap_or_default();
    let msvc =
        target("CARGO_CFG_TARGET_OS") == "windows" && target("CARGO_CFG_TARGET_ENV") == "msvc";
    // The dialog plugin needs version 6 of the common controls, which Windows
    // only provides to programs whose manifest asks for it. Without it they do
    // not start (STATUS_ENTRYPOINT_NOT_FOUND). tauri-build would embed such a
    // manifest in the app alone, so the linker embeds it instead: in the app
    // and in the test programs.
    let windows = if msvc {
        embed_manifest("windows-app-manifest.xml");
        WindowsAttributes::new_without_app_manifest()
    } else {
        WindowsAttributes::new()
    };
    let attributes = Attributes::new().windows_attributes(windows);
    if let Err(error) = tauri_build::try_build(attributes) {
        panic!("tauri-build failed: {error:#}");
    }
}

/// Has the linker embed the manifest `file` of this directory in every program.
fn embed_manifest(file: &str) {
    let directory = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
    let manifest = Path::new(&directory).join(file);
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
}
