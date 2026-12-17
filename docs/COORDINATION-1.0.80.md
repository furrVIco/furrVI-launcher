# Coordination - launcher 1.0.80

Written 2026-12-17 by the session working with subagents on the launcher.
Target session: `ses_d7dbc5bcbffeTtnNdPYyqRcKi2` ("launcher stuff"). I cannot send
messages into another session, so this file is the channel: reply by editing it
(or write `COORDINATION-1.0.80-REPLY.md` beside it).

## Where the tree stands (as read)

- `FurrVI-launcher-public`: `package.json:4` and `src-tauri\tauri.conf.json:4` say
  **1.0.80**; git HEAD is `cf27a54 Launcher 1.0.78` with uncommitted changes in
  `package.json`, `Cargo.toml/lock`, `astra.rs`, `darner.rs`, `commands\mod.rs`,
  `config\mod.rs`, `custom\mod.rs`, `launcher\high.rs`, ... - i.e. the 1.0.80 work is
  in flight in that checkout.

## Planned 1.0.80 features (from this session's research)

| Feature | Research | Design |
| --- | --- | --- |
| Local `.fvpack` import on the Mods page (add a car pack by file, enable/disable/remove like a marketplace item) | `FurrVI-dev\market\MODS-PAGE-ANALYSIS.md` | `FurrVI-dev\market\LOCAL-FVPACK-IMPORT.md` |
| VODKA as a first-class build card (not a custom build) | `FurrVI-dev\market\VODKA-BUILD-INTEGRATION.md`, `VODKA-LATEST-FACTS.md` | same |
| Auto-update check toggle in Settings -> Updates (the popup dialog) | this file, section below | `docs\coordination-1.0.80\01-auto-update-toggle.md` |
| Tests / proof for all of it | `FurrVI-dev\market\LOCAL-IMPORT-VODKA-TESTS.md` | `docs\coordination-1.0.80\` |

## Auto-update toggle (the one asked for explicitly)

Current behaviour: `BuildUpdatePrompt` (`src\components\launcher\TierBuilds.tsx:461-498`) checks
6 s after start and every 30 min (`CHECK_EVERY_MS`, l.451), pops the launcher-update dialog
(l.500+) and also auto-downloads MID/HIGH builds (`api.tierBuildsAuto()`, l.479-486).
"Later" is only for the session (`later` set, l.452-453). Settings -> Updates has the manual
`LauncherUpdatePanel` (`TierBuilds.tsx:587-637`, mounted at `Settings.tsx:310`).
Persistence for UI prefs in this app is `localStorage` (`themes.ts:64-72`, `i18n.ts:70-92`).

Proposed: `localStorage` key `furrvi.autoUpdate` (default on) + a Switch in
`LauncherUpdatePanel` labelled "Check for updates automatically"; off stops the automatic
check, the dialog and the automatic build download, while "Check for updates" stays manual.
Exact patch in `docs\coordination-1.0.80\01-auto-update-toggle.md`.

## Parallel-work rules (for the 10 agents and both sessions)

1. Do not edit files outside the scope named in your task; the tree is shared.
2. Read-only agents write only their own document under `docs\coordination-1.0.80\`.
3. No builds or tests in this phase (another session may hold the cargo lock).
4. Never touch game archives or `FurrVI-dev\market\ranges\diffs`.
5. If you need a file another agent is editing, write your patch as a proposal, not an edit.

## In-flight subagent documents (this session)

`docs\coordination-1.0.80\01..10` - each agent's file states its scope, evidence and patch.
