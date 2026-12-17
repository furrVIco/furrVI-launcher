# 10 - Verification harness and evidence checklist (1.0.80)

Proves (a) auto-update toggle, (b) local .fvpack import on Mods, (c) VODKA build card, (d) Civic pack 1:1.
Tree state 2026-12-17: (a)-(c) are not implemented in this checkout yet (no `furrvi.autoUpdate`, `market_import` or `vodka.rs`); (d)'s tools and pack exist. Nothing here was run now: another session may hold the cargo lock (COORDINATION-1.0.80.md:43).

## 1. Commands (PowerShell 7, repo root; run once the tree is safe)

```powershell
npx vitest run                                      # package.json:10; node env, src/**/*.test.ts (vite.config.ts:13)
npm run typecheck                                   # package.json:11 = tsc -b --noEmit (the Tauri frontend)
cargo check --manifest-path src-tauri\Cargo.toml     # only crate: furrvi-launcher, lib furrvi_launcher_lib (src-tauri\Cargo.toml:1-10)
cargo test  --manifest-path src-tauri\Cargo.toml --lib   # unit tests; src-tauri\tests holds fixtures only
cargo test  --release --manifest-path src-tauri\Cargo.toml --lib market -- --ignored --test-threads=1 --nocapture
# ^ CIVIC-PUBLISH.md:90-93; --test-threads=1 because env-var tests are process-global (LOCAL-IMPORT-VODKA-TESTS.md:89)
```

Env for the ignored run (all read in market.rs):

```powershell
$env:FURRVI_PACKS        = "C:\Users\bxdr\Downloads\GTA\FurrVI-dev\market\packs"   # :1538
$env:FURRVI_STOCK        = "C:\Users\bxdr\Downloads\GTA"                          # :1539 (stock levels.rpf lives here)
$env:FURRVI_SCRATCH      = "C:\Users\bxdr\AppData\Local\Temp\opencode"            # :1534, needs sparse-file NTFS
$env:FURRVI_TTPF         = "<path to furrvi-ttpf.exe>"                            # :643-651
$env:FURRVI_EXPECT_FILES = "levels.rpf=C:\Users\bxdr\Downloads\GTA\FurrVI-dev\cars\gtr\levels.rpf"  # :1637-1645, only when every car pack is current
$env:FURRVI_TTPF_EXPECT  = "<texture path>=<dev ttp>"                             # :1625-1635, optional
$env:FURRVI_FULL         = "data.rpf|packs.rpf"                                   # :1571-1573, optional
$env:FURRVI_MOD_PACKS    = "C:\Users\bxdr\Downloads\GTA\FurrVI-dev\market\packs\mods"  # market_mods.rs:1094-1099, optional
```

The same filter also runs ignored tests that unwrap their own env - FURRVI_GAME (market.rs:1500), FURRVI_PACK_TEST (:1421), FURRVI_EMOTES (:1863-1866) - so set them or narrow to `market::tests::car_packs_combine_and_restore` / `market::tests::pack_edge_cases` (:1537, :1730). Pass: every command exits 0 and the cargo summary lists the needed tests as passed, not `ignored`.

## 2. Per feature

### (a) Auto-update toggle

Behaviour now: 6 s after start, then every 30 min, the launcher checks and pops a dialog plus auto-downloads MID/HIGH (TierBuilds.tsx:451, 461-498, 491-492, 479-486); "Later" lasts the session (:453); the dialog is :500-533; the Settings panel is `LauncherUpdatePanel` (:587-637, mounted Settings.tsx:310); UI prefs persist in localStorage (themes.ts:64-72, i18n.ts:70-92).

Tests that must pass (frontend only, no Rust change):

- New pure module + `src/lib/autoUpdate.test.ts` (same style as settingsTransfer.test.ts, run by vite.config.ts:13): key absent -> on, "0" -> off, "1" -> on, garbage -> on, and the scheduler predicate is false when off.
- `npm run typecheck` clean and the 7 existing lib tests still green.

UI steps (human): Settings -> Updates -> switch "Check for updates automatically" off; DevTools -> localStorage `furrvi.autoUpdate` is "0"; restart the launcher -> still off; with a newer release available, no dialog appears 6 s after start and no tier-build download starts (TierBuilds.tsx:479-486); "Check for updates" still works (:602-604); switch on -> dialog returns at the next tick.

### (b) Local .fvpack import on the Mods page

Code: split `install()` after its download (market.rs:1006-1051) into `install_pack`; add `market_import`, registered beside `market_install` (:1142-1173, lib.rs:86-93); reuse unpack/apply/already_in (:469-506, :754-919, :1057-1110); hide Update for local rows (MarketMods.tsx:186-218); design MODS-PAGE-ANALYSIS.md:60-66. Frontend: MarketMods.tsx:142-164, 167-170, 221-251, 253-310, 388-403; stores/marketplace.ts:262-284, 285-331, 420-449.

Rust tests that must pass (add to the market.rs test module, market.rs:1377; name them `import_pack_*`):

- Manifest validation: bad magic, short header, cut manifest, format 0 or > FORMAT, parts/old/new length mismatch, unsorted or overlapping parts, part or blob slice past the end (market.rs:469-506).
- Path safety: `..\..\x`, `C:\x`, `/abs`, empty segment are refused before any write (market.rs:362-371).
- Id keying: the record key is `manifest.id`, not the file name; the same bytes offered as another id are refused (market.rs:1011-1013, 1035-1045, 756-758).
- Duplicate import is a successful no-op and keeps `stock-<k>.bin` and the version (market.rs:801-803); re-import of a newer version applies because `others_in` excludes the item itself (:1001-1004).
- Overlap with another item is refused naming it, plus "Nothing was changed" (market.rs:688-709, 759).
- Corrupt pack or a file over MAX_PACK: nothing written, no `market\<id>` folder (market.rs:445-447, :469-506).
- Revert restores stock exactly and deletes the record entry, extras.txt line and `market\<id>` (market.rs:947-994, 1243-1246); format-3 packs go through `install_mod` and an already-in-game import is adopted (:1014-1022, :1028-1030).
- TS: a pure row-validation test (keyed by manifest id, duplicate shows once, unknown format shows "needs a newer launcher", market.rs:485-487).

UI steps (human): Mods -> Import -> `FurrVI-dev\market\packs\honda-civic-coupe-94-1.0.fvpack`; job progress reaches done; the card appears once with "Installed · on" (MarketMods.tsx:167-170) and no Update button; toggle off -> "Installed · off" and the bytes leave the game (market.rs:1276-1291); toggle on -> reinstalls from the kept local pack (gap MODS-PAGE-ANALYSIS.md:64); Remove -> card gone and extras.txt line gone (market.rs:1243-1246); importing the same file again keeps one row; with the game running the import is refused (market.rs:1144-1146).

### (c) VODKA build card

Code: new `src-tauri/src/vodka.rs` (Prefs/Info/paths/commands) per VODKA-BUILD-INTEGRATION.md:41-59, registered beside `astra_*`/`darner_*` (lib.rs:99-115); it replaces the custom-VODKA path (custom/mod.rs:313-338, astra.rs:1204-1254, 1606-1612); tables to extend: processes/mod.rs:7, nvidia_drs.rs:23, nip.rs:17.

Rust tests that must pass (module `vodka` -> `cargo test --lib vodka`):

- Prefs roundtrip with every field, missing fields default, corrupt file loads defaults (pattern config/mod.rs:791-809); save clamps resolution/upscaler/scale 1.5 -> 0.667 etc. (pattern astra.rs:850-887).
- Selecting VODKA clears the other cards (astra.rs:891-900).
- Detection: vodka.exe + shader-replace + no Cargo.toml; vodka-launcher.exe alone is not a build; shader-replace without an exe is not; version is the first `## x.y.z` of CHANGELOG.md, None for Unreleased (custom/mod.rs:313-327; existing tests :876-905).
- Tables: "vodka" appears once in GAME_PROCESS_NAMES and `is_game_name("vodka.exe")` is true while "vodka-launcher.exe" is false (processes/mod.rs:7, 30-33); ("vodka","vodka.exe") once in BUILD_EXES (nvidia_drs.rs:23); ("vodka.exe","VODKA") once in EXECUTABLES (nip.rs:17); both duplicate-free.
- `-- -skipToIIS` is added only when Skip intro is on (astra.rs:136-137, 1393-1396); the menu gate errors without a CHANGELOG version or for a version not in VODKA_MENU_VERSIONS (:1215-1218); settings.ini merge keeps unrelated lines and backs up first (pattern darner.rs:332-350).

UI steps (human): Home shows a VODKA card beside ASTRA/POTATO/MAX and selecting it deselects the others; Options shows exe/game/root and the CHANGELOG version; Play with Mod menu off starts vodka.exe, with it on starts vodka-furrvi.exe (astra.rs:1606-1612); saving a setting writes the `LARP_*` env var (visible in the run log/launch record), not a blind settings.ini overwrite; Play while the game runs is refused naming the pid.

### (d) Civic car pack 1:1

Artifact: `FurrVI-dev\market\packs\honda-civic-coupe-94-1.0.fvpack`, sha256 b4d3973d93e3ae8965614e96464e1b883ffcc10835c283131f738788e0cd1c4b, 11272447 bytes (CIVIC-PUBLISH.md:4-7).

```powershell
py -I C:\Users\bxdr\Downloads\GTA\FurrVI-dev\market\ranges\verify_civic.py --self-test      # verify_civic.py:4, 280-282
$packs = Get-ChildItem C:\Users\bxdr\Downloads\GTA\FurrVI-dev\market\packs\*.fvpack | ForEach-Object FullName
py -I C:\Users\bxdr\Downloads\GTA\FurrVI-dev\market\ranges\verify_civic.py levels.rpf `
  C:\Users\bxdr\Downloads\GTA\levels.rpf C:\Users\bxdr\Downloads\GTA\FurrVI-dev\cars\gtr\levels.rpf $packs  # verify_civic.py:3
py -I C:\Users\bxdr\Downloads\GTA\FurrVI-dev\market\ranges\check_civic_pack.py              # paths check_civic_pack.py:12-16
```

Interpretation rule:

- `--self-test` prints SELF-TEST OK (verify_civic.py:276); check_civic_pack prints bad_new=0 bad_old=0 and "overlaps with other packs: 0" (check_civic_pack.py:41, 60).
- The main run prints `pack <id>: N parts, M bytes` per pack (verify_civic.py:293-295) then the counters (:298-303); rc is 0 only when uncovered/bad_new/bad_old/bad_new_sha/overlaps are all 0 (:215-216), so "FAILED" alone is not a Civic failure. Civic passes iff no line names honda-civic-coupe-94 and its bad counters are 0: messages carry the pack id (:196, :199, :202), overlaps name both packs (:141, :151).
- `differing bytes outside every part` (uncovered) is global, not per pack. The recorded baseline is 66,160,100 (coordinating session): pre-existing, never a Civic failure. Known stale packs: dodge-charger-hellcat, mercedes-amg-gt63s; their bad_new/bad_old lines are pre-existing too.
- Re-baseline check: a read-only manifest pass on 2026-12-17 over `ranges\diffs\levels.json` + `packs\*.fvpack` gives 455 uncovered with all 17 levels.rpf packs, Civic at 214 parts / 15,628,381 bytes, and no part overlap between any two packs. If the run prints 66,160,100, record it and reconcile before publishing.
- Launcher side: `car_packs_combine_and_restore` (market.rs:1537) with FURRVI_EXPECT_FILES asserts the combined result is byte-for-byte the dev file (:1637-1645); a stale pack can fail that even when Civic is fine - point FURRVI_PACKS at a folder of current packs and rerun.

## 3. "Prove everything" report format

One row per claim; paste the exact output line, not a summary. FAIL needs the failing assert or message; NOT RUN needs the reason.

| claim | evidence (file:line) | command | output |
| --- | --- | --- | --- |
| a: off stops the automatic check, dialog and build download | TierBuilds.tsx:470-498, 500-533 | `npx vitest run` | `autoUpdate.test.ts ... passed` |
| a: manual check still works when off | TierBuilds.tsx:602-604 | UI step above | screenshot + localStorage `furrvi.autoUpdate="0"` |
| b: local pack lists once, enable/disable/remove works, duplicate/corrupt/overlap refused | market.rs:1006-1051, 801-803, 688-709 | `cargo test --lib import_pack_` | `test result: ok. N passed` |
| c: prefs roundtrip, clamps, card exclusivity | astra.rs:891-900 | `cargo test --lib vodka` | `test result: ok.` |
| c: vodka.exe is a game process, vodka-launcher.exe is not | processes/mod.rs:7 | `cargo test --lib processes` | `test result: ok.` |
| d: Civic pack is clean | CIVIC-PUBLISH.md:6-7 | verify_civic.py above | `parts whose ...: 0` x3 |
| d: Civic spawns in game | CIVIC-PUBLISH.md:104-107 | manual | screenshot/video |

Overall PASS only when every automated row is PASS and every manual row has an artifact attached.

## 4. What cannot be automated (manual evidence required)

- Real game run / Civic spawn: Extra -> Honda Civic Coupe '94 -> Spawn Civic (Futo host); check body, no host kit showing, textures, audio (CIVIC-PUBLISH.md:104-107; LOCAL-IMPORT-VODKA-TESTS.md:83).
- VODKA in-game: vodka.exe starts, F10 settings pages open, shader cache reused, the FurrVI menu loads when the Mod menu is on (LOCAL-IMPORT-VODKA-TESTS.md:84; VODKA-BUILD-INTEGRATION.md:24, 77); attach the run log and a screenshot.
- Kelvaroq in-game: card appears, its settings are visible in Kelvaroq's own UI and vice versa, the FurrVI menu loads (KELVAROQ-BUILD-HANDOFF.md:13-22); not implemented yet (:1-4), so NOT RUN until it is.
- NVAPI/NVPI: Smooth Motion profile read/write and .nip import/export on real hardware (LOCAL-IMPORT-VODKA-TESTS.md:85).
- Supabase entitlement/signed-URL path for marketplace installs (LOCAL-IMPORT-VODKA-TESTS.md:86); a local import must not need it.
- The Tauri command layer (State/AppHandle/background thread) is covered only through its plain fns (LOCAL-IMPORT-VODKA-TESTS.md:87; market.rs:1142-1173).
- Hardware-dependent paths: DLSS frame generation by RTX generation, elevation (LOCAL-IMPORT-VODKA-TESTS.md:88).
