# Adding KELVAROQ as a FurrVI launcher build - implementation handoff

Status: research handoff, written 2026-12-17 from a static read of `FurrVI-launcher-public`
and the local Kelvaroq 0.3.1-test.46 package. Nothing here has been implemented or tested.

## 1. Goal and definition of done

Add a third standalone build ("KELVAROQ", beside ASTRA/POTATO and MAX) to the FurrVI launcher,
and port Kelvaroq's own launcher settings UI (screenshot: Profile presets Quality / Performance /
PS5 Pro; pages Picture, Upscaling & frame generation, Ray tracing, Game quality, Performance panel,
Controls & keys, Language, Sound, About) into the FurrVI launcher.

Done when, for a user with a Kelvaroq package installed:
1. A KELVAROQ card appears on Home with Play, Options (exe, game exe, cache), version and an
   install/update button.
2. Play starts the game through Kelvaroq (same `game_scarlett_master.exe` title FurrVI uses).
3. The Graphics page shows Kelvaroq's settings grouped like its own UI, with the same
   preset chips, a "Custom - N settings differ" indicator, and Reset to defaults.
4. Values written by FurrVI are visible in Kelvaroq's own UI (and vice versa).
5. The FurrVI menu still loads in game (or the card clearly says it cannot under this build).
6. Every launch is recorded in `launches\` and the NVIDIA profile page does not fight
   Kelvaroq's own driver profile.

## 2. Verified facts

### 2.1 FurrVI launcher integration points (all file:line checked)

- Tauri 2 app: Rust backend `src-tauri\src`, React UI `src\`.
- MID/HIGH tiers: `Tier { Mid, High }` (`config\mod.rs:16-22`); `launcher\mid.rs` and
  `high.rs` build a `LaunchPlan`; `launcher\runner.rs:98-152` spawns the tier's PowerShell
  script and captures its output. "The scripts keep all performance logic; the adapters
  validate, pass only what a script accepts, and report what each setting does"
  (`launcher\mod.rs:1-3`).
- ASTRA/POTATO: `astra.rs`; `Edition { Astra, Potato }` (`astra.rs:25-58`); launch =
  `larp.exe run <game exe> --execute --console <console>` with `LARP_*` env
  (`astra.rs:1-3`); pre-compile adds `LARP_PRECOMPILE=1` (`astra.rs:5-7`); build comes from
  `furrVIco/furrVI-astra` into `<builds folder>\astra` else `%LOCALAPPDATA%\FurrVI\astra`
  (`astra.rs:9-10,243-258`).
- MAX: `darner.rs`; started like `$env:DARNER_CACHE_DIR=<cache>; darner.exe play <game exe>`
  (`darner.rs:1-8`); settings go into `%LOCALAPPDATA%\darner\darner-settings.txt`
  (backed up first) when override is on (`darner.rs:30-33`); `darner_launch`
  (`darner.rs:406-593`) checks running game / shader jobs, stages the FurrVI menu through
  `tierbuild`+`trainer`, mirrors multiplayer files, prepares marketplace mods for build
  `"max"` (`darner.rs:485-486`), then spawns.
- Build-to-exe tables: `nvidia_drs.rs:22-23` (`max`→`darner.exe`, `astra`→`larp.exe`,
  `mid/high/custom`→`furrvi-*.exe`), `nip.rs:17`.
- Marketplace staging by build: `market_mods.rs:770+` ("max", "astra", "potato").
- Launch records: `launches.rs:3,58` (`launches\<time>-<tier>.json`).
- Release feeds: `news.rs:15-16` per product repo; `report\mod.rs:25` tier names
  ("mid", "high", "max", "astra", "custom").
- Log monitoring: `monitoring\mod.rs:231-258` (MAX reads Darner/Streamline logs, ASTRA
  reads larp host lines).
- Command registration: `lib.rs:99-115` (`astra_*`, `darner_*`).

### 2.2 Kelvaroq package and profile (this PC)

- Package: `C:\Users\bxdr\Downloads\GTA\Kelvaroq-0.3.1-test.46` (extracted from
  `Kelvaroq-0.3.1-test.46-src.zip`), version **0.3.1-test.46**, engine build
  **6d8f978e3dd8** - it matches `gamesKey "0.3.1-test.46|6d8f978e3dd8|32.0.16.1656|ec7aa2..."` and
  `shaderBuild "6d8f978e3dd8cd13..."` in `%APPDATA%\Kelvaroq\settings`.
- `bin\`: `Kelvaroq.exe` (launcher host), `kelvaroq-desktop.exe` (window),
  `kelvaroq-engine.exe` (engine), `kelvaroq-cli.exe` (script/agent interface),
  `kelvaroq-nvprofile.exe`, `kelvaroq_pq.dll`, `kelvaroq_simd.dll`, docs in `bin\docs\`.
- Data home `%APPDATA%\Kelvaroq`: `settings` (JSON), `graphics.json` (global),
  `games\<id>\graphics.json` + `capabilities.json`, `profiles\default\<id>.json`,
  `presets\<name>.json`, `hardware.json`, logs (`engine.log`, `session.log`,
  `launcher.log`, `engine-prepare.log`, ...), `session.lock`.
- Cache/data: `%LOCALAPPDATA%\Kelvaroq\{cache,data}`.
- Target executable: `game_scarlett_master.exe` (same title as FurrVI; registered in the
  library at `C:\Users\bxdr\Downloads\GTA\game_scarlett_master.exe` on this PC).
- CLI: `kelvaroq-cli settings --json` gives the catalogue - **101 settings**: graphics
  scope (resolution, frame_rate, upscaler, upscaler_mode, render_scale, upscaler_sharpening,
  frame_generation, frame_generator, reflex, texture_detail, draw_distance, crowd_density,
  traffic_density) and title scope (the game's own settings: taa, motion_blur,
  motion_blur_limit, motion_blur_scale, gamma, sync_interval, desired_fps, all quality keys,
  rt_* keys, shadow/water/tex-lod keys, vrs_enabled, manual_mip_bias, map_msaa,
  timecycle_quality, ...). Catalogue docs: `bin\docs\settings.md` (e.g. `process_priority`
  `normal|above_normal`, live, l.84).
- Kelvaroq applies its own NVIDIA profile to the game exe (recorded in settings:
  `nvProfileApplied "game_scarlett_master.exe|0x001ABC0F = 0x80000000;0x00AC8497 = 0x00002800"`).

### 2.3 On-disk formats (as observed)

`settings` (one-line JSON, `schema_version:2`): `language`, `executable`, `cache`, `data`,
`monitor`, `preload`, `recent`, `days`, `theme`, `startPage`, `whilePlaying`, `console`,
`goal`, `channel`, `sort`, `sessionLog`, `library[]` (per game: `path`, `title`, `added`,
`lastPlayed`, `playSeconds`, `shaders`, `pipelines`, `console`, `profile`, `gamesKey`,
`shaderBuild`, `prepared`, `prepLast{...}`, ...), `profiles[]`, `profile`, `nvProfile`,
`nvProfileApplied`, `driverCache*`, `scriptHooks[]`.

`graphics.json` (global and per game, `format:"kelvaroq-graphics", version:1`):
`frame_rate_cap`, `quality`, `upscaler`, `dlss_mode`, `render_scale`, `frame_generation`,
`reflex`, `ray_tracing_mode`, `skip_intro`, `console_request`, `language`,
`shadows/ray_tracing/reflections/volumetrics/ambient_occlusion` ("console" = follow the
console preset), `title_settings{}` (e.g. `{"resolution":"3840x2160","motion_blur":"on"}`),
`updated_by`, `updated_at`, `recommended{}` (the launcher's own recommendation,
`tier:"high"` here), `texture_detail`, `display{mode}`, `sharpen`, `sharpen_dlss`,
`dlss_sharpener`, `dlss_preset`, `frame_generation_multiplier`, ...

Preset (`%APPDATA%\Kelvaroq\presets\<name>.json`): `format:"kelvaroq-preset", version:1`,
`name`, `graphics_version`, `saved_at`, `settings{...}` - "every setting of the game except the
controls and the performance panel" (`bin\docs\settings.md:32`).

`hardware.json`: GPUs (name, vendor/device ids, vram, budget, driver, fl12, sm66, mesh,
bindless, dxr...), physical/logical cores, RAM, Windows Build/Release.

## 3. Implementation plan

### 3.1 New backend module `src-tauri\src\kelvaroq.rs`

Model it on `darner.rs`:

- `Prefs` (serde, `kelvaroq.json` beside `darner.json`/config): `exe` (Kelvaroq.exe),
  `game_exe` (empty = package folder's), `cache_dir` (empty = `%LOCALAPPDATA%\Kelvaroq\cache`),
  `selected`, `override_settings`, `profile_values: BTreeMap<String,String>` (the ported UI's
  values), `preset: String` (Quality/Performance/PS5 Pro/Custom), `fg_cap`.
- `found(cfg)` / `kelvaroq_dir(cfg)`: `<builds folder>\kelvaroq` else
  `%LOCALAPPDATA%\FurrVI\kelvaroq` else a user-set folder (`tierbuild\mod.rs:65-105` is the
  pattern for build folders).
- `load/store`, `resolved`, `apply(&Prefs)`: write the settings into
  `%APPDATA%\Kelvaroq\games\<id>\graphics.json` and `graphics.json` (backup first, merge by key,
  keep unknown keys and refresh `updated_at`/`updated_by`), or into the `settings` JSON for
  launcher-level keys. Never write while Kelvaroq is running unless the key is live-safe
  (catalogue says when each applies).
- Commands (register in `lib.rs`, next to `darner_*` at l.111-115): `kelvaroq_get`,
  `kelvaroq_save`, `kelvaroq_launch`, `kelvaroq_install` (package download/local import),
  `kelvaroq_settings` (catalogue passthrough), `kelvaroq_presets` (list/read/write
  `presets\*.json`).

### 3.2 Launch path (three options)

| Option | How | Pros / cons |
| --- | --- | --- |
| A. GUI (recommended first) | `Kelvaroq.exe` with the game selected | Matches the player's normal flow, all Kelvaroq features; the window stays open |
| B. CLI launch | `kelvaroq-cli launch <game> --json` (waits for the game's end) | Scriptable, records exit code; needs the game prepared and launched once past its welcome screens; may need agent consent when run as an agent |
| C. Engine direct | `kelvaroq-engine.exe` | Not documented as a public entry point; brittle |

Do A for Play, and use the CLI for read-only queries (`status`, `config`, `results`) and for
warm-up (`kelvaroq-cli warmup <game>` in Tools). Mirror the checks of `darner_launch`
(`darner.rs:407-424`): refuse while a game runs or a shader job is running, record
`LastStart::Kelvaroq` in `commands::LastStart` (`darner.rs:414`), write `launches\...json`.

### 3.3 Settings port (the screenshot)

Storage split, verified against the files:
- **Graphics scope** -> `graphics.json` top-level (per game: `games\<id>\graphics.json`).
- **Title scope** -> `title_settings{}` of the same file (the game's own settings).
- **Launcher-level** (priority/cores, monitor, preload, theme, language, sound) ->
  `settings` or the process at launch.

Mapping of the visible controls (only where the catalogue or docs confirm the key;
otherwise marked open):

| Screenshot control | Kelvaroq key | Where | When |
| --- | --- | --- | --- |
| Temporal anti-aliasing (Default/0/1/2x) | `taa` | title setting | next renderer reset |
| Motion blur (Default/Off/On) | `motion_blur` (+ `motion_blur_limit`, `motion_blur_scale`) | title setting | next renderer reset |
| Gamma slider | `gamma` | title setting | next launch |
| All DLC | in-game menu setting (`f10-quality.md:44-45`), not in the CLI catalogue | open question | next launch |
| Game priority Normal/Above normal | `process_priority` (`settings.md:84`) | runtime | live |
| Processor cores Fastest/Console/Free | not in the catalogue; thread management is the engine's (`threadsAllowed/threadsStarted` in `prepLast`) | open question | - |
| Efficient cores Shades / Shades and loading / Off | not in the catalogue | open question | - |
| Upscaler / mode / render scale / sharpening | `upscaler`, `upscaler_mode`, `render_scale`, `upscaler_sharpening` | graphics scope | next launch |
| Frame generation / generator / Reflex | `frame_generation`, `frame_generator`, `reflex` | graphics scope | next launch |
| Resolution / frame rate cap | `resolution`, `frame_rate` | graphics scope | next launch |
| Texture detail, draw distance, crowd, traffic | `texture_detail`, `draw_distance`, `crowd_density`, `traffic_density` | graphics scope | next launch |
| Ray tracing mode and rt_* rows | `ray_tracing_mode`, `rt_*` | graphics/title | next launch |
| Quality preset chips (Quality/Performance/PS5 Pro) | likely the launcher's own presets (`quality` in graphics.json is `balanced`; `goal` in settings is null) | open question | - |

How to close each open question (cheap and decisive): with Kelvaroq closed, snapshot
`settings`, `graphics.json` and `games\<id>\graphics.json`; open the Kelvaroq UI; change
exactly one control; close; diff the three files. Repeat per control. Record the result in
this handoff before implementing.

UI port: keep Kelvaroq's grouping and vocabulary (Picture / Upscaling & frame generation /
Ray tracing / Game quality / Performance panel / Controls & keys / Language / Sound / About),
the preset chips with a "Custom - N settings differ from <preset>" line and "Back to
<preset>", and "Changed settings: N / Reset to defaults" - users will already know these.
Frontend touch points: `src\pages\Graphics.tsx` (new section or tab), a Home card like the
ASTRA/MAX cards, `src\types\api.ts` + a store (`src\stores\app.ts`), Settings for the build
folder.

### 3.4 Cross-cutting registrations

- `nvidia_drs.rs:22-23`: add `("kelvaroq", "kelvaroq-engine.exe")` (the exe the driver
  profile should target) - but see the conflict note: Kelvaroq writes its own DRS profile for
  `game_scarlett_master.exe`; keep the two on different exes and mention it in the UI.
- `nip.rs:17`: `("kelvaroq-engine.exe", "KELVAROQ")`.
- `market_mods.rs`: build key `"kelvaroq"` - only mods that Kelvaroq can load. **Open
  question: does Kelvaroq load VIper mods / ScriptHookVI?** The package carries ScriptHookVI
  licenses, and `bin\docs\mods.md` + `script-hooks.md` describe its mod system; read those
  first. If it does not load VIper mods, the FurrVI menu cannot draw under it - say so on the
  card before any settings work.
- `launches.rs`: record kind `"kelvaroq"`.
- `news.rs:15-16`: add a feed only if there is a public Kelvaroq release repo (none found in
  the package; the README points to a GitHub release page of the packager). Open question.
- `monitoring\mod.rs`: parse `%APPDATA%\Kelvaroq\engine.log` / `session.log` (tracing lines,
  e.g. `2026-12-17T04:40:32 INFO kelvaroq_gpu::pipeline::shader_replace: ...`). Find the fps /
  frame-time line format in `bin\docs\benchmark.md` and the `results` JSON before writing a
  parser.
- `report\mod.rs:25`: add `"kelvaroq"` to the tier names.
- `tierbuild\mod.rs`: no archive patching needed for Kelvaroq itself; only the FurrVI menu
  staging if 3.4's mod question resolves positively.
- `shaders.rs`: map warm-up to `kelvaroq-cli warmup <game>` (Tools entry, key `kelvaroq`).

### 3.5 Downloads / updates

No update URL was found in the package docs (the CLI explicitly starts no update). If a
public Kelvaroq release host exists, mirror `darner.rs:144-253` (`latest_release`, install
into the build folder, job state for the UI). Otherwise the card accepts a local folder/zip
(the extracted package), which covers today's situation.

## 4. Phasing

1. **Card + launch (no settings)**: `kelvaroq.rs` prefs, discovery, Play via GUI, launch record, running-game guard. ~1 day.
2. **Settings read/write + UI port**: mapping table closed by diffing, merge-writer with backups, Graphics section. ~2-3 days.
3. **Tools/warm-up, monitoring, report parsing, NVIDIA exe entry**. ~1 day.
4. **Presets import/export, install/update, marketplace staging** (only after the mod question). ~1-2 days.

## 5. Risks and open questions

1. **FurrVI menu under Kelvaroq** - does Kelvaroq load VIper DLLs? Blocks item 5 of the definition of done. Check `bin\docs\mods.md`, `script-hooks.md` and its `mods` folder.
2. **Settings ownership/races** - Kelvaroq's own UI writes the same files with `updated_at`; FurrVI must write only when it is closed (or live-safe keys), with a backup, and re-read after writing.
3. **Live vs next-launch semantics** per key - the catalogue says when each applies (`settings --json`), keep that in the UI notes.
4. **Schema drift** - `graphics.json` has `version:1`; `settings` `schema_version:2`. Version-check before writing, keep unknown keys.
5. **NVIDIA profile conflict** - Kelvaroq applies its own DRS profile to the game exe; FurrVI targets engine exes. Do not apply the same exe twice.
3. **Sandbox/agent writes** - on this PC, agent-run processes may not write `%APPDATA%` (verified in this session for another third-party exe); when a dev agent tests, launch the real app from the user's own desktop context, or point the app at a writable profile dir.
6. **Third-party and proprietary** - Kelvaroq is a third-party console-compat runtime; integrating it is only process launching plus settings files. No code reuse, no redistribution of its binaries without checking its license.

## 6. Verification checklist

- Unit: `Prefs` roundtrip; settings merge keeps unknown keys and bumps `updated_at`; title_settings merge; preset diff count; process priority mapping (`normal`/`above_normal`).
- Manual: install the package; register the game in Kelvaroq; launch through FurrVI; change TAA in FurrVI and see `1` or `2x` in Kelvaroq's own UI after restart; change a key in Kelvaroq and see it in FurrVI after "Refresh"; uninstall path leaves the package intact.
- Regression: launch with Kelvaroq closed/running, with a game already running (must refuse), with the package missing (clear error like `darner.rs:418-423`).
