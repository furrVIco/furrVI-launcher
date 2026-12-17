# Injecting VIper and the FurrVI menu under KELVAROQ - research handoff

Written 2026-12-17 from static reads only: Kelvaroq's own docs/source, ScriptHookVI's
source, and the FurrVI launcher. Nothing was tried in game.

## 1. The two extension surfaces

### Kelvaroq's (verified: `bin\docs\mods.md`, `script-hooks.md`)
- **Mod**: a DLL in `%LOCALAPPDATA%\Kelvaroq\mods`; only its `DllMain` runs, before the
  title's first code. "A mod gets no call from Kelvaroq" (mods.md:115).
- **Script hook**: any folder's DLL exporting
  `int32_t kelvaroq_on_title_mapped(const KelvaroqTitleInfo*)` (mods.md:87-115,
  script-hooks.md:9-24). Called once, on the engine start-up thread, **after the title is
  mapped and its imports bound, before the title's DLLs, TLS callbacks and entry point**
  (script-hooks.md:33-39). Struct (32 bytes, version 1): `struct_size, version, image_base,
  image_size, exe_path` (script-hooks.md:15-21). Return 0 or the hook is logged refused and
  stays loaded (l.43-44).
- Load order: Kelvaroq hooks -> mods -> script hooks (load + callback) -> title DLLs/TLS/entry
  (mods.md:54-59). Env for direct engine starts: `KELVAROQ_MODS` (`;` names), `KELVAROQ_LOAD_DLLS`
  (`;` absolute paths) (mods.md:117-124). A benchmark sets mods aside (mods.md:69-71).

### FurrVI's (verified: `FurrVI-launcher-public`)
- Host DLL loader injected into the runtime source (`src-tauri\resources\load_host_dlls.rs`):
  reads `VICTORY_LOAD_DLLS`, `LoadLibraryW` each, calls
  `victory_on_title_mapped(TitleInfo{struct_size, version, image_base, image_size, exe_path})`
  (l.1-53).
- `shvi_core.dll` (ScriptHookVI core) is that host DLL: `victory_on_title_mapped` validates
  the info and starts once (`scripthook-vi\src\core\core_main.cpp:557-582`); it scans the
  mapped title, installs the tick detour, DXGI hooks and guard (`scripthook-vi\README.md:127-135`).
- The FurrVI menu is a VIper mod (`mods\viper_trainer.dll`) staged into the game folder; the
  game exe is patched by VIper's patcher (`viper.exe`) to load `game_scarlett_master.viper`
  (`tierbuild\mod.rs:697-707`, `paths.rs:102-112`, `darner.rs:426-472`).
- Darner launch sets `VICTORY_LOAD_DLLS` with the menu core first, then marketplace mods'
  entry DLLs (`darner.rs:561`, `market.rs:1361`, `market_mods.rs:11`).

## 2. The key compatibility fact

Kelvaroq's `KelvaroqTitleInfo` is field-for-field the same shape as VIctory's `TitleInfo`
(`script-hooks.md:15-21` vs `load_host_dlls.rs:8-15`). And ScriptHookVI's own README says
the hook "needs nothing else from the layer" (README:140-141) - it copes with the layer's
rewrites itself (e.g. `gs:[58h]` TLS reads become a thunk call and the hook calls the same
thunk). So the *ABI* gap between Kelvaroq and the existing menu stack is one small adapter.

The real risks are behavioural, not ABI:
1. Whether the VIper-patched exe runs under Kelvaroq's HLE as it does under VIctory/Darner.
2. Whether shvi_core's title scan and its `gs:[58h]` workaround still hold under Kelvaroq's
   TEB/HLE behaviour.
3. Whether the menu's D3D12/overlay drawing path works under Kelvaroq's GPU translation.

## 3. Injection routes

### Route A - adapter script hook (recommended)
Write `kelvaroq_shvi.dll`:
```c
__declspec(dllexport) int32_t kelvaroq_on_title_mapped(const KelvaroqTitleInfo *info);
```
- Validate `version == 1`, `struct_size >= 32` (script-hooks.md:45).
- Check the title build before doing anything - PE timestamp `0x6AF783D4`, SizeOfImage
  `0xb6fe000` (the check the Restore mod uses: `Restore\src\lib.rs:35-38`) - and stay inert on
  any other build (script-hooks.md:49).
- `LoadLibraryW` the real `shvi_core.dll`, then call its `victory_on_title_mapped` with a
  `TitleInfo` filled from the Kelvaroq info (same fields).
- Return 0, work on a thread started from the callback only if needed
  (script-hooks.md:46 recommends starting our own thread).
Then register the adapter in Kelvaroq's script hooks list (`KELVAROQ_LOAD_DLLS` /
settings `scriptHooks`) and keep `shvi_core.dll` + its dependencies beside it.
Pros: uses Kelvaroq's documented surface, no Kelvaroq fork, mirrors FurrVI's existing
"host DLL" model. Cons: shvi_core still has to cope with Kelvaroq's HLE.

### Route B - VIper menu first, no shvi (cheapest to try)
The menu is a VIper mod, not an `.asi`: patch the game exe with VIper and let the title's own
loader read `game_scarlett_master.viper` (exactly what `darner.rs:426-472` sets up, minus
the host DLL).
1. `viper.exe` patch on the exe + `viper_trainer.dll` in the `.viper` (`trainer::sync`).
2. Register that patched exe as the game in Kelvaroq's library (`settings` `library[].path`).
3. Launch from Kelvaroq; watch `%APPDATA%\Kelvaroq\session.log` for VIper loader lines.
Pros: no new native code. Cons: no `.asi` hosting (marketplace mods like Kerosene need shvi),
and everything depends on the patched exe running under Kelvaroq (no evidence Kelvaroq
hash-checks the title exe - its launcher source validates its own updates, archives and
benchmark data, not the title executable - but this needs a real test).

### Route C - VIper core + menu as plain Kelvaroq mods
Put `viper.dll`/menu DLL in `%LOCALAPPDATA%\Kelvaroq\mods`. Only `DllMain` runs, before the
title is mapped; VIper hooks the game's imports and patterns, so this is likely too early -
Kelvaroq's own docs say to write a script hook for game work (mods.md:115) - but it is a
five-minute experiment worth one shot after A/B.

### Route D - patch/rebuild Kelvaroq (last resort)
Kelvaroq's source is in hand: the engine is Rust (`engine\`), the launcher C# (`launcher\`).
We could add a VIctory-style `KELVAROQ_LOAD_DLLS` host callback in the engine, exactly like
`load_host_dlls.patch` does for VIctory. Heavy: a third-party runtime fork to maintain, and
a local build must be reproducible. Only if A-C fail.

## 4. What the menu needs from the launcher, whichever route

- Patch the menu into the package `.viper` (VIper patcher from an installed MID/HIGH build or
  `FurrVI\dist\viper\viper.exe`, `tierbuild\mod.rs:697-707`; `trainer\sync`).
- Point Kelvaroq's library at the patched exe (or patch the exe Kelvaroq already lists).
- Write Kelvaroq's mods/scriptHooks lists from the FurrVI launcher (settings JSON, or
  `KELVAROQ_MODS`/`KELVAROQ_LOAD_DLLS` when launching the engine directly).
- Stage marketplace mods into the script-hook folder (`market::prepare_mods(..., "kelvaroq", ...)`).
- Warn when Kelvaroq's benchmark is used: it sets mods aside (mods.md:69-71).

## 5. Test ladder

1. Route B: patched exe + menu, launch through Kelvaroq, check `session.log` and whether F4
   (or the menu key) draws. Record the outcome before writing any code.
2. Route A: build the adapter, load it with shvi_core beside it, check shvi's own log
   (`shvi.log`) for scan results and for its `gs:[58h]` thunk resolution.
3. If shvi scans but its hooks fail: compare against Kelvaroq's TEB/`gs` handling (its HLE
   source: `engine\crates\`), or run under Kelvaroq's own debug/journal window
   (Settings > Diagnostics, mods.md:133).
4. Only then consider Route D.

## 6. How custom builds get VIper (the existing source-injection model)

Verified in `FurrVI-launcher-public`:

- `custom\mod.rs:31-78` `apply_trainer_loader(repo)`: before building a VIctory fork, FurrVI
  writes `load_host_dlls(image.base(), image.info().size_of_image as u64, exe);` right before
  the `Arc::new(image).spawn_main(` line (anchor l.20) of the fork's `src\run.rs` - found via
  `host_app(repo)` (l.237-249), which accepts renamed forks (`apps\darner`) by their
  `spawn_main(` - and appends the loader function (`resources\load_host_dlls.rs`, l.17-19).
  Idempotent, keeps the original, and matches the fork's own `GetProcAddress` declaration
  (l.34-52).
- `resources\Launch-Custom.ps1`: stages the FurrVI trainer into the package + Viper patch
  (l.79), stages ScriptHookVI core, and sets **`VICTORY_LOAD_DLLS` and `VICTORY_SHVI_CORE`**
  (l.91-93): "Forks load ScriptHookVI through one of these; a fork without either runs
  without the trainer."
- `custom\settings.rs`: detects the build's own F1 menu table, presets and flags it reads
  (l.1-3,197-236); `VICTORY_LOAD_DLLS`/`VICTORY_SHVI_CORE` are reserved, not exposed as rows
  (l.104); `VICTORY_MNK` carries a hint tied to the FurrVI menu's F4 (l.74).
- `custom\mod.rs:217-218`: the UI reports `trainer_loader` when the built exe contains
  `VICTORY_LOAD_DLLS` or `VICTORY_SHVI_CORE`.
- `custom\mod.rs:226-229`: larp and Vodka custom builds play with ASTRA's settings.

**What it means for Kelvaroq.** The custom-build path needs source patching only because
those forks have *no* plugin loader. Kelvaroq already has one - the documented script-hook
callback - so no Kelvaroq source patch is needed. The equivalent of `load_host_dlls.rs` for
Kelvaroq is a small standalone DLL exporting `kelvaroq_on_title_mapped` that forwards to
`shvi_core.dll!victory_on_title_mapped` (Route A, section 3). If a source patch were ever
wanted anyway (e.g. to call the callback earlier or on a different thread), Kelvaroq's
engine source is available (`engine\`, Rust) and the same anchor-based patch method applies -
but it should be the last resort, not the first.

## 7. Open questions

- Does the VIper loader in the patched exe run under Kelvaroq's HLE? (Route B decides.)
- Does `shvi_core` resolve its `gs:[58h]` thunk under Kelvaroq? (Check `scripthook-vi` thunk code
  against Kelvaroq's TEB emulation.)
- Is the menu's overlay drawing compatible with Kelvaroq's D3D12 layer?
- Does Kelvaroq log or refuse a patched title exe? (No check found statically; confirm live.)
- Which mods in the marketplace are Kelvaroq-compatible at all (VIper mods may be, `.asi` ones
  need shvi)?
