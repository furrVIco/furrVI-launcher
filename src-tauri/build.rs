fn main() {
    // The released FurrVI runs as administrator: its manifest asks Windows for it at every start
    // (see app.manifest). Debug builds (`tauri dev`, `cargo test`) keep the default manifest, so
    // they still start unelevated (an elevated test binary can't be run by cargo: os error 740).
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("tauri build script failed");
    } else {
        tauri_build::build()
    }
    println!("cargo:rerun-if-changed=app.manifest");
}
