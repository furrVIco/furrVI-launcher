use std::{env, fs, path::Path};

fn main() {
    // The bundled FurrVI menu / emote files live in FurrVI\dist beside a source checkout, not in git.
    // Tauri refuses a build when a configured resource is missing, so drop only the missing entries
    // for this build. Present files are still bundled under the same names.
    patch_optional_resources();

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
