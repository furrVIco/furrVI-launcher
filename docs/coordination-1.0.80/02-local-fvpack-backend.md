# 02 - Local .fvpack import: backend patch

Scope: the Rust side of importing a `.fvpack` the player picked; sketches only, not applied. `FurrVI-dev\market\LOCAL-FVPACK-IMPORT.md` (the design read named) is missing from the tree - only `docs\COORDINATION-1.0.80.md:20` mentions it - so the checks come from `FurrVI-dev\market\fvpack-spec.md` §5 and market.rs itself. The frontend is another document's scope.

## 1. Record additions (market.rs:127-199)

- `InstalledItem` (market.rs:155-169): `#[serde(default)] source: Option<Source>,` after `adopted`; `Source` is `#[serde(rename_all = "camelCase")] struct Source { kind: String, sha256: String }` (kind "local", sha256 = hex of the kept pack, as hex() at market.rs:426-428). The id keys the record; the sha256 names the exact pack, so the same id with another pack is refused.
- `OffItem` (market.rs:185-190) and `ModEntry` (market.rs:192-199): the same field - off moves the item to `OffItem` (market.rs:1287), and a local mod's pack is deleted on remove.
- `Installed` (market.rs:201-213): `pub local: bool,` set at market.rs:1211 (`i.source.is_some()`), :1213, :1218; Serialize-only, and src\stores\marketplace.ts:265 ignores extra fields.

Compatibility: every new field is `Option` with `#[serde(default)]`, like market.rs:161-168 and :175-182. `read_record_at` falls back to `Record::default()` on a parse error (market.rs:227-229), so a missing default would wipe the list; serde ignores unknown fields (no `deny_unknown_fields`), so an older launcher reads a new file and drops `source`. Writing is unchanged (market.rs:231-234). Literals to update: market.rs:315-331, :1020, :1035-1045, :1102-1105, :1287, :1391-1398.

## 2. install() -> install_pack() (market.rs:1006-1051; market_install at :1142-1173 is unchanged)

```rust
fn install(state: &AppState, item: &str, url: &str, sha256: &str, job: &Job) -> Result<String, String> {
    set(job, "download", "Downloading", 0);    // market.rs:1008
    let pack = download(url, sha256, job)?;    // market.rs:1009
    install_pack(state, item, &pack, None, job)
}
/// The rest of the old install(); `source` is what the record keeps about where the pack came from.
fn install_pack(state: &AppState, item: &str, pack: &[u8], source: Option<&Source>, job: &Job) -> Result<String, String> {
    let game = game_dir(state);                // market.rs:1007
    let (man, blob) = unpack(pack)?;            // market.rs:1010
    if man.id != item { return Err("The download is a different item.".into()); }  // market.rs:1011-1013
    if man.r#mod.is_some() { /* market.rs:1014-1023, with source: source.cloned() in ModEntry at :1020 */ }
    drop(blob);
    if !game.join("game_scarlett_master.exe").is_file() { /* market.rs:1025-1027 */ }
    if let Some(ranges) = already_in(&game, &man, job)? {        // market.rs:1028-1031
        adopt(state, &game, item, &man, ranges, source)?;        // adopt gains the parameter (market.rs:1100-1110)
        return Ok(man.version);
    }
    let others = others_in(&read_record(state), &game, item);    // market.rs:1032
    let man = apply(&game, item, pack, job, &others, &store_root(state))?;  // market.rs:1033
    let mut r = read_record(state);
    r.items.insert(item.to_string(), InstalledItem { /* market.rs:1037-1044 */ source: source.cloned() });
    r.off.remove(item); r.hidden.remove(item);  // market.rs:1046-1047
    write_record(state, &r)?;                  // market.rs:1048-1049
    write_extras(&game, &r)?;
    Ok(man.version)
}
```

## 3. market_import (new, after market_detect, market.rs:1139)

```rust
fn pack_path(store: &Path, sha256: &str) -> PathBuf { store.join("packs").join(format!("{sha256}.fvpack")) }
/// The manifest id is a record key, a JOBS key and a folder name (market.rs:833, :992; market_mods.rs:237).
fn safe_item(id: &str) -> Result<(), String> {
    let ok = !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if ok && id != "." && id != ".." { Ok(()) } else { Err(format!("The pack's item id can't be used as a name: {id}")) }
}
fn read_pack(path: &Path) -> Result<Vec<u8>, String>;  // to write: metadata len and bytes read capped at MAX_PACK (market.rs:44, :445-447, :460-462)
/// A .fvpack the player picked: the Marketplace install without account, catalog or URL; returns the item id, polled
/// via market_job(item) (market.rs:1175-1178).
#[tauri::command(async)]   // like market_detect (market.rs:1114): unpack runs off the UI thread
pub fn market_import(app: tauri::AppHandle, state: State<'_, AppState>, path: String) -> Result<String, String> {
    if game_running() { return Err("Close the game first.".into()); }  // market.rs:1144-1146
    let pack = read_pack(Path::new(&path))?;
    let (man, _) = unpack(&pack)?;                                      // market.rs:469-506
    safe_item(&man.id)?;
    let item = man.id;
    let source = Source { kind: "local".into(), sha256: hex(&Sha256::digest(&pack)) };
    let r = read_record(&state);
    if r.items.contains_key(&item) || r.mods.contains_key(&item) { return Err(format!("{item} is already installed. Remove it first.")); }
    if JOBS.lock().unwrap().values().any(|j| matches!(j.lock().unwrap().step.as_str(), "download" | "check" | "patch")) {
        return Err("Another item is installing. Wait for it to finish.".into());  // market.rs:1148-1152
    }
    // outside market\<item>: restore_shared deletes that folder (market.rs:992)
    let kept = pack_path(&store_root(&state), &source.sha256);
    if let Some(p) = kept.parent() { std::fs::create_dir_all(p).map_err(|e| format!("can't create {}: {e}", p.display()))?; }
    std::fs::write(&kept, &pack).map_err(|e| format!("can't keep {}: {e}", kept.display()))?;
    let job: Job = Arc::new(Mutex::new(MarketJob { item: item.clone(), step: "download".into(), ..Default::default() }));  // market.rs:1147
    JOBS.lock().unwrap().insert(item.clone(), job.clone());             // market.rs:1153
    std::thread::spawn(move || {
        use tauri::Manager;
        let state = app.state::<AppState>();                            // market.rs:1156-1157
        let r = install_pack(&state, &item, &pack, Some(&source), &job);
        // same done/error tail as market.rs:1159-1170 ("Installed version {v}" / the error message)
    });
    Ok(item)
}
```

An off item's old pack (another SHA-256) is deleted after a successful install; the record no longer names it.

## 4. Re-enable and remove

The exact fix, replacing market.rs:1273-1275: `if enabled { let local = r.off.get(&item).is_some_and(|o| o.source.is_some()); return Ok(if local { "local" } else if r.off.contains_key(&item) { "download" } else { "ok" }.into()); }`

Keeping the source when an item goes off, market.rs:1287: `r.off.insert(item.clone(), OffItem { version: it.version, game_dir: it.game_dir, source: it.source.clone() });`

src\stores\marketplace.ts:428-430 handles only `"download"`; it needs `if (r === "local") void marketLocalEnable(id)`.

```rust
/// Reinstalls a local item turned off, from the pack kept for it ("local" above).
#[tauri::command]
pub fn market_local_enable(app: tauri::AppHandle, state: State<'_, AppState>, item: String) -> Result<(), String> {
    if game_running() { return Err("Close the game first.".into()); }  // market.rs:1279-1281
    let source = read_record(&state).off.get(&item).and_then(|o| o.source.clone()).ok_or("That item isn't a local pack turned off.")?;
    let pack = std::fs::read(pack_path(&store_root(&state), &source.sha256)).map_err(|_| format!("The pack kept for {item} is gone. Import it again."))?;
    // then market_import's job block and thread tail (market.rs:1147-1170): install_pack(&state, &item, &pack, Some(&source), &job)
    Ok(())
}
/// Removes a local item (installed, off or mod) and the pack kept for it.
#[tauri::command]
pub fn market_local_remove(state: State<'_, AppState>, item: String) -> Result<(), String> {
    let r = read_record(&state);
    let source = r.items.get(&item).and_then(|i| i.source.clone())
        .or_else(|| r.off.get(&item).and_then(|o| o.source.clone()))
        .or_else(|| r.mods.get(&item).and_then(|m| m.source.clone()));
    remove(&state, &item)?;  // market_remove's body (market.rs:1224-1249) as a private helper
    if let Some(s) = source { let _ = std::fs::remove_file(pack_path(&store_root(&state), &s.sha256)); }
    Ok(())
}
```

`market_remove` keeps its signature and calls `remove(&state, &item)`; `fn remove(state: &AppState, item: &str) -> Result<(), String>` holds market.rs:1226-1248.

## 5. Refusals and messages

All commands here return `Result<_, String>` (market.rs:1143, :1225, :1255, :1331), so no new enum: the messages are the contract.

- "Close the game first." - import and local enable (same text as market.rs:1145, :1227, :1280); "Another item is installing. Wait for it to finish." - market.rs:1151.
- "Can't read <path>: <e>", "<path> isn't a file.", "The pack is too big." - read_pack, the size cap of market.rs:44, :446, :461.
- unpack's: "The download isn't a FurrVI pack..." (market.rs:474-476), "The pack is cut short." (:482, :503), "The pack's list of files is damaged." (:483, :492, :497), "This pack needs a newer launcher. Update FurrVI." (:486).
- "The pack's item id can't be used as a name: <id>" - safe_item; "<id> is already installed. Remove it first." - in `items` or `mods`; `off` is allowed (market.rs:1046 clears it); apply/mod refusals are unchanged: market.rs:690, :761, :790, :820, :549, :827; market_mods.rs:247, :261.

## 6. Registration (src-tauri\src\lib.rs)

```rust
// after market::market_mod_set (lib.rs:93)
market::market_import,
market::market_local_enable,
market::market_local_remove,
```

The dialog plugin used to pick the file is already registered (lib.rs:43).

Notes: the id is a global record key like a catalog item (market.rs:171-183, insert :1035), so one game folder per id - existing behaviour. A failed import after the copy leaves `market\packs\<sha>.fvpack`; a later import of the same file reuses it and market_local_remove deletes it.
