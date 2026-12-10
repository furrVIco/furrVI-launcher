# Publishing the MID and HIGH builds (for the launcher's Download / Update)

The launcher downloads each tier from the **latest GitHub release** of its repository:

| Tier | Repository |
|---|---|
| MID | https://github.com/furrVIco/furrVI-mid |
| HIGH | https://github.com/furrVIco/furrVI-high |

The repositories must be **public**. A private repository answers "not found" to everyone else, and the
launcher shows "No release is published … (or the repository is private)".

## What a release must hold

1. A GitHub **Release** (not just a tag) marked as the latest.
2. One **`.zip` asset** with the ready-to-run build. If a release has several zips, the launcher picks the one
   whose name contains `mid` / `high`, else the first. GitHub allows up to 2 GB per asset.
3. **`Launch-FurrVI.ps1`** at the zip's top level, or inside a single top folder (`FurrVI-HIGH\Launch-FurrVI.ps1`
   works). A zip without it is refused, and any build already installed stays in place.

The release tag (e.g. `v1.1.0`) is the version the launcher shows. A new release with a new tag shows as
"Update available" in Settings → Updates.

## How the launcher starts a build

```powershell
powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "<builds>\<tier>\Launch-FurrVI.ps1" `
    -GameDir "<the player's game folder>" -BuildDir "<builds>\<tier>"
```

- `-GameDir` is the folder with `game_scarlett_master.exe` and `anim.rpf` (chosen in setup).
- `-BuildDir` is the build's own folder.
- The script's console output is captured to the launcher's logs. The launcher waits for the game
  process it starts (the host exe must keep the name `victory-fox-strong3-rt.exe`, which the NVIDIA Smooth
  Motion profile and the launcher's process list match).
- The script should accept both parameters (`param([string]$GameDir, [string]$BuildDir)`). Other
  parameters can be added later with defaults, so an older launcher still starts a newer build.

Before running the script, the launcher has already put into `-GameDir`:

- the FurrVI menu: `mods\viper_trainer.dll`, `shvi\shvi_core.dll`, `shvi\plugins\trainer.asi` (when the
  trainer is on in the launcher);
- the FurrVI emotes in `anim.rpf`. These are checked byte for byte, so only an untouched original game
  build gets them, and only once.

The build's script does the rest: the Viper patch of the game exe (the build ships `viper.exe`), its host
exe, ScriptHookVI loading, saves and settings.

## Where builds go on the player's PC

`<builds folder>\mid` and `<builds folder>\high` (the builds folder is chosen in setup; custom builds use
`<builds folder>\custom`). The launcher writes `furrvi-build.json` (repo, tag, asset, time) into the build
it installed. "Delete" in a card's ⋯ menu removes only that folder; game files and saves stay.

## Setups and Locate (2026-11-29)

Each tier also has a standalone setup, `FurrVI-MID-<version>-setup.exe` and `FurrVI-HIGH-<version>-setup.exe`, built
from `FurrVI\release\setup\FurrVI-Build.nsi`. It installs the build into a folder the user picks (no admin;
default `%LOCALAPPDATA%\FurrVI\builds\<tier>`), writes `furrvi-build.json` (its version), and records the folder in
`HKCU\Software\FurrVI\Builds` (value `mid` / `high`). It also adds an uninstaller, which removes the build and that
value; saves in `%LOCALAPPDATA%\FurrVI\<tier>` stay.

The launcher looks for a tier's build in this order:

1. the folder the user located (⋯ → **Locate…** on the card; saved as `paths.midBuild` / `paths.highBuild`);
2. `<builds folder>\<tier>`;
3. the folder a setup registered.

Locate checks the folder before taking it:

- it needs `Launch-FurrVI.ps1` and `bin\furrvi-<tier>.exe`;
- MID's exe must match the frozen build's SHA-256;
- HIGH needs `bin\streamline\sl.interposer.dll`;
- a folder holding only `furrVI-<tier>\` is stepped into.

Updates install into the build's current folder.

## Advanced settings: `-SettingsFile` (2026-11-29, builds v1.0.2+)

The Graphics page's **Game and host settings** panel stores only what the player changed, per tier
(`advanced.mid` / `advanced.high` in the launcher config). At launch the launcher writes
`<config>\furrvi-settings-<tier>.json`:

```json
{ "game": { "lodScale": "1.200000", "motionBlur": "false" },
  "env":  { "VICTORY_FAST_CORES": "3", "VICTORY_WATER_LIGHT": "" } }
```

It then adds `-SettingsFile <that file>`. It does this only when the build's `Launch-FurrVI.ps1` mentions `$SettingsFile`,
so an older build still starts; the panel then says to update it.

The scripts load `extras\FurrVI-Settings.ps1`. It checks names and values again and drops the forbidden switches:

- `game` → each `<name value="…" />` already in the game's `settings.xml` (both tiers).
- `env` → MID: the host's environment, set after the script's own switches.
- `env` → HIGH: lines in `victory-settings.txt`, over the script's own values.
  - `KEY=` (empty) switches a build default off.
  - The lines the launcher wrote are remembered in `furrvi-advanced.txt`. A reset removes them, unless the F1 menu changed them since.

Never passed:

- `VICTORY_WAVE_WIDE`, `VICTORY_SKIP_PIPELINES`, `*CARD_HASH*`, `*CARD_MERGE*`, anything with `DUMP`, `TRACE` or `DEBUG`;
- the scripts' own folder, log and menu-loading switches.

## Updates (2026-11-29)

The launcher checks both repositories shortly after it starts, then every 30 minutes. When a release is newer than
the installed build's `furrvi-build.json` tag, it asks: **Update now** or **Later**. Nothing downloads without consent;
"Later" asks again at the next start.

An update is a **merge into the build's folder**, not a swap:

- every file of the new release is copied over the old one;
- each replaced file is backed up first, and all of them are put back if any copy fails;
- files the previous release shipped (listed in its marker's `files`) and the new one doesn't are removed;
- anything else in the folder stays: a setup's uninstaller, logs, runs.

Player data is never in the build folder:

- saves: `%LOCALAPPDATA%\FurrVI\<tier>`;
- the game's `settings.xml` and HIGH's `victory-settings.txt`: also under `%LOCALAPPDATA%\FurrVI\<tier>`;
- the launcher's settings: its config folder.

An update refuses to run while the game is running.

## Save editor signing (2026-12-10)

Release setups carry the save editor's signing states so players can write saves. `src-tauri/build.rs` takes them from
the `FURRVI_SAVE_SIGNING` environment variable, else from `launcher/.env.local` (never committed). A clean release
worktree has no `.env.local`, so the build script must export `FURRVI_SAVE_SIGNING` from the main `.env.local` along with
the `VITE_*` values. Without it the build prints `FURRVI_SAVE_SIGNING is not set` and players get a read-only editor.
A `save-signing.txt` beside the game or in FurrVI's settings folder still wins over the built-in states.
