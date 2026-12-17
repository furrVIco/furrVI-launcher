# 09 - Conflict map: in-flight 1.0.80 work vs the four planned features

Read-only survey, 2026-12-16. Checkout `FurrVI-launcher-public` @ HEAD `cf27a54 Launcher 1.0.78`
(version files already say 1.0.80; 31 modified + 3 untracked). Feature touch-lists from
`FurrVI-dev\market\MODS-PAGE-ANALYSIS.md` (§4), `VODKA-BUILD-INTEGRATION.md` and `docs\COORDINATION-1.0.80.md`.
`LOCAL-FVPACK-IMPORT.md` does not exist anywhere in the workspace yet, so MODS-PAGE-ANALYSIS §4 stands in.
Legend: **A** auto-update toggle, **F** local .fvpack import, **V** VODKA card, **C** Civic publish.
Line numbers are the diff's new-side (working tree) numbers unless marked old.

## 1. Every modified/untracked file (git status, git diff --numstat)

| file | + / - | overlap with a planned feature |
| --- | --- | --- |
| `src-tauri/src/astra.rs` | 8 / 0 | V **SAME REGION** |
| `src-tauri/src/commands/mod.rs` | 13 / 1 | V NO OVERLAP (same file) |
| `src-tauri/src/config/mod.rs` | 57 / 4 | V NO OVERLAP |
| `src-tauri/src/custom/mod.rs` | 1 / 1 | V NO OVERLAP |
| `src-tauri/src/darner.rs` | 6 / 0 | V **SAME REGION** |
| `src-tauri/src/lib.rs` | 1 / 0 | V **SAME REGION**; F NO OVERLAP |
| `src/components/launcher/Archive.tsx` | 2 / 2 | V **SAME REGION** |
| `src/components/launcher/Astra.tsx` | 19 / 3 | V **SAME REGION** |
| `src/components/launcher/Darner.tsx` | 32 / 1 | V **SAME REGION** |
| `src/components/launcher/TierBuilds.tsx` | 5 / 60 | A **SAME REGION** |
| `src/components/layout/TierSwitch.tsx` | 2 / 3 | V **SAME REGION** |
| `src/lib/mpPlay.ts` | 2 / 4 | V **SAME REGION** |
| `src/pages/Graphics.tsx` | 37 / 10 | V **SAME REGION** |
| `src/pages/Home.tsx` | 38 / 134 | V **SAME REGION** |
| `src/pages/Settings.tsx` | 34 / 19 | A NO OVERLAP |
| `src/services/api.ts` | 13 / 0 | F POSSIBLE SAME REGION |
| `src/types/api.ts` | 3 / 1 | V NO OVERLAP |
| `docs/COORDINATION-1.0.80.md` | untracked, 2972 B / 37 lines | none (coordination channel) |
| `docs/KELVAROQ-BUILD-HANDOFF.md` | untracked, 16467 B / 197 lines | none |
| `docs/KELVAROQ-VIPER-INJECTION-HANDOFF.md` | untracked, 9725 B / 132 lines | none |
| no planned feature: `package-lock.json` 2/2, `package.json` 1/1, `src-tauri/Cargo.lock` 1/1, `src-tauri/Cargo.toml` 1/1, `src-tauri/tauri.conf.json` 2/2, `src-tauri/src/launcher/high.rs` 4/4, `launcher/mid.rs` 2/2, `src/components/tools/ShaderPrecompile.tsx` 1/1, `src/lib/customThemes.ts` 19/6, `src/lib/defaults.ts` 2/0, `src/lib/graphicsPresets.ts` 11/2, `src/lib/mpPlay.test.ts` 3/3, `src/pages/MultiplayerSquad.tsx` 1/1, `src/services/preview.ts` 1/0 | 51 / 26 | none |

## 2. Evidence per feature (diff hunk vs planned range)

**A - auto-update toggle** (`localStorage furrvi.autoUpdate` + Switch in `LauncherUpdatePanel`)
- `TierBuilds.tsx` **SAME REGION**: `@@ -516,3 +462,2 @@` is inside `BuildUpdatePrompt` (plan 461-498: timer 451,
  `later` 452-453, auto download 479-486) and `@@ -589,3 +534,3 @@` is the update dialog (plan 500+). The diff also
  removed the HIGH rows (`@@ -348,4 +346,3 @@`, `@@ -362,50 +359,2 @@`) and `ArchiveItem` (`@@ -310,3 +309,2 @@`), but
  not `LauncherUpdatePanel` (587-637).
- `Settings.tsx` NO OVERLAP: the panel is mounted at :310; the diff is imports (:1-12) and `UploadThemeCard`
  (:512-554). New `src/lib/autoUpdate.ts` is a new file; the localStorage pattern it copies
  (`themes.ts:64-72`, `i18n.ts:70-92`) is unmodified.

**F - local .fvpack import** (MODS-PAGE-ANALYSIS §4)
- `market.rs` NO OVERLAP: not modified (split `install()` :1006-1051; new `market_import` :1142-1173).
- `lib.rs` NO OVERLAP line-wise: register at :86-93; the diff adds `read_image_bytes` at :97-99 in the same
  `invoke_handler` list (6 lines apart - textual patch context may still collide, semantics do not).
- `stores/marketplace.ts`, `MarketMods.tsx`, `ModMenu.tsx`, `parts.tsx` NO OVERLAP: unmodified.
- `services/api.ts` POSSIBLE SAME REGION: a picker wrapper would sit by `pickImageFile` added at :293-305
  (`@@ -292,0 +293,13 @@`). `types/api.ts` NO OVERLAP: diff at :5 (Tier) and :22-23 (GraphicsSettings).

**V - VODKA card**
- **SAME REGION**: `lib.rs` diff :97-99 vs plan :99-115 · `astra.rs` Prefs :135-141 (plan 64-175), Default
  :169-173, `command()` args :1389-1398 (plan env 1389-1508) · `darner.rs` Prefs :36-40 (plan 19-97) and
  `darner_launch` :530-538 (plan 408-597) · `Archive.tsx` :9-10 = plan 9-10 · `TierSwitch.tsx` :10, :12,
  :36-38 (plan 7-14, 36) · `Astra.tsx` :47-48 (AstraPrefs), :142, :603, :831, :870-884 (plan 160-318,
  351-470, 748-1147) · `Darner.tsx` :32-33, :65, :501-525, :665-670 (plan 165-292, 309-476, 540-756) ·
  `Graphics.tsx` :41-48, :102, :167-174, :273-297 (plan 42-48, 102) · `Home.tsx` plan 86-134 and 149-168,
  but the diff rewrites the selection effect (:89-138) and the card list (:149-177) - every planned line moved ·
  `mpPlay.ts` :22, :32-37 (plan 21-23, 32-40).
- **NO OVERLAP (same file)**: `commands/mod.rs` diff :534-536, :1067-1080 vs plan :36-43, :602-631, :699-740,
  :763-775, :858-912, :1455-1476, :1808-1900, :2150-2196 · `config/mod.rs` diff :32-320 vs plan :532-541
  (`builds_dir`) · `custom/mod.rs` diff :769-771 vs plan :226-518, :877-903 · `types/api.ts` diff :5/:22 vs
  plan :884 (Runs tier union).
- **NO OVERLAP (unmodified)**: `market.rs:1340-1351`, `market_mods.rs`, `nvidia_drs.rs`, `nip.rs`,
  `processes/mod.rs`, `news.rs`, `report/mod.rs`, `monitoring/mod.rs`, `launches.rs`, `shaders.rs`, new
  `vodka.rs` / `Vodka.tsx`, `Runs.tsx`. `launcher/high.rs` / `mid.rs` are modified but not in VODKA's list
  (its shader branch is `commands/mod.rs:1808-1900`).

**C - Civic publish**: no launcher code. The only repo artifact is a migration under `supabase/migrations`
(CIVIC-PUBLISH.md:36-37); no supabase file is modified - NO OVERLAP with everything above.

## 3. Recommended apply order and resolution

1. **C** first, any time: docs/SQL only, nothing to conflict.
2. **A** next (2 files + 1 new lib): rebase its patch on the in-flight tree; `01-auto-update-toggle.md`
   anchors (451, 461-498, 587-637) are already post-diff numbers.
3. **F** after A: backend is isolated (`market.rs` untouched); only the `lib.rs` registration and the Mods
   frontend need care. Apply against the working tree, not HEAD.
4. **V** last: 17+ files and it collides with the current work in `astra.rs`, `darner.rs`, `lib.rs` and all the
   Home/TierSwitch/Graphics files. Start it only after 1.0.80 is committed.

Resolutions:
- `lib.rs` (three writers in one `invoke_handler` list): serialize; the last writer keeps every entry, then
  `cargo check`. Same for `astra.rs` / `darner.rs` Prefs - rebase on their `skip_intro` hunks, never
  cherry-pick V onto HEAD.
- `Home.tsx` / `TierBuilds.tsx`: wait for the 1.0.80 commit, then re-anchor; their diffs moved or removed most
  of the planned ranges.
- `market.rs` (F vs V's `prepare_mods` key at :1340-1351): F can land now, V rebases later.
- No conflict forces a feature into a different file.

## 4. Commands to review each overlap

```powershell
cd C:\Users\bxdr\Downloads\GTA\FurrVI-launcher-public
git status --porcelain                # tree + the 3 untracked docs
git diff --numstat                    # section 1 numbers
git diff -- src/components/launcher/TierBuilds.tsx src/pages/Settings.tsx        # A
git diff -- src-tauri/src/lib.rs src/services/api.ts src/types/api.ts            # F
git diff -- src-tauri/src/lib.rs src-tauri/src/astra.rs src-tauri/src/darner.rs src-tauri/src/commands/mod.rs src-tauri/src/config/mod.rs src-tauri/src/custom/mod.rs   # V backend
git diff -- src/pages/Home.tsx src/components/launcher/Astra.tsx src/components/launcher/Darner.tsx src/components/launcher/Archive.tsx src/components/layout/TierSwitch.tsx src/pages/Graphics.tsx src/lib/mpPlay.ts src/types/api.ts   # V frontend
```
