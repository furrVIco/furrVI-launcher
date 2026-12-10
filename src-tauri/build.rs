fn main() {
    // The released FurrVI runs as administrator: its manifest asks Windows for it at every start
    // (see app.manifest). Debug builds (`tauri dev`, `cargo test`) keep the default manifest, so
    // they still start unelevated (an elevated test binary can't be run by cargo: os error 740).
    let release = std::env::var("PROFILE").as_deref() == Ok("release");
    if release {
        let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("tauri build script failed");
    } else {
        tauri_build::build()
    }
    println!("cargo:rerun-if-changed=app.manifest");
    save_signing(release);
}

/// The save editor's signing states (16 hex words) are built into release setups only. They come from
/// `FURRVI_SAVE_SIGNING` in the environment, else from `launcher/.env.local` (never committed). A build
/// without them still works: the editor then reads `save-signing.txt` or stays read-only.
fn save_signing(release: bool) {
    println!("cargo:rerun-if-env-changed=FURRVI_SAVE_SIGNING");
    let env_local = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.env.local");
    println!("cargo:rerun-if-changed={}", env_local.display());
    let value = std::env::var("FURRVI_SAVE_SIGNING").ok().filter(|v| !v.trim().is_empty()).or_else(|| {
        std::fs::read_to_string(&env_local).ok()?.lines().find_map(|l| {
            let v = l.trim().strip_prefix("FURRVI_SAVE_SIGNING=")?.trim().trim_matches('"');
            (!v.is_empty()).then(|| v.to_string())
        })
    });
    match value {
        Some(v) => println!("cargo:rustc-env=FURRVI_SAVE_SIGNING_EMBED={v}"),
        None if release => println!("cargo:warning=FURRVI_SAVE_SIGNING is not set: this build's save editor cannot write saves"),
        None => {}
    }
}
