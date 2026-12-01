# FurrVI Launcher

Windows desktop launcher for the FurrVI MID and HIGH tiers and the FurrVI trainer.
Tauri 2 + React 19 + TypeScript + Vite + Tailwind 4 (Rust backend).

The launcher **calls the existing tier scripts** (it never edits them at run time). It never touches
the frozen MID executable, `cool_fox-release\backups\*` or `FurrVI\dist`.

| Tier | Script it runs | What FurrVI checks first |
|---|---|---|
| MID | `cool_fox-release\strong3\Launch-Impressed-3436-SM-Frozen-1F30.ps1` | Frozen exe SHA-256 = the full hash the script pins in `$expect`; seed saves; Sync-Trainer, Viper, SHVI core; no game running; package matches the script's `$gameDir` |
| HIGH | `victory-dev-v2\Launch-TrustNo1-1080p-SM-Trainer.ps1` | RTX GPU; host is `…\target\release\victory-fox-strong3-rt.exe` (Smooth Motion name); host args still `play <viper> --series-s --dlss quality --no-framegen-ready`; Streamline, run profile/data, Viper, paths.ps1, Sync-Trainer; no game running |

## Commands

```powershell
npm install
npm run dev            # UI only in a browser, on clearly labelled preview data (nothing launches)
npx tauri dev          # the desktop app against the real backend
npm test               # frontend unit tests (vitest)
cd src-tauri; cargo test   # backend unit + dry-run launch tests
npx tauri build        # release exe + NSIS installer (src-tauri\target\release\bundle\nsis)
```

Build the Windows 10 installer with the same Microsoft Agility SDK version as HIGH for Windows 10.

```powershell
./scripts/prepare-win10-agility.ps1
npx tauri build --features win10 --config src-tauri/tauri.win10.conf.json
```

Name the installer `FurrVI-Win10_<version>_x64-setup.exe`. The installer puts the x64 runtime and license beside the launcher. Hardware and Setup use that runtime to check Shader Model for HIGH. Development builds without the DLL report the Windows runtime.

Settings live in `%APPDATA%\com.furrvi.launcher\config.json` (versioned, `version: 1`).
FurrVI's own launch captures go to `%APPDATA%\com.furrvi.launcher\logs\<tier>-<stamp>.log`.

## Layout

```text
src/                      React UI
  pages/                  Splash, Onboarding (6 steps), Home, Graphics, Hardware, ModMenu, Tools, Settings
  components/ui           design system: Button, Panel, Badge, Switch, Slider, Select, Segmented, Tooltip, Dialog, Toaster, states
  components/layout       title bar (custom chrome), sidebar, brand/backdrop
  components/launcher     tier cards, PLAY / close / restart flows, live performance readout
  components/settings     SettingRow + ApplyBadge (what the launcher really applies)
  stores/app.ts           zustand store; debounced config saves
  services/api.ts         typed Tauri invoke wrappers (preview.ts = browser-only preview data)
  types/api.ts            mirrors the Rust types
  lib/                    graphics gating rules, defaults, trainer feature list, formatting (+ tests)
src-tauri/src/
  config/                 versioned config, migration, atomic save, corrupt-file recovery
  hardware/               DXGI + D3D12 (SM, mesh shaders, ReBAR via GPU upload heaps), CPUID, topology (CCDs from L3), memory; rules.rs = tier/tuning rules
  launcher/               probe.rs (reads a script's params/env/paths, never runs it), mid.rs / high.rs adapters, runner.rs (spawn + capture), facts.rs (SHA-256, binary marker scans)
  trainer/                status, viper.toml menu key, Sync-Trainer.ps1 runner
  processes/              Victory process list / confirmed terminate
  monitoring/             ANSI strip, `victory_gpu::host` FPS parser, incremental tail, latest run
  commands/               Tauri command surface
resources/                manifest.json (version + components, ready for a future updater), version.txt, logo.svg
docs/                     PROPOSED-SCRIPT-PARAMS.md (not applied)
```

## What reaches the game

Badges in Graphics, Hardware and Mod Menu say what happens to each setting, computed by the
backend from the script text:

- **Applied** — passed to the script as a parameter it reads. Since 2026-11-28 the tier scripts take
  optional parameters for resolution, DLSS mode and texture memory (HIGH), and the whole MID tuning
  block plus frames in flight and OSD; see `docs/PROPOSED-SCRIPT-PARAMS.md` (now applied; originals
  kept as `*.bak-before-furrvi-params`). Defaults equal the old hard-coded values.
- **No effect on this build** — MID `-BakeSources` / `-HideFurrVI` are only read in its candidate branches.
- **Set by launcher** — the script fixes it (console profile, frame generation, HIGH lighting).
- **Not supported** — no input anywhere (ray tracing, MID resolution/upscaler, OSD on HIGH).
- **NVIDIA driver** — Smooth Motion is the driver profile matched by `victory-fox-strong3-rt.exe`.

The MID frozen build is verified against the full SHA-256 the script pins in `$expect`.

## Trainer

- Staging reuses `FurrVI\Sync-Trainer.ps1 -GameDir <package>` (explicit, confirmed action).
- Menu key: package `viper.toml` `[keys] menu` (read by Viper at game start). The first change keeps
  `viper.toml.furrvi-backup`; setting the key back restores the file byte for byte.
- **No off switch:** MID runs Sync-FurrVITrainer on every launch and HIGH refuses to start without
  the FurrVI markers in the `.viper`. Restoring a `.viper` backup would be undone by the next launch,
  so the toggle is shown as always on with that explanation.

## Downloads, updates and admin (2026-11-29)

- MID and HIGH download from the latest GitHub release of `furrVIco/furrVI-mid` / `furrVIco/furrVI-high` into `<builds folder>\mid|high`. PLAY shows **Download** until a tier has a build, Settings → Updates checks and installs newer releases, and each card's ⋯ menu opens the build folder or deletes a downloaded build. The release format and the `Launch-FurrVI.ps1` contract are in `docs/BUILD-RELEASES.md`. A PC with the original MID/HIGH scripts keeps playing them ("local").
- The launcher carries the FurrVI menu and emote pack (bundled from `FurrVI\dist`, resources `furrvi\...`) and stages both into the game folder before a downloaded build starts.
- Release builds run as administrator (`src-tauri/app.manifest`, applied in `build.rs` for the release profile only, so `tauri dev` and `cargo test` still run unelevated).

## Safety

Administrator rights are requested by the released app (see above). No secrets stored. The game is never killed without a confirmation dialog, and the
backend refuses close/restart/stage calls that lack the confirmation flag. One game at a time: PLAY
is refused while any `victory-fox-strong3-rt` / `victory-trustno1-nvidia` process or a FurrVI-started
launcher is running.
