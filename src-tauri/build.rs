use std::{env, fs, path::Path};

fn main() {
    // The bundled FurrVI menu / emote files live in FurrVI\dist beside a source checkout, not in git.
    // Tauri refuses a build when a configured resource is missing, so drop only the missing entries
    // for this build. Present files are still bundled under the same names.
    patch_optional_resources();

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

/// Merge a `bundle.resources` map/array with only the sources that exist on this machine into the
/// Tauri config. The merge is set both in this process (for `tauri_build`) and for rustc (so
/// `generate_context!` sees the same config).
fn patch_optional_resources() {
    println!("cargo:rerun-if-env-changed=TAURI_CONFIG");
    if let Ok(config) = env::var("TAURI_CONFIG") {
        println!("cargo:rustc-env=TAURI_CONFIG={config}");
        return;
    }

    println!("cargo:rerun-if-changed=tauri.conf.json");
    let Ok(text) = fs::read_to_string("tauri.conf.json") else { return };
    let Ok(config) = serde_json::from_str::<serde_json::Value>(&text) else { return };
    let Some(resources) = config.get("bundle").and_then(|b| b.get("resources")) else { return };

    let filtered = match resources {
        // JSON Merge Patch removes a member when its value is null (arrays replace wholesale).
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.iter()
                .map(|(src, dest)| {
                    let exists = Path::new(src).exists();
                    println!("cargo:rerun-if-changed={src}");
                    let value = if exists { dest.clone() } else { serde_json::Value::Null };
                    (src.clone(), value)
                })
                .collect(),
        ),
        serde_json::Value::Array(list) => serde_json::Value::Array(
            list.iter()
                .filter(|v| {
                    let exists = v.as_str().is_some_and(|src| Path::new(src).exists());
                    if let Some(src) = v.as_str() {
                        println!("cargo:rerun-if-changed={src}");
                    }
                    exists
                })
                .cloned()
                .collect(),
        ),
        _ => return,
    };

    let patch = serde_json::json!({ "bundle": { "resources": filtered } }).to_string();
    env::set_var("TAURI_CONFIG", &patch);
    println!("cargo:rustc-env=TAURI_CONFIG={patch}");
}
