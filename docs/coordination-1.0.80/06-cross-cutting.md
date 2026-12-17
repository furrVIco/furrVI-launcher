# 06 - Cross-cutting tables: VODKA build + local .fvpack source

Read-only survey of `FurrVI-launcher-public`, 2026-12-17. Each row is a table, enum or match that enumerates build keys ("mid"/"high"/"max"/"astra"/"potato") or an item's origin; the "New entry" column is what VODKA or a locally imported pack needs.

There is no market `source` string today: `Installed.kind` is only "game" or "mod" (`src-tauri/src/market.rs:209-210`), so the local source is carried as `local: bool` + `name` on the record and on `Installed` (`FurrVI-dev/market/LOCAL-FVPACK-IMPORT.md:27`).

## Rust backend (src-tauri/src)

| Table / match | Where | New entry | Pinned by |
| --- | --- | --- | --- |
| `Edition` enum, `ALL`, `of/key/label/repo` | `astra.rs:26-62` | Do not add Vodka: give VODKA its own `vodka.rs` like `darner.rs`; if an edition-like enum is copied, its `of` must not default to Astra | `astra.rs:1884-1904` (`of(Some("anything")) == Astra`) |
| `Tier` enum + every exhaustive match | `config/mod.rs:16-22`; `advanced.rs:54-58,100-105`; `config/mod.rs:346-352`; `tierbuild/mod.rs:47-58,71-78,110-116,225-245,735-742`; `launcher/runner.rs:105-106`; `commands/mod.rs:414-419,430-433,531-534,1444-1453,2541-2544`; `processes/mod.rs:19-28`; `presence.rs:35-37` | Do not extend with Vodka (every match would need an arm); VODKA is a card like ASTRA/MAX | `tierbuild/mod.rs:828-1031` |
| `BUILD_EXES` (driver Smooth Motion profile per build) | `nvidia_drs.rs:23` | `("vodka","vodka.exe")`, `[(&str,&str);5]` -> 6 | none; ignored live tests `nvidia_drs.rs:534-569`; consumed at `commands/mod.rs:1241,1299-1302` |
| `EXECUTABLES` (.nip import) | `nip.rs:17` | `("vodka.exe","VODKA")`, 5 -> 6 | `nip.rs:245-281` |
| `GAME_PROCESS_NAMES` | `processes/mod.rs:7` | `"vodka"`, 7 -> 8 | `processes/mod.rs:148-169` |
| `GAME_EXES` (Lossless Scaling profile per exe) | `lossless/mod.rs:14` | `"vodka.exe"`, 3 -> 4 (or record that VODKA gets no LS profile) | none |
| News `SOURCES` | `news.rs:12-18` | `("vodka","VODKA","skuza-oss/vodka")` | `news.rs:161` |
| `is_version_tag` | `news.rs:52-55` | `trim_start_matches("vodka-")`: a `vodka-1.2.3` tag trims to `odka-1.2.3`, not a digit | none |
| `LastStart` | `commands/mod.rs:36-43` | `Vodka` variant + arm in `restart_game` (`commands/mod.rs:626-631`); the process fallback at 605-611 only knows darner.exe | none |
| `log_build` | `commands/mod.rs:763-775` | a `vodka-` -> `"vodka"` arm | consumed at `commands/mod.rs:977` |
| `resolve_log` "others" + `newest_astra_log`/`larp_play_logs` | `commands/mod.rs:724-728,747-761` | a `newest_vodka_log()` entry | none |
| `all_runs` (Run page) | `commands/mod.rs:858-912` (900 MAX, 901-903 `Edition::ALL`, 904-907 custom) | VODKA logs as tier `"vodka"`, label `"VODKA"` | none |
| Shader target table | `commands/mod.rs:1808-1849,1855,1875,1892,1902-1958`; `shaders.rs:225-231,399-427` | a `"vodka"` arm in `shader_target` and `shader_start` | none |
| Save locations | `commands/mod.rs:1456-1471,1473-1477,1700-1742` | `"vodka" => <data dir>` in `save_target` + a `location("vodka","VODKA",...)` entry | none |
| Market mods build key | `darner.rs:487`; `astra.rs:1641`; `market.rs:1340-1351`; `market_mods.rs:770-792` (filter 779-781) | call `prepare_mods(config,"vodka",Some(&title))` from VODKA's launch; a mod's `builds` array must name `"vodka"` | `market_mods.rs:981-1022`; ignored `1095-1125` (loops max/astra/potato at 1117) |
| Presence `status` | `presence.rs:29-42` | a VODKA arm before the `None` -> "GTA VI" fallback | `presence.rs:124-127` |
| Keybinds | `keybinds.rs:58-60,163-168,194-198` | Decide: VODKA has its own bindings.ini, so likely none; `_ => None` at 197 means no remap and no error | `keybinds.rs:347-360` |
| `PathsConfig` + `archived` | `config/mod.rs:530-541,509-510` | optional `vodka_build: Option<String>` for a Locate; `archived` needs no Rust change | `config/mod.rs:835-843` |
| Command registration | `lib.rs:3-36` (modules), `80-93` and on (invoke_handler, market commands 86-93) | `pub mod vodka;`, every `vodka_*` command, `market::market_import_file` | none (an unlisted command is a runtime "not found") |
| Self-update | `selfupdate.rs:18` | none: `REPO` is the launcher's own repo, also used by `news.rs:13` | n/a |
| Launch record tier | `launches.rs:16-30,177-185` | no table: pass `"vodka"`/`"VODKA"` to `LaunchRecord::of_command`, consistent with the log tier | `launches.rs:261-269` |
| Frame-line parsers | `monitoring/mod.rs:12-17,230-234`; `report/mod.rs:268-271` | none if VODKA logs `larp_gpu::host`; add `vodka_gpu::host` if the log target is renamed | none |
| `LarpBuild.vodka` (VODKA as a custom build) | `astra.rs:1181-1190,1204-1254,1365-1372,1488-1489,1606-1612`; `commands/mod.rs:2187-2196`; `custom/mod.rs:315-338,460-473,514-518` | keep for imported folders; the VODKA card must launch through its own module, not `astra::launch`; `VODKA_MENU_VERSIONS` (`astra.rs:1206`) is still the menu-build table | `custom/mod.rs:877-903` |

## Frontend (src)

| Table / union / map | Where | New entry | Pinned by |
| --- | --- | --- | --- |
| `TierSwitch` `BuildPick` + `TIERS` | `components/layout/TierSwitch.tsx:7,9-14,36` | `"vodka"` in the union and in `TIERS` (the array is separate from the type) | TS only checks union uses |
| Archive `BuildKey` + `LABEL` | `components/launcher/Archive.tsx:9-10,28,49-50` (call sites `Darner.tsx:473`, `Astra.tsx:603`) | `vodka` in both | none |
| Astra `Edition`/`EDITIONS`/`stores` | `components/launcher/Astra.tsx:70-86,200,314-318,749` | Do not extend if VODKA gets its own component/store; fix 749's non-potato => astra fallback | `src/lib/mpPlay.test.ts:24-35` |
| Home running + exclusive selection | `pages/Home.tsx:90-93,122-136,167-170` | `vodkaRunning`, `vodkaSelected`, `pickVodka`; the `["max","astra"]` list at 132 and the swap at 127-131 hard-code two cards | none |
| Graphics build pick | `pages/Graphics.tsx:44-49,87,101-102,106,120-121` | a `"vodka"` branch before the cast at 106 | none |
| Smooth Motion rows | `components/launcher/SmoothMotionPreset.tsx:12-17,46,227` | `["vodka.exe","VODKA","vodka"]` + `"vodka"` in `SmoothMotionOneClick`'s type | none |
| Multiplayer build list | `lib/mpPlay.ts:22,32-41,44-54,60-109`; `pages/Multiplayer.tsx:175-192,267-275` | a vodka option and launch branch | `lib/mpPlay.test.ts:46-71` (53 asserts potato absent) |
| Runs tone map + tier union | `pages/Runs.tsx:14`; `types/api.ts:884` | `vodka: "cyan"` and `"vodka"` in `RunInfo["tier"]` | TS `Record` is exhaustive |
| Shader labels/filters | `components/layout/ShaderActivity.tsx:72`; `components/tools/ShaderPrecompile.tsx:81,93-96,110` | a vodka label; decide its filter and special cases | none |
| Build cards | `components/launcher/TierBuilds.tsx:383-387` | a vodka row if VODKA is downloaded like a build | none |
| `BUILD_NAMES` | `components/mods/MarketMods.tsx:20,266,324` | `vodka: "VODKA"` (else the raw key shows) | none |
| `themedArt` card union | `lib/themes.ts:80,85-86` | extend only if VODKA gets theme art | none |
| Demo/seed data | `stores/squad.ts:399`; `services/preview.ts:244`; `pages/MultiplayerSquad.tsx:42,437`; `components/multiplayer/ServersView.tsx:352-353` | cosmetic ids only | none |

## Local market source

| Table / struct / match | Where | New entry | Pinned by |
| --- | --- | --- | --- |
| `Record` (market-installed.json) | `market.rs:171-183` | `#[serde(default)] local: BTreeMap<String, LocalPack>` (`sha256`, display `name`) | old records must still parse (`market.rs:227-229`) |
| `Installed` (sent to the Mods page) | `market.rs:201-213` | `local: bool`, `name: Option<String>`; `kind` stays "game"/"mod" | none |
| `market_installed` | `market.rs:1202-1221` | a branch for `r.local` (items, off, mods) setting `local`/`name` | none |
| `market_remove` | `market.rs:1225-1249` (early return 1230-1235) | remove `r.local[item]` + delete the pack when no other id uses its sha | `market.rs:1537` |
| `market_set_enabled` | `market.rs:1255-1292` (1273-1274) | a local off item reinstalls from the stored pack and returns `"installing"` | none |
| Marketplace `install` | `market.rs:1006-1051` (record write 1034-1048) | refuse an id held in `r.local` | `market.rs:1730` |
| Pack store location | `market.rs:947-993` (`remove_dir_all` at 992); `market_mods.rs:431-437` | keep packs in `market\packs\<sha>.fvpack`, not `market\<id>`, or Off/Remove deletes them | none |
| Job plumbing | `market.rs:1143-1174`; `lib.rs:86-93` | factor `start_job`; add and register `market_import_file` | none |
| TS `Installed` inline type + `loadInstalled` | `stores/marketplace.ts:265-284` | `local?: boolean; name?: string` + local/name maps | none |
| `countDownloads` | `stores/marketplace.ts:62-73,279` | skip local ids | none |
| `setEnabled` | `stores/marketplace.ts:420-436` (428-430) | handle `"installing"` | none |
| `useMarketCards` return | `components/mods/MarketMods.tsx:142-164` | union `{kind:"market",item} | {kind:"local",id,name,version,isMod}` | none |
| Market row components | `components/mods/MarketMods.tsx:186-218,221-250,253-310,312-380` | take `{id,isMod}` or the union; Update only for market rows | none |
| `ModMenu` accesses | `pages/ModMenu.tsx:102-108,203,213-227` | discriminate the union | none |

## Silent failure

- `Edition::of` maps anything but "potato" to ASTRA (`astra.rs:37-39`, pinned by `astra.rs:1888`): a "vodka" key reaching ASTRA's shader branch (`commands/mod.rs:1892-1900`) or saves runs ASTRA/POTATO with no error. TS mirrors it at `components/launcher/Astra.tsx:749`.
- Unknown shader keys fall to the custom arm: `commands/mod.rs:1829-1833` and `1944-1958` treat "vodka" as `custom:` with an empty id, so it errors "Unknown custom build" or starts an empty-id build.
- `log_build` returns None for a `vodka-` log (`commands/mod.rs:763-775`), so `commands/mod.rs:977` reads the MID/HIGH Graphics switch; `resolve_log` (724-728) ranks only MAX/ASTRA/POTATO logs; and a report matches a launch record by tier alone (`report/mod.rs:348` -> `launches.rs:177-185`), so a VODKA report can attach an ASTRA record from the same 20 minutes.
- Missing from `GAME_PROCESS_NAMES` (`processes/mod.rs:7`): `is_game_name` says false (30-33), so the "game running" locks (`market.rs:350-352,1226,1279`) stay open, Close game cannot see it, a second copy is allowed, and Discord presence shows "GTA VI" (`presence.rs:35-40`).
- `nip.rs` files unknown exes as `foreign` (`nip.rs:170-176`, asserted at 266-270): a vodka.exe profile is never applied to VODKA unless the player aims it by hand.
- News tags trim only `astra-`/`potato-` before the digit test (`news.rs:52-55`): a `vodka-1.2.3` tag is dropped and VODKA news never appears.
- `archived` accepts any string (`config/mod.rs:509-510`) but the restore bubble filters unknown keys (`Archive.tsx:49-50`): archiving VODKA without extending `BuildKey` hides the card with no way back in the UI.
- `Graphics.tsx:106` casts the pick to `Tier | "custom"`: a "vodka" pick opens `GraphicsSection` with an unknown key, which falls back to MID's defaults (120) and writes a phantom `graphics.vodka` entry (87, 121).
- A record that fails to deserialize becomes `Record::default()` silently (`market.rs:227-229`): every field added to `Record`/`InstalledItem`/`LocalPack` needs `#[serde(default)]` or one bad field forgets every install.
- `market_set_enabled` returns "download" for an off item (`market.rs:1273-1274`): for a local pack TS calls the Marketplace `install`, which returns early when the account doesn't own the id (`stores/marketplace.ts:285-287`), and the switch flips back after reload (420-435) with no error.
- `market_remove`'s mod/off early return (`market.rs:1230-1235`) skips local bookkeeping: the pack file leaks and a re-import of the same id with another sha is refused (`FurrVI-dev/market/LOCAL-FVPACK-IMPORT.md:62`).
- `countDownloads` counts every installed id through Supabase (`stores/marketplace.ts:62-73,279`), so a local import is counted as a Marketplace download; and `useMarketCards` emits catalog items only (`MarketMods.tsx:142-164`), so a local pack is installed but invisible, with no error.
