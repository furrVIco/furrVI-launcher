# 05 · VODKA frontend patch (sketch, not applied)

Design input: `VODKA-BUILD-INTEGRATION.md:58` (Home card), `:86-91` (phases 1-5). All `src/...` paths are under `FurrVI-launcher-public/`; nothing here was applied.

## Files
- New `src/components/launcher/Vodka.tsx`: store, play button, card, menu, options dialog, graphics panel (mirrors `src/components/launcher/Astra.tsx:160-318,351-470,748-1147` and `src/components/launcher/Darner.tsx:95-172,183-295,543-759`).
- New `src/lib/vodka.ts`: pure badge/path helpers so the logic is testable (pattern `src/lib/graphicsPresets.test.ts:1-6`).
- Edited: `src/pages/Home.tsx:7-8,86-134,149-168`, `src/pages/Graphics.tsx:42-48,102`, `src/components/layout/TierSwitch.tsx:7-14,36-37`, `src/components/launcher/Archive.tsx:9-10`, `src/components/launcher/TierBuilds.tsx:368-434`, `src/services/api.ts:58-172`, `src/types/api.ts:4,82-83,884`, `src/components/launcher/CustomBuilds.tsx:315-323`, `src/lib/mpPlay.ts:22,39,46-47`, `src/locales/*.txt` (`src/lib/i18n.ts:4-6`).

## Types (`src/types/api.ts`, beside `CustomStatus` at `:777-795`)
```ts
export interface VodkaPrefs { exe: string; gameExe: string; dataDir: string; cacheDir: string; selected: boolean; console: "series-s" | "series-x"; skipIntro: boolean; menu: boolean; extraEnv?: string }
export interface VodkaInfo { prefs: VodkaPrefs; exe: string; gameExe: string; root: string; dataDir: string; cacheDir: string; settingsFile: string; exeOk: boolean; gameOk: boolean; shaderReplace: boolean; vodkaDir: string | null; vodkaVersion: string | null; vodkaJob: { running: boolean; failed: boolean; message: string; received: number; total: number } | null }
```
Fields follow `VODKA-BUILD-INTEGRATION.md:44-46`. Add `"vodka"` to `RunInfo["tier"]` (`src/types/api.ts:884`, `VODKA-BUILD-INTEGRATION.md:52`).

## api.ts wrappers (`src/services/api.ts`, in the `api` object near `customLaunch` at `:130`)
```ts
vodkaGet: () => call<VodkaInfo>("vodka_get"),
vodkaSave: (prefs: VodkaPrefs) => call<VodkaInfo>("vodka_save", { prefs }),
vodkaLaunch: () => call<string>("vodka_launch"),
vodkaInstall: () => call<void>("vodka_install"),
vodkaLatest: () => call<string | null>("vodka_latest"),
```
Command names: `VODKA-BUILD-INTEGRATION.md:47`. These would be the first build wrappers in `api.ts`: ASTRA/MAX call `invoke` inside their stores (`Astra.tsx:187,198,210,362`; `Darner.tsx:109,120,134,193`); `call()` also normalizes backend string errors (`src/services/api.ts:49-56`).

## Store (`Vodka.tsx`, modelled on `Darner.tsx:95-163` and `Astra.tsx:160-312`)
```ts
interface VodkaStore { info: VodkaInfo | null; refresh(): Promise<void>; save(p: VodkaPrefs): Promise<boolean>; select(on: boolean): Promise<void>; install(): Promise<void>; launch(): Promise<string>; latest(): Promise<string | null> }
```
- `refresh`: `if (!isTauri) return set({ info: EMPTY }); set({ info: await api.vodkaGet() })` (`Astra.tsx:184-191`; keep the preview guard).
- `save`: `api.vodkaSave(prefs)`; when `prefs.selected`, refresh the ASTRA/POTATO stores so their flag clears (`Astra.tsx:199-201`); error toast `Astra.tsx:202-205`.
- `select`: no-op if unchanged, else save (`Astra.tsx:307-311`, `Darner.tsx:158-162`).
- `install`: call `api.vodkaInstall()`, then poll `refresh()` every 1 s until `info.vodkaJob.running` is false and toast its message (`Astra.tsx:207-224`).
- `latest`: `api.vodkaLatest()`, asked only when the menu opens (`Darner.tsx:315-325`).
- `useVodkaInfo()`: refresh while info is null (`Darner.tsx:165-172`).

## Card, play button, version badges (`VODKA-BUILD-INTEGRATION.md:58`)
- `VodkaPlayButton`: reuse `pill`/`disc` (`Astra.tsx:342-348`); when `!exeOk || vodkaJob?.running` show Download + percent (`Astra.tsx:381-397`), else Play → `api.vodkaLaunch()`, toast the returned log path, honor `minimize-on-launch`, clear busy after 4 s and `refreshRuntime()` (`Astra.tsx:359-380`).
- `VodkaCard({selected,onSelect})`: copy `AstraCard` (`Astra.tsx:409-462`) with `VODKA_INFO = { label: "VODKA", sub: "larp · skuza-oss/vodka", desc: "…" }`, shaped like `EDITIONS` (`Astra.tsx:71-86`) and `DARNER_INFO` (`Home.tsx:28`); same art/rehue and "Not downloaded" chip (`Astra.tsx:446-450`).
- Version badges: in the card footer next to the name (`Astra.tsx:451-457`) show `vodkaVersion` plus a `Badge`: missing → "Not downloaded", `latest` newer → "Update available", else "Up to date", reusing `TierBuilds.tsx:401-404` tones.
- `VodkaMenu` (`Astra.tsx:471-610`): Options… (`:526-529`), Locate vodka.exe (`:530-542`), Open in Explorer (`:543-552`), Update/Download VODKA (`:579-591`, `vodkaLatest` + `newer` from `Darner.tsx:79-91`), Pre-compile (`:592-602`), Archive (`:603`).

## Options dialog (the "VODKA page")
`VodkaOptions` / `VodkaGraphicsPanel` mirror `AstraOptions` (`Astra.tsx:1144-1146,1149-1155`) and `DarnerGraphicsPanel` (`Darner.tsx:756-759`); picture rows come from VODKA's settings catalog (`VODKA-BUILD-INTEGRATION.md:59,63`). The Paths group mirrors `Astra.tsx:1082-1095` and `Darner.tsx:695-707`:
```tsx
<Group title="Paths">
  <Stacked label="vodka.exe"><input className={field} value={p.exe} onChange={(e) => set("exe", e.target.value)} placeholder={info.exe} /></Stacked>
  <Stacked label="game_scarlett_master.exe"><input className={field} value={p.gameExe} onChange={(e) => set("gameExe", e.target.value)} placeholder={info.gameExe} /></Stacked>
  <Stacked label="Data (saves, settings.ini)"><input className={field} value={p.dataDir} onChange={(e) => set("dataDir", e.target.value)} placeholder={info.dataDir} /></Stacked>
  <Stacked label="Cache (shaders)"><input className={field} value={p.cacheDir} onChange={(e) => set("cacheDir", e.target.value)} placeholder={info.cacheDir} /></Stacked>
</Group>
```
Data/cache defaults are `%LOCALAPPDATA%\larp` (`VODKA-BUILD-INTEGRATION.md:45`); the dialog writes env-var prefs, not VODKA's `launcher-config.json` (`VODKA-BUILD-INTEGRATION.md:59,69,82`).

## Home and coexistence
- Imports (`Home.tsx:7-8`) and selection state (`Home.tsx:86-93`): `vodkaSelected = running ? vodkaRunning : !!vodka?.prefs.selected`, `vodkaRunning` matching `vodka` in `runtime.processes` like `darnerRunning` (`Home.tsx:90-91`).
- Exclusive pick: `pickVodka` sets the others false then VODKA true, like `pickAstra` (`Home.tsx:108-116`); the arbitration effect (`Home.tsx:120-134`) gains "vodka" in its chain, and the shared rule must cover MAX/ASTRA/POTATO/VODKA (`VODKA-BUILD-INTEGRATION.md:79`).
- Hero text `VODKA_INFO` at `Home.tsx:138`, play branch at `Home.tsx:149-155` (before the shared `PlayButton`), card at `Home.tsx:167-168`.
- ASTRA/POTATO share one `AstraCard` (`Astra.tsx:409`), and Home mounts only the default ASTRA edition (`Home.tsx:168`); VODKA gets its own component because `astra::Edition::of` must never receive "vodka" (`VODKA-BUILD-INTEGRATION.md:76`). POTATO stays reachable through the ASTRA card's store (`Astra.tsx:314-318`).
- Custom VODKA entry (`CustomBuilds.tsx:315-323`; `src/types/api.ts:786-787`): yes, link it, but keep it for imported folders (`VODKA-BUILD-INTEGRATION.md:78`). In the detail dialog add `{shown.vodka && <Button onClick={() => { setDetail(null); useApp.getState().go("home"); }}>{tr("Open the VODKA card")}</Button>}`: navigation only, no prefs copy, since that entry still plays through ASTRA (`VODKA-BUILD-INTEGRATION.md:22`) and the folder move needs a backend command (`VODKA-BUILD-INTEGRATION.md:78`).
- Graphics page: `Graphics.tsx:42-48` gains `const vodka = useVodkaInfo()` and the selected/build ternaries; `TierSwitch` gains "vodka" (`TierSwitch.tsx:7-14`, filter `:36-37`); panel at `Graphics.tsx:102`.
- Also: Archive key `Archive.tsx:9-10` and `src/types/api.ts:82-83`; Runs tone `src/pages/Runs.tsx:14`; Market names `src/components/mods/MarketMods.tsx:20`; News source `src/components/launcher/News.tsx:16,37`; shader label `src/components/layout/ShaderActivity.tsx:72`; squad list `src/lib/mpPlay.ts:22,39,46-47` (VODKA is not an `Edition`, `Astra.tsx:70`).

## Settings → Updates (`TierUpdatesPanel`, `TierBuilds.tsx:346-363`)
In `MaxAstraRows` (`TierBuilds.tsx:368-434`): import `useVodkaInfo` beside `:15-16`; add `vodka: string | null` to the latest state (`:371`) and `invoke("vodka_latest")` to the `Promise.all` (`:375-378`); append to `rows` (`:383-387`):
```ts
{ key: "vodka", name: "VODKA", repo: "skuza-oss/vodka", version: vodka?.vodkaVersion ?? null, own: !vodka?.vodkaVersion && !!vodka?.exeOk, job: vodka?.vodkaJob as Job, latest: latest.vodka, install: () => void useVodka.getState().install() }
```
The existing row body then gives badges, Download/Install update, Latest and Progress (`TierBuilds.tsx:390-430`, KV at `:423-428`); the panel is rendered at `Settings.tsx:311`.

## i18n
English source strings live in `src/locales/keys.txt`, one per line; each `<lang>.txt` keeps the same line and the `{0}` placeholders (`src/lib/i18n.ts:4-6,45-62`, checked by `src/lib/i18n.test.ts:9-21`). Add: "VODKA", "VODKA · larp", "VODKA options", "VODKA settings not saved", "VODKA download failed", "VODKA is starting", "Download VODKA", "Update VODKA ({0} → {1})", "Locate vodka.exe", "Data (saves, settings.ini)", "Cache (shaders)", "Open the VODKA card". `tr()` fills them at `src/lib/i18n.ts:105-113`.

## Vitest
- `src/lib/vodka.test.ts` (style `src/lib/graphicsPresets.test.ts:1-6`): `vodkaBadge(version, latest)` → "not-downloaded" | "up-to-date" | "update"; path fallback `<builds>\vodka` else `%LOCALAPPDATA%\FurrVI\vodka` (`VODKA-BUILD-INTEGRATION.md:45`); `newer()` ordering from `Darner.tsx:79-91`.
- `src/components/launcher/Vodka.test.ts` with `vi.mock` of `@tauri-apps/api/core` and `@/services/api`, as in `src/lib/mpPlay.test.ts:4-35`: refresh calls `vodka_get`; save calls `vodka_save`; selecting VODKA refreshes the other stores (`Astra.tsx:199-201`); install polls until the job ends (`Astra.tsx:215-223`).
- `npm test` runs `vitest run` (`package.json:10`).
