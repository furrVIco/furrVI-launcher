# Local `.fvpack` import - tests for `market.rs`

Paste into `mod tests` (market.rs:1377); the ignored test uses that module's `make_scratch`, `item_of` and `parts_state`.
Prerequisites (local import is not in the tree yet; names from `FurrVI-dev\market\LOCAL-FVPACK-IMPORT.md` §1-2):
- `install_pack(state, item, pack, job)` = today's `install` body from `unpack` on (§1.2); `import_file(state, path, job) -> Result<String, String>` = the sync body of `market_import_file` (MAX_PACK cap, `check_manifest` §2.3-2.10 - which must also check `new[i] == sha256(blob part)` - id rules §2.5, pack kept at `market\packs\<sha256>.fvpack`), returns the manifest id.
- `remove_item(state, item)` / `set_enabled(state, item, on) -> Result<String, String>`: the bodies of `market_remove` / `market_set_enabled` (they take `State` only for Tauri).

```rust
use flate2::{write::GzEncoder, Compression};
use serde_json::json;

fn sha(b: &[u8]) -> String { hex(&Sha256::digest(b)) }

fn gzip(raw: &[u8]) -> Vec<u8> {
    let mut e = GzEncoder::new(Vec::new(), Compression::default()); e.write_all(raw).unwrap(); e.finish().unwrap() }

/// A .fvpack: gzip of MAGIC, the u32 LE manifest length, the manifest JSON and the blob.
fn fvpack(man: serde_json::Value, blob: &[u8]) -> Vec<u8> {
    let j = serde_json::to_vec(&man).unwrap();
    let mut raw = MAGIC.to_vec();
    raw.extend((j.len() as u32).to_le_bytes()); raw.extend(&j); raw.extend(blob);
    gzip(&raw)
}

/// A format-2 ranges pack: parts [offset, length] of `file`, `news` the new bytes.
fn ranges(id: &str, file: &str, size: u64, stock: &[u8], parts: &[[u64; 2]], news: &[&[u8]]) -> Vec<u8> {
    let mut at = 0u64;
    let list: Vec<[u64; 3]> = parts.iter().zip(news).map(|(p, n)| { let x = [p[0], p[1], at]; at += n.len() as u64; x }).collect();
    fvpack(json!({"format": 2, "id": id, "version": "1.0", "ranges": [{"path": file, "size": size, "parts": list,
        "old": parts.iter().map(|p| sha(&stock[p[0] as usize..(p[0] + p[1]) as usize])).collect::<Vec<_>>(),
        "new": news.iter().map(|n| sha(n)).collect::<Vec<_>>()}]}), &news.concat())
}

fn write(t: &tempfile::TempDir, name: &str, b: &[u8]) -> PathBuf {
    let p = t.path().join(name); std::fs::write(&p, b).unwrap(); p
}

/// A temp config, a game folder (x.rpf = the 200 bytes 0..200, plus the exe an import checks) and a job.
fn setup() -> (tempfile::TempDir, PathBuf, Vec<u8>, AppState, Job) {
    let t = tempfile::tempdir().unwrap(); let g = t.path().join("game"); let stock: Vec<u8> = (0..200u8).collect();
    std::fs::create_dir_all(&g).unwrap(); std::fs::write(g.join("x.rpf"), &stock).unwrap(); std::fs::write(g.join("game_scarlett_master.exe"), b"exe").unwrap();
    let s = AppState::new(t.path().join("config")); std::fs::create_dir_all(&s.config_dir).unwrap();
    s.cfg.lock().unwrap().paths.package_dir = Some(g.display().to_string()); (t, g, stock, s, Job::default())
}

#[test]
fn import_keys_by_manifest_id_and_writes_every_part() {
    let (t, g, stock, s, job) = setup();
    let f = write(&t, "some-civic-download.fvpack", &ranges("honda-civic-coupe-94", "x.rpf", 200, &stock, &[[10, 5], [40, 5]], &[b"AAAAA", b"BBBBB"]));
    assert_eq!(import_file(&s, &f, &job).unwrap(), "honda-civic-coupe-94");
    let r = read_record_at(&s.config_dir); assert!(r.items.contains_key("honda-civic-coupe-94") && !r.items.contains_key("some-civic-download"));
    assert!(still_in(&g, &r.items["honda-civic-coupe-94"]));
    let mut x = File::open(g.join("x.rpf")).unwrap(); assert_eq!(read_at(&mut x, 10, 5, &g).unwrap(), &b"AAAAA"[..]);
    assert!(std::fs::read_to_string(g.join(EXTRAS)).unwrap().contains("honda-civic-coupe-94"));
}

#[test]
fn a_duplicate_import_is_a_noop_and_a_changed_pack_is_refused_until_removed() {
    let (t, g, stock, s, job) = setup();
    let f = write(&t, "a.fvpack", &ranges("civic", "x.rpf", 200, &stock, &[[10, 5]], &[b"AAAAA"]));
    import_file(&s, &f, &job).unwrap();
    let bin = std::fs::read(stock_path(&s.config_dir.join(STORE), "civic", 0)).unwrap();
    assert_eq!(import_file(&s, &f, &job).unwrap(), "civic");
    assert_eq!(std::fs::read(stock_path(&s.config_dir.join(STORE), "civic", 0)).unwrap(), bin);
    let f2 = write(&t, "b.fvpack", &ranges("civic", "x.rpf", 200, &stock, &[[40, 5]], &[b"BBBBB"]));
    assert!(import_file(&s, &f2, &job).is_err(), "another pack for the same id went in");
    remove_item(&s, "civic").unwrap(); import_file(&s, &f2, &job).unwrap();
    assert_eq!(read_record_at(&s.config_dir).items["civic"].ranges[0].parts, vec![[40, 5]]);
}

#[test]
fn corrupt_packs_and_another_game_build_are_refused_with_nothing_changed() {
    let (t, g, stock, _s, job) = setup();
    let good = ranges("civic", "x.rpf", 200, &stock, &[[10, 5]], &[b"AAAAA"]);
    let p = |parts: serde_json::Value, old: serde_json::Value, new: serde_json::Value| fvpack(json!({"format": 2, "id": "civic", "version": "1.0", "ranges": [{"path": "x.rpf", "size": 200, "parts": parts, "old": old, "new": new}]}), &[b'A'; 15]);
    let j = serde_json::to_vec(&json!({"format": 2, "id": "civic", "version": "1.0"})).unwrap();
    let mut len = MAGIC.to_vec(); len.extend(((j.len() + 9) as u32).to_le_bytes()); len.extend(&j);
    let bad = [
        ("bad magic", gzip(b"NOPE")), ("truncated gzip", good[..good.len() / 2].to_vec()),
        ("manifest length past the end", gzip(&len)),
        ("part past the file", p(json!([[199, 5, 0]]), json!([sha(&stock[199..])]), json!([sha(b"AAAAA")]))),
        ("overlapping parts", p(json!([[10, 10, 0], [15, 5, 10]]), json!([sha(&stock[10..20]), sha(&stock[15..20])]), json!([sha(&[0; 10]), sha(&[0; 5])]))),
        ("bad old hash", p(json!([[10, 5, 0]]), json!([sha(b"nope!")]), json!([sha(b"AAAAA")]))),
        ("bad new hash", p(json!([[10, 5, 0]]), json!([sha(&stock[10..15])]), json!([sha(b"nope!")]))),
    ];
    for (what, b) in bad {
        assert!(apply(&g, "civic", &b, &job, &[], &t.path().join("store")).is_err(), "{what} was taken");
        assert_eq!(std::fs::read(g.join("x.rpf")).unwrap(), stock, "{what} changed the file");
    }
    let mut other = stock.clone(); other[10] ^= 0x5a; std::fs::write(g.join("x.rpf"), &other).unwrap();
    let e = apply(&g, "civic", &good, &job, &[], &t.path().join("store")).unwrap_err();
    assert!(e.contains("isn't the game file"), "{e}");
    assert_eq!(std::fs::read(g.join("x.rpf")).unwrap(), other);
}

#[test]
fn a_pack_overlapping_an_installed_item_is_refused() {
    let (t, g, stock, s, job) = setup();
    import_file(&s, &write(&t, "a.fvpack", &ranges("one", "x.rpf", 200, &stock, &[[10, 10]], &[b"AAAAAAAAAA"])), &job).unwrap();
    let before = std::fs::read(g.join("x.rpf")).unwrap();
    let e = import_file(&s, &write(&t, "b.fvpack", &ranges("two", "x.rpf", 200, &stock, &[[15, 5]], &[b"BBBBB"])), &job).unwrap_err();
    assert!(e.contains("one") && e.contains("Nothing was changed"), "{e}");
    assert_eq!(std::fs::read(g.join("x.rpf")).unwrap(), before);
}

#[test]
fn off_and_remove_restore_the_stock_bytes() {
    let (t, g, stock, s, job) = setup();
    let f = write(&t, "civic.fvpack", &ranges("civic", "x.rpf", 200, &stock, &[[10, 5], [40, 5]], &[b"AAAAA", b"BBBBB"]));
    import_file(&s, &f, &job).unwrap(); remove_item(&s, "civic").unwrap();
    assert_eq!(sha(&std::fs::read(g.join("x.rpf")).unwrap()), sha(&stock), "Remove didn't restore");
    import_file(&s, &f, &job).unwrap(); assert_eq!(set_enabled(&s, "civic", false).unwrap(), "ok");
    assert_eq!(sha(&std::fs::read(g.join("x.rpf")).unwrap()), sha(&stock), "Off didn't restore");
    assert!(read_record_at(&s.config_dir).off.contains_key("civic"));
}

#[test]
fn a_format_3_mod_pack_goes_to_the_mods_record() {
    let (t, _g, _stock, s, job) = setup();
    let p = fvpack(json!({"format": 3, "id": "spotify-radio", "version": "0.7", "mod": {"folder": "vise",
        "files": [{"path": "SpotifyRadio.asi", "blob": 0, "len": 3, "sha256": sha(b"asi")}],
        "load": ["SpotifyRadio.asi"], "builds": ["max"]}}), b"asi");
    import_file(&s, &write(&t, "spotify.fvpack", &p), &job).unwrap();
    let r = read_record_at(&s.config_dir);
    let store = s.config_dir.join(STORE);
    assert!(r.items.is_empty());
    assert_eq!(r.mods["spotify-radio"].version, "0.7");
    assert!(mods::mod_present(&store, "spotify-radio", &r.mods["spotify-radio"].m));
}

/// The Civic pack on a scratch game from FURRVI_STOCK: each part holds the dev archive's bytes, read one part at a time. FURRVI_CIVIC_PACK, FURRVI_STOCK, FURRVI_SCRATCH, FURRVI_CIVIC_DEV (the dev levels.rpf).
#[test]
#[ignore]
fn civic_pack_matches_dev() {
    let pack = std::fs::read(std::env::var("FURRVI_CIVIC_PACK").unwrap()).unwrap();
    let stock = PathBuf::from(std::env::var("FURRVI_STOCK").unwrap());
    let dev = PathBuf::from(std::env::var("FURRVI_CIVIC_DEV").unwrap());
    let game = PathBuf::from(std::env::var("FURRVI_SCRATCH").unwrap()).join("furrvi-market-civic");
    let store = game.join("store");
    let (man, _) = unpack(&pack).unwrap();
    make_scratch(&game, &stock, &[&man]);
    std::fs::create_dir_all(&store).unwrap();
    apply(&game, &man.id, &pack, &Default::default(), &[], &store).unwrap();
    let mut devf = File::open(&dev).unwrap();
    for r in &man.ranges {
        let t = target(&game, &r.path).unwrap();
        let mut f = File::open(&t).unwrap();
        for &[at, n, _] in &r.parts {
            assert_eq!(read_at(&mut f, at, n, &t).unwrap(), read_at(&mut devf, at, n, &dev).unwrap(), "{} {at}", r.path);
        }
    }
    restore_shared(&game, &man.id, &item_of(&game, &man), &[], &store).unwrap();
    assert!(parts_state(&game, &man).iter().all(|&s| !s), "not stock after Remove");
}
```

What each proves:
- `import_keys_...`: the record key is `manifest.id`, never the picked file's name; parts, `still_in` and extras.txt agree. `a_duplicate_...`: same id+sha changes nothing and keeps `stock-0.bin`; another sha for the id is refused until Remove, then imports.
- `corrupt_...`: bad magic, truncated gzip, a manifest length past the end, a part past the file, overlapping parts and a wrong old/new hash all fail before a byte is written (the new-hash case needs the blob check in `check_manifest`); then a range file that isn't the pack's stock is refused ("isn't the game file") and left as it was.
- `a_pack_overlapping_...`: intersecting parts are refused naming the other item, nothing changed. `off_and_remove_...`: Remove and Off each give back exactly the stock file (SHA-256), and the record moves to `off`. `a_format_3_...`: a mod pack lands in `mods` and `market\<id>\mod`, never in `items`. `civic_pack_matches_dev` (ignored, real pack): every Civic part is the dev archive's bytes at that offset, streamed, and Remove restores stock.
