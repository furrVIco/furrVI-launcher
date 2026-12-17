# 03 · Local `.fvpack` import on the Mods page - exact frontend patch

Scope: `FurrVI-launcher-public/src` only, not applied, read-only on the repo. Assumed backend contract (from
`FurrVI-dev\market\LOCAL-FVPACK-IMPORT.md` and the task): command `market_import` (the design names it
`market_import_file`, LOCAL-FVPACK-IMPORT.md:37) returning id/version/kind/name/sha256/size; `market_installed` entries
gain `local`, `name`, sha and size (LOCAL-FVPACK-IMPORT.md:26); an off local item re-enables as `"installing"` (LOCAL-FVPACK-IMPORT.md:42).

## 1. Store - `src/stores/marketplace.ts`
New type after `InstalledMod` (:103), and two fields in `MarketState` (:133-174) beside `downloads` (:148) / `install` (:153):
```ts
/** A .fvpack imported from this PC: no Supabase catalog row (lib/marketplace.ts:8-41). */
export interface LocalPack { id: string; name: string; version: string; kind: string; sha256: string; size: number }
local: Record<string, LocalPack>;
importPack: (path: string) => Promise<void>;
```
Extract the poll loop (:312-328) as `async function watch(id, put: (d: Download) => void)`: `sleep(250)` (:314), `invoke("market_job", { item: id })` (:315),
throw on null (:316) or `step === "error"` (:317), break on `done` (:318), `check` -> 40 % / `patch` -> 60 % (:326); `install` (:313-331) calls it unchanged.
```ts
importPack: async (path) => {
  if (!REAL_INSTALLS || importing) return;                 // REAL_INSTALLS :177
  importing = true;                                        // module flag beside busy (:189)
  try {
    const r = await invoke<LocalPack>("market_import", { path });
    const put = (d: Download) => set((s) => ({ downloads: { ...s.downloads, [r.id]: d } }));
    set((s) => ({ local: { ...s.local, [r.id]: r }, errors: omit(s.errors, r.id) }));  // errors :156-157
    put({ state: "installing", progress: 0 });             // Download :105-108; a local import never downloads
    await watch(r.id, put);                               // MarketJob :179-186
    put({ state: "installed", version: r.version });       // as :330
    await get().loadInstalled();                           // :331
  } finally { importing = false; }
}
```
`loadInstalled` (:262-284): widen the invoke element type (:265) with `local?: boolean; name?: string; sha256?: string; size?: number`, fill
`local[x.id] = { ...x, name: x.name ?? x.id }` beside `off`/`adopted` (:272-277), return it (:277), and skip the Supabase counter for local ids (:279; :62-73).
`setEnabled` (:420-436), replacing :428-430:
```ts
const r = await invoke<string>("market_set_enabled", { item: id, enabled: on });   // :428
if (r === "installing") {          // local re-enable: the backend installs the stored pack (LOCAL-FVPACK-IMPORT.md:42)
  await watch(id, (d) => set((s) => ({ downloads: { ...s.downloads, [id]: d } })));
  await get().loadInstalled();    // :434
} else if (r === "download") get().install(id);                                    // :430, catalog path
```
`install` early-returns without a catalog item (:286-287), so a local re-enable must not go through it (MODS-PAGE-ANALYSIS.md:70). `uninstall` (:437-457) is
id-based already (:439); in the optimistic set (:441-445) also `delete local[id]` (`loadInstalled` at :446 would drop it anyway).

## 2. Import button and native picker
`src/services/api.ts`, after `pickPresetFile` (:285-291), same dialog-plugin pattern (:288): `pickFvpackFile(): Promise<string | null>` returns null off Tauri (:257),
dynamically imports `{ open }` (:288), calls `open({ title: tr("Import a .fvpack"), multiple: false, filters: [{ name: tr("FurrVI pack"), extensions: ["fvpack"] }] })`, returns the path or null (:290).
Buttons live in the detail panel head (ModMenu.tsx:218-224) and the Marketplace panel title (MarketMods.tsx:407-409);
`PanelTitle` has a `right` slot (primitives.tsx:13), so Import goes there in `MarketMods` (:388):
```tsx
right={<Button size="sm" onClick={() => void pick()}><Upload className="size-4" />{tr("Import .fvpack")}</Button>}  // :409
const pick = async () => {
  const path = await pickFvpackFile();
  if (!path) return;
  try { await importPack(path); }
  catch (e) { toast({ kind: "error", title: tr("Import failed"), body: e instanceof Error ? e.message : String(e) }); }
};
```
`Upload` joins the lucide import (MarketMods.tsx:6; already used in ModMenu.tsx:3), `Button` comes from
`@/components/ui/button` (default variant secondary, button.tsx:28), `toast` from the already-imported `useApp` (:16),
as in ModMenu.tsx:86, :135-143.

## 3. Card and detail - `useMarketCards` (MarketMods.tsx:142-164)
Today it keeps catalog items whose download is `installed` (:148) and maps them to `CardInfo` (:150-161). Return a
union instead of faking a `MarketItem` (LOCAL-FVPACK-IMPORT.md:76):
```ts
export type MarketEntry = { kind: "market"; item: MarketItem } | { kind: "local"; local: LocalPack };
export function useMarketCards(): { entry: MarketEntry; card: CardInfo }[]
```
The market branch keeps :150-161 unchanged (`card.id` is `market-${item.id}` at :153; store keys stay `item.id` at
:203). The local branch, `l` from `local` + `downloads[l.id]`:
```ts
card: { id: `market-${l.id}`, name: l.name,
  kind: CATEGORIES.find((c) => c.id === l.kind)?.label ?? l.kind,   // :155
  description: tr("Imported from your computer"),
  icon: KIND_ICON[l.kind] ?? Store,                                 // :157
  tones: ["#1a1620", "#09080c", "255 255 255"] }                    // :158; no art: ModCard falls back (lib/mods.ts:24-25, 97-98)
```
Keep the mods-first sort (:149) across both lists. `CardInfo` has no version/size/sha fields (lib/mods.ts:14-26): those go in the detail.
ModMenu.tsx call sites: :103 picks the entry; :203 becomes `status={<MarketPill id={entry.kind === "market" ? entry.item.id : entry.local.id} />}` (id-only, MarketMods.tsx:167-170);
the detail at :213-227 branches - market keeps :218-226, local renders `DetailHead` (:61-79) with its card, `MarketUninstall`/`MarketSwitch` (section 4)
and a `LocalDetail`, never `MarketUpdate` (needs a catalog `item`, :186-218; LOCAL-FVPACK-IMPORT.md:76). `MarketPill` gains the import state, near :168:
`const d = useMarket((s) => s.downloads[id]); if (d && d.state !== "installed") return <StatusPill tone="checking">{tr("Importing…")}</StatusPill>;`
The "local" badge is `<Badge tone="muted">{tr("Local")}</Badge>` (Badge primitives.tsx:50) beside the kind badge in the row head (MarketMods.tsx:334-341) and in
`LocalDetail`'s facts (markup :275-282): `[tr("Version"), d?.state === "installed" ? d.version : l.version]` (as :268), `[tr("Size"), formatSize(l.size)]` (lib/marketplace.ts:124-129),
`[tr("SHA-256"), l.sha256.slice(0, 12) + "…"]` (as ModMenu.tsx:292-293), `[tr("Source"), tr("Local file")]`.

## 4. Enable / disable / remove wiring
`MarketSwitch` (:241-250) and `MarketUninstall` (:221-238) take `{ id, isMod }` instead of `{ item }`: the running lock is `running && !isMod && !adopted` (:226, :248),
with `isMod = localEntry?.kind === "mods" || mods.some((m) => m.id === id)` (mods :263); adopted stays id-keyed (:224, :245). Re-enable is the `"installing"` branch in section 1:
it polls the job spawned from the kept pack (LOCAL-FVPACK-IMPORT.md:31-32) instead of calling `install` (:430). Remove stays :439 plus the local cleanup.

## 5. Progress and errors
Progress reuses `Download` (:105-108): while `downloads[id].state` is `installing`, the local detail shows a progress-only button with the bar and percent of
`InstallButton` (:190-217), no `install`/`cancel`, `cancellable: false` as the real install (:305, :324). `MarketJob` (:179-186) matches the backend struct
(MODS-PAGE-ANALYSIS.md:27); an import job starts after unpack (LOCAL-FVPACK-IMPORT.md:41), so only the check/patch mapping (:326) runs. Errors with an id show in
`errors[id]` in the row (:375-380) and detail (:301-306); errors before an id exists (canceled picker, unreadable or foreign file) throw from `importPack` and are
toasted by the button (ModMenu.tsx:135-143).

## 6. i18n
English strings are the keys in `src/locales/keys.txt`; each language file needs one line per key with the same placeholders (i18n.ts:4-6, :8-17; enforced by i18n.test.ts:13-21).
Add beside `Import` (keys.txt:372): `Import .fvpack`, `Import a .fvpack`, `FurrVI pack`, `Imported from your computer`, `Local`, `Local file`, `Importing…`, `Import failed`, `Size`, `SHA-256`, `Source`,
plus one translation line each in fr/es/pt-BR/ar/ckb/de/lb/it/ru (i18n.ts:8-17).

## 7. Vitest
Config: only `src/**/*.test.ts`, node environment (vite.config.ts:13); no testing-library (package.json:38-49), but
`react-dom` is a dependency (:34). New `src/stores/marketplace.test.ts`, mocking `@tauri-apps/api/core` (`invoke`),
`@/lib/supabase` (`supabase: null`), `@/lib/demo` (`DEMO: false`) and `@/services/api` (`isTauri: true`, so
`REAL_INSTALLS` is true, :177). Cases: `importPack("C:/a.fvpack")` calls `invoke("market_import", { path })`; a
`market_job` `{ step: "done" }` leaves `downloads[id] = { state: "installed" }` and `local[id].name`; `{ step: "error",
message }` sets `errors[id]` and drops the download; `setEnabled(id, true)` resolving `"installing"` polls `market_job`
and never invokes `market_install`; `loadInstalled` fills `local` from a `local: true` entry and skips `countDownloads`
for it. Row rendering: extract `localCard(l, d)` and `localFacts(l, d)` into `src/lib/localPacks.ts` (pure, no hooks) and test `src/lib/localPacks.test.ts`:
card name/kind/icon, no `art`, the Local badge flag, version from `Download`, and the `formatSize`/12-char-sha facts. For real markup, export a hook-free
`LocalRowBody` and render it with `renderToStaticMarkup` (react-dom/server, package.json:34) via `createElement` in a `.test.ts`, since `.tsx` tests are not included (vite.config.ts:13).
