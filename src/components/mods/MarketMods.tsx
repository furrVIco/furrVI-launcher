// The Mods page's Marketplace section: every Marketplace item this account owns (bought, gifted and claimed, or all
// of them for the FurrVI account), with Install when it isn't installed, an on/off switch when it is, and a mod's
// settings (its keys, its modes, the AI NPCs helper's keys) right there. Settings are saved at once and written into
// the mod's files the next time Play is pressed (src-tauri/src/market_mods.rs).
import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, CarFront, ChevronDown, FolderOpen, Loader2, PartyPopper, Puzzle, Shirt, Store, Upload, type LucideIcon } from "lucide-react";
import { Badge, Panel, PanelTitle } from "@/components/ui/primitives";
import { Button } from "@/components/ui/button";
import { Select, Switch } from "@/components/ui/controls";
import { Cover, InstallButton } from "@/components/marketplace/parts";
import { StatusPill } from "@/components/mods/ModCard";
import { CATEGORIES, type MarketItem } from "@/lib/marketplace";
import { localCard, localFacts } from "@/lib/localPacks";
import type { CardInfo } from "@/lib/mods";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";
import { pickFvpackFile } from "@/services/api";
import { REAL_INSTALLS, unlocked, useMarket, type Download, type InstalledMod, type LocalPack, type ModSetting } from "@/stores/marketplace";
import { useApp } from "@/stores/app";

const input =
  "h-9 w-full min-w-[220px] rounded-xl bg-white/[0.06] px-3 text-sm text-white outline-none ring-1 ring-inset ring-white/[0.12] placeholder:text-muted focus:ring-white/40";
const BUILD_NAMES: Record<string, string> = { max: "MAX", astra: "ASTRA", potato: "POTATO", high: "HIGH", mid: "MID", vodka: "VODKA", kelvarok: "KELVAROK" };

/** The key a setting's value names, as people read it (for spotting two mods on one key). */
function keyName(s: ModSetting, value: string): string | null {
  if (s.kind !== "key") return null;
  const c = s.choices.find((x) => x.value === value);
  const name = (c?.label ?? value).trim();
  return name && name.toLowerCase() !== "auto" ? name.toLowerCase() : null;
}

function TextSetting({ value, secret, onSave, label }: { value: string; secret: boolean; onSave: (v: string) => void; label: string }) {
  const [draft, setDraft] = useState(value);
  const [shown, setShown] = useState(false);
  useEffect(() => setDraft(value), [value]);
  const save = () => draft !== value && onSave(draft.trim());
  return (
    <div className="flex items-center gap-2">
      <input
        aria-label={label}
        className={input}
        type={secret && !shown ? "password" : "text"}
        value={draft}
        spellCheck={false}
        autoComplete="off"
        onChange={(e) => setDraft(e.target.value)}
        onBlur={save}
        onKeyDown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
      />
      {secret && (
        <button type="button" className="shrink-0 cursor-pointer text-[12px] text-white/60 hover:text-white" onClick={() => setShown((v) => !v)}>
          {shown ? tr("Hide") : tr("Show")}
        </button>
      )}
    </div>
  );
}

function SettingControl({ mod, s, onSet }: { mod: InstalledMod; s: ModSetting; onSet: (v: string) => void }) {
  const value = mod.values[s.id] ?? s.default;
  if (s.kind === "toggle") return <Switch label={tr(s.label)} checked={value === "on"} onChange={(v) => onSet(v ? "on" : "off")} />;
  if ((s.kind === "key" || s.kind === "choice") && s.choices.length)
    return <Select label={tr(s.label)} className="!w-44" value={value} onChange={onSet} options={s.choices.map((c) => ({ value: c.value, label: tr(c.label) }))} />;
  return <TextSetting label={tr(s.label)} value={value} secret={s.kind === "secret"} onSave={onSet} />;
}

function ModSettings({ mod, keyOwners, menuKey }: { mod: InstalledMod; keyOwners: Map<string, string[]>; menuKey: string }) {
  const setModValue = useMarket((s) => s.setModValue);
  const toast = useApp((s) => s.toast);
  const set = (id: string, v: string) =>
    void setModValue(mod.id, id, v).catch((e) => toast({ kind: "error", title: tr("Setting not saved"), body: e instanceof Error ? e.message : String(e) }));
  return (
    <div className="mt-3 border-t border-white/[0.07] pt-3">
      {mod.settings.map((s) => {
        const k = keyName(s, mod.values[s.id] ?? s.default);
        const others = k ? (keyOwners.get(k) ?? []).filter((x) => x !== `${mod.id}/${s.id}`) : [];
        const onMenu = k && k === menuKey.toLowerCase();
        return (
          <div key={s.id} className="flex items-center justify-between gap-4 py-2">
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2 text-[clamp(13px,1.4vh,15px)] font-medium text-strong">
                {tr(s.label)}
                {s.scope && <Badge tone="muted" title="Shared by every mod that runs on it">{tr("shared")}</Badge>}
                {(others.length > 0 || onMenu) && (
                  <Badge tone="warn">{onMenu ? tr("Same key as the FurrVI menu") : tr("Same key as another mod")}</Badge>
                )}
              </div>
              {s.hint && <div className="mt-0.5 max-w-[70ch] text-[clamp(11.5px,1.2vh,13px)] leading-relaxed text-muted">{tr(s.hint)}</div>}
            </div>
            <div className="shrink-0">
              <SettingControl mod={mod} s={s} onSet={(v) => set(s.id, v)} />
            </div>
          </div>
        );
      })}
      <div className="mt-2 flex items-center gap-2 text-[clamp(11px,1.15vh,12.5px)] text-muted">
        <FolderOpen className="size-3.5" />
        <span className="selectable font-mono">{mod.folder}</span>
      </div>
      <p className="mt-1 text-[clamp(11px,1.15vh,12.5px)] text-muted">{tr("Changes are written into the mod's files the next time you press Play.")}</p>
    </div>
  );
}

const KIND_ICON: Record<string, LucideIcon> = { vehicles: CarFront, clothing: Shirt, emotes: PartyPopper, mods: Puzzle };

/** every key an enabled mod uses, to flag two on one key */
function useKeyOwners() {
  const mods = useMarket((s) => s.mods);
  return useMemo(() => {
    const m = new Map<string, string[]>();
    for (const mod of mods) {
      if (!mod.enabled) continue;
      for (const s of mod.settings) {
        const k = keyName(s, mod.values[s.id] ?? s.default);
        if (k) m.set(k, [...(m.get(k) ?? []), `${mod.id}/${s.id}`]);
      }
    }
    return m;
  }, [mods]);
}

/** Loads the catalog, what this account owns and what is installed, and checks owned items for being in the game
 * already (once per pack). */
export function useMarketLoad() {
  const loadCatalog = useMarket((s) => s.loadCatalog);
  const loadAccess = useMarket((s) => s.loadAccess);
  const loadInstalled = useMarket((s) => s.loadInstalled);
  const loadMods = useMarket((s) => s.loadMods);
  const detectOwned = useMarket((s) => s.detectOwned);
  const ready = useMarket((s) => s.access !== null && s.items.length > 0);
  useEffect(() => {
    void loadCatalog();
    void loadAccess();
    void loadInstalled();
    void loadMods();
  }, [loadCatalog, loadAccess, loadInstalled, loadMods]);
  useEffect(() => {
    if (ready) void loadInstalled().then(detectOwned);
  }, [ready, loadInstalled, detectOwned]);
}

/** A card in the Mods row: a Marketplace item this account installed, or a .fvpack imported from this PC. */
export type MarketEntry = { kind: "market"; item: MarketItem } | { kind: "local"; local: LocalPack };

/** The installed Marketplace items and the imported local packs, as cards for the Mods row (after the built-in ones). */
export function useMarketCards(): { entry: MarketEntry; card: CardInfo }[] {
  const items = useMarket((s) => s.items);
  const downloads = useMarket((s) => s.downloads);
  const local = useMarket((s) => s.local);
  const mods = useMarket((s) => s.mods);
  return useMemo(() => {
    const market = items
      .filter((i) => downloads[i.id]?.state === "installed")
      .map((item) => ({
        entry: { kind: "market", item } as MarketEntry,
        card: {
          id: `market-${item.id}`,
          name: item.name,
          kind: CATEGORIES.find((c) => c.id === item.category)?.label ?? item.category,
          description: item.tagline,
          icon: KIND_ICON[item.category] ?? Store,
          tones: ["#1a1620", "#09080c", "255 255 255"] as [string, string, string],
          art: <Cover item={item} still wide />,
        } as CardInfo,
        isMod: item.category === "mods",
      }));
    const packs = Object.values(local).map((l) => ({
      entry: { kind: "local", local: l } as MarketEntry,
      card: localCard(l, downloads[l.id]) as CardInfo,
      isMod: l.kind === "mods" || l.kind === "mod" || mods.some((m) => m.id === l.id),
    }));
    // mods first, then by name, across both lists
    return [...market, ...packs].sort((a, b) => Number(b.isMod) - Number(a.isMod) || a.card.name.localeCompare(b.card.name));
  }, [items, downloads, local, mods]);
}

/** The card's status pill: on, off, or being imported/reinstalled. */
export function MarketPill({ id }: { id: string }) {
  const off = useMarket((s) => !!s.off[id]);
  const d = useMarket((s) => s.downloads[id]);
  if (d && d.state !== "installed") return <StatusPill tone="checking">{tr("Importing…")}</StatusPill>;
  return <StatusPill tone={off ? "warn" : "ok"}>{off ? tr("Installed · off") : tr("Installed · on")}</StatusPill>;
}

/** a > b for dotted version strings ("1.10" > "1.9"), missing parts reading as 0. */
function cmpVer(a: string, b: string): number {
  const pa = a.split(".").map((x) => parseInt(x, 10) || 0);
  const pb = b.split(".").map((x) => parseInt(x, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

/** The Update button at the right of the panel's head: offered while the catalog's version is newer than the
 * installed one (the pack's sha256 comes with it), then it re-downloads and re-patches like a fresh install.
 * Disabled — greyed, not hidden — while the installed version is the newest or a download runs. */
export function MarketUpdate({ item }: { item: MarketItem }) {
  const d = useMarket((s) => s.downloads[item.id]);
  const install = useMarket((s) => s.install);
  const running = useApp((s) => s.runtime?.running ?? false);
  const adopted = useMarket((s) => !!s.adopted[item.id]);
  const have = d?.state === "installed" ? d.version : null;
  const newer = have !== null && cmpVer(item.version, have) > 0;
  const busy = d?.state === "downloading" || d?.state === "installing";
  const locked = running && item.category !== "mods" && !adopted;
  const title = !newer
    ? have === null
      ? tr("Not installed.")
      : tr("You have the newest version ({0}).", have)
    : busy
      ? tr("Updating…")
      : locked
        ? tr("Close the game first.")
        : tr("Downloads version {0} and patches the game with it.", item.version);
  return (
    <button
      type="button"
      disabled={!newer || busy || locked}
      title={title}
      onClick={() => install(item.id)}
      className={cn(
        "h-7 cursor-pointer rounded-full px-2.5 text-[12px] font-semibold text-white ring-1 ring-inset",
        newer && !busy && !locked ? "bg-sky-500/80 ring-white/25 hover:bg-sky-500" : "bg-white/[0.08] ring-white/10 opacity-40",
      )}
    >
      {newer ? tr("Update to {0}", item.version) : tr("Up to date")}
    </button>
  );
}

/** The Uninstall button at the right of the panel's head, beside the switch: removes the installed files. */
export function MarketUninstall({ id, isMod }: { id: string; isMod: boolean }) {
  const uninstall = useMarket((s) => s.uninstall);
  const running = useApp((s) => s.runtime?.running ?? false);
  const adopted = useMarket((s) => !!s.adopted[id]);
  // a game-file item is in the game's files while it runs: leave it alone until the game is closed
  const locked = running && !isMod && !adopted;
  return (
    <button
      type="button"
      disabled={locked}
      title={locked ? tr("Close the game first.") : undefined}
      onClick={() => uninstall(id)}
      className="h-7 cursor-pointer rounded-full bg-red-500/85 px-2.5 text-[12px] font-semibold text-white hover:bg-red-500 disabled:cursor-not-allowed disabled:opacity-40"
    >
      {tr("Uninstall")}
    </button>
  );
}

/** The on/off switch at the right of the panel's head. */
export function MarketSwitch({ id, isMod }: { id: string; isMod: boolean }) {
  const off = useMarket((s) => !!s.off[id]);
  const setEnabled = useMarket((s) => s.setEnabled);
  const name = useMarket((s) => s.local[id]?.name ?? s.items.find((i) => i.id === id)?.name ?? id);
  const running = useApp((s) => s.runtime?.running ?? false);
  const adopted = useMarket((s) => !!s.adopted[id]);
  // while a job runs (an import, or a local item reinstalling) there is nothing to turn
  const working = useMarket((s) => s.downloads[id]?.state === "installing" || s.downloads[id]?.state === "downloading");
  // a game-file item changes the game's files: only with the game closed (an item already in the game's files only
  // changes the menu's list)
  const locked = running && !isMod && !adopted;
  return <Switch label={tr("{0} on", name)} checked={!off} disabled={locked || working} onChange={(v) => void setEnabled(id, v)} />;
}

/** The panel under the row for an installed Marketplace item: what it is, where it works, and its settings. */
export function MarketDetail({ item }: { item: MarketItem }) {
  const d = useMarket((s) => s.downloads[item.id]);
  const off = useMarket((s) => !!s.off[item.id]);
  const adopted = useMarket((s) => !!s.adopted[item.id]);
  const error = useMarket((s) => s.errors[item.id]);
  const mods = useMarket((s) => s.mods);
  const items = useMarket((s) => s.items);
  const running = useApp((s) => s.runtime?.running ?? false);
  const menuKey = useApp((s) => s.trainer?.menuKey ?? "F4");
  const keyOwners = useKeyOwners();
  const mod = mods.find((m) => m.id === item.id);
  const isMod = item.category === "mods";
  const missing = (mod?.requires ?? []).filter((r) => !mods.some((m) => m.id === r && m.enabled));
  const builds = (mod?.builds ?? item.builds).map((b) => BUILD_NAMES[b.toLowerCase()] ?? b);
  const facts: [string, string][] = [
    [tr("Version"), d?.state === "installed" ? d.version : item.version],
    [tr("Works on"), builds.join(", ") || "—"],
    [tr("Kind"), tr(CATEGORIES.find((c) => c.id === item.category)?.label ?? item.category)],
  ];
  return (
    <>
      <p className="mt-[clamp(14px,1.7vh,20px)] max-w-[80ch] text-[clamp(14px,1.45vh,16px)] leading-relaxed text-soft">{item.description || item.tagline}</p>
      <div className="mt-4 flex flex-wrap gap-x-8 gap-y-2">
        {facts.map(([k, v]) => (
          <div key={k}>
            <div className="label-micro text-[11px] text-white/45">{k}</div>
            <div className="mt-0.5 text-[14px] font-medium text-strong">{v}</div>
          </div>
        ))}
      </div>
      {missing.length > 0 && (
        <div className="mt-3">
          <Badge tone="warn">{tr("Needs {0} on", missing.map((r) => items.find((i) => i.id === r)?.name ?? r).join(", "))}</Badge>
        </div>
      )}
      <p className="mt-3 max-w-[80ch] text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">
        {adopted
          ? tr("Already in your game's files, so FurrVI didn't change them. Off takes it off the FurrVI menu; its files stay as they are.")
          : isMod
            ? off
              ? tr("Off: left out when you press Play.")
              : tr("Loads with the game when you press Play.")
            : off
              ? tr("Off: taken out of the game. Turning it on installs it again.")
              : running
                ? tr("Close the game to turn it off or on.")
                : tr("In the game. Off puts the game's own files back.")}
      </p>
      {error && (
        <div className="mt-2 flex items-start gap-2 text-[12.5px] text-bad">
          <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
          <span className="selectable">{error}</span>
        </div>
      )}
      {mod && mod.settings.length > 0 && <ModSettings mod={mod} keyOwners={keyOwners} menuKey={menuKey} />}
    </>
  );
}

/** The import's progress (the bar and percent of InstallButton), with nothing to press: a local import can't be cancelled. */
function ImportProgress({ d }: { d: Exclude<Download, { state: "installed" }> }) {
  const pct = Math.round(d.progress * 100);
  return (
    <span
      role="progressbar"
      aria-valuenow={pct}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-label={tr("Importing…")}
      className="relative isolate mt-3 inline-flex h-9 shrink-0 items-center justify-center gap-2 overflow-hidden rounded-full bg-white/10 px-4 text-[13px] font-semibold text-white ring-1 ring-inset ring-white/15"
    >
      <span className="absolute inset-y-0 left-0 -z-10 bg-[color-mix(in_srgb,var(--accent)_55%,transparent)] transition-[width] duration-200 ease-linear" style={{ width: `${pct}%` }} />
      <Loader2 className="size-4 animate-spin" />
      {tr("Importing…")} {pct}%
    </span>
  );
}

/** The panel under the row for a .fvpack imported from this PC: version, size, hash, source, progress and errors. */
export function LocalDetail({ local }: { local: LocalPack }) {
  const d = useMarket((s) => s.downloads[local.id]);
  const off = useMarket((s) => !!s.off[local.id]);
  const error = useMarket((s) => s.errors[local.id]);
  const mods = useMarket((s) => s.mods);
  const running = useApp((s) => s.runtime?.running ?? false);
  const menuKey = useApp((s) => s.trainer?.menuKey ?? "F4");
  const keyOwners = useKeyOwners();
  const mod = mods.find((m) => m.id === local.id);
  const isMod = local.kind === "mods" || local.kind === "mod" || !!mod;
  const facts = localFacts(local, d);
  return (
    <>
      <p className="mt-[clamp(14px,1.7vh,20px)] max-w-[80ch] text-[clamp(14px,1.45vh,16px)] leading-relaxed text-soft">{tr("Imported from your computer")}</p>
      <div className="mt-4 flex flex-wrap items-center gap-x-8 gap-y-2">
        <Badge tone="muted">{tr("Local")}</Badge>
        {facts.map(([k, v]) => (
          <div key={k}>
            <div className="label-micro text-[11px] text-white/45">{k}</div>
            <div className="mt-0.5 text-[14px] font-medium text-strong">{v}</div>
          </div>
        ))}
      </div>
      {d && d.state !== "installed" && <ImportProgress d={d} />}
      <p className="mt-3 max-w-[80ch] text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">
        {off
          ? isMod
            ? tr("Off: left out when you press Play.")
            : tr("Off: taken out of the game. Turning it on installs it again.")
          : running
            ? tr("Close the game to turn it off or on.")
            : isMod
              ? tr("Loads with the game when you press Play.")
              : tr("In the game. Off puts the game's own files back.")}
      </p>
      <p className="mt-1 max-w-[80ch] text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">
        {tr("A pack can run code, like a program: only import files you trust.")}
      </p>
      {error && (
        <div className="mt-2 flex items-start gap-2 text-[12.5px] text-bad">
          <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
          <span className="selectable">{error}</span>
        </div>
      )}
      {mod && mod.settings.length > 0 && <ModSettings mod={mod} keyOwners={keyOwners} menuKey={menuKey} />}
    </>
  );
}

function Row({ item, mod, keyOwners, menuKey }: { item: MarketItem; mod?: InstalledMod; keyOwners: Map<string, string[]>; menuKey: string }) {
  const d = useMarket((s) => s.downloads[item.id]);
  const off = useMarket((s) => !!s.off[item.id]);
  const error = useMarket((s) => s.errors[item.id]);
  const setEnabled = useMarket((s) => s.setEnabled);
  const allMods = useMarket((s) => s.mods);
  const items = useMarket((s) => s.items);
  const running = useApp((s) => s.runtime?.running ?? false);
  const [open, setOpen] = useState(false);
  const installed = d?.state === "installed";
  const isMod = item.category === "mods";
  const missing = (mod?.requires ?? []).filter((r) => !allMods.some((m) => m.id === r && m.enabled));
  const builds = (mod?.builds ?? item.builds).map((b) => BUILD_NAMES[b.toLowerCase()] ?? b);
  // a game-file item changes the game's files: only with the game closed
  const lockedByGame = running && !isMod;
  return (
    <div className="rounded-2xl bg-white/[0.03] p-3 ring-1 ring-inset ring-white/[0.07]">
      <div className="flex items-center gap-3">
        <div className="h-12 w-20 shrink-0 overflow-hidden rounded-xl">
          <Cover item={item} still wide />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-2">
            <span className="truncate text-[clamp(14px,1.5vh,16px)] font-semibold text-white">{item.name}</span>
            <Badge tone="muted">{tr(CATEGORIES.find((c) => c.id === item.category)?.label ?? item.category)}</Badge>
            {installed && <Badge tone={off ? "muted" : "ok"}>{off ? tr("Off") : tr("On")}</Badge>}
            {installed && missing.length > 0 && (
              <Badge tone="warn">{tr("Needs {0} on", missing.map((r) => items.find((i) => i.id === r)?.name ?? r).join(", "))}</Badge>
            )}
          </div>
          <div className="mt-0.5 truncate text-[clamp(11.5px,1.2vh,13px)] text-muted">
            {installed ? tr("Version {0}", d.version) : item.tagline}
            {builds.length > 0 && ` · ${tr("Works on {0}", builds.join(", "))}`}
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-3">
          {installed ? (
            <Switch
              label={tr("{0} on", item.name)}
              checked={!off}
              disabled={lockedByGame}
              onChange={(v) => void setEnabled(item.id, v)}
            />
          ) : (
            <InstallButton item={item} size="sm" />
          )}
          {installed && mod && mod.settings.length > 0 && (
            <button
              type="button"
              aria-expanded={open}
              aria-label={tr("Settings")}
              onClick={() => setOpen((v) => !v)}
              className="flex size-8 cursor-pointer items-center justify-center rounded-full text-white/70 hover:bg-white/[0.08] hover:text-white"
            >
              <ChevronDown className={cn("size-4 transition-transform", open && "rotate-180")} />
            </button>
          )}
        </div>
      </div>
      {lockedByGame && installed && <div className="mt-2 text-[12px] text-muted">{tr("Close the game to turn it off or on.")}</div>}
      {!lockedByGame && installed && !isMod && off && (
        <div className="mt-2 text-[12px] text-muted">{tr("Off: taken out of the game. Turning it on installs it again.")}</div>
      )}
      {error && (
        <div className="mt-2 flex items-start gap-2 text-[12.5px] text-bad">
          <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
          <span className="selectable">{error}</span>
        </div>
      )}
      {open && mod && <ModSettings mod={mod} keyOwners={keyOwners} menuKey={menuKey} />}
    </div>
  );
}

/** The Marketplace items this account owns that aren't installed yet, with Install (installed ones are cards in the
 * row above). Nothing shows when every owned item is installed. */
export function MarketMods() {
  const items = useMarket((s) => s.items);
  const access = useMarket((s) => s.access);
  const downloads = useMarket((s) => s.downloads);
  const mods = useMarket((s) => s.mods);
  const importPack = useMarket((s) => s.importPack);
  const toast = useApp((s) => s.toast);
  const menuKey = useApp((s) => s.trainer?.menuKey ?? "F4");
  const keyOwners = useKeyOwners();

  // owned (gifted and claimed, or the FurrVI account), not installed (an install in progress stays here till it's done)
  const shown = useMemo(
    () =>
      items
        .filter((i) => unlocked(access, i.id) && downloads[i.id]?.state !== "installed")
        .sort((a, b) => Number(b.category === "mods") - Number(a.category === "mods") || a.name.localeCompare(b.name)),
    [items, access, downloads],
  );
  const anyInstalled = items.some((i) => downloads[i.id]?.state === "installed");
  // in the launcher the panel keeps its Import button even with nothing to install
  if (access !== null && shown.length === 0 && anyInstalled && !REAL_INSTALLS) return null;

  const pick = async () => {
    const path = await pickFvpackFile();
    if (!path) return;
    try {
      await importPack(path);
    } catch (e) {
      toast({ kind: "error", title: tr("Import failed"), body: e instanceof Error ? e.message : String(e) });
    }
  };

  return (
    <Panel role="region" aria-label={tr("Marketplace items")}>
      <PanelTitle
        icon={<Store />}
        title={tr("From the Marketplace")}
        hint={tr("What you own and haven't installed. Installed items join the row above.")}
        right={
          <Button size="sm" onClick={() => void pick()}>
            <Upload className="size-4" />
            {tr("Import .fvpack")}
          </Button>
        }
      />
      {!REAL_INSTALLS && <p className="mb-3 text-[12.5px] text-muted">{tr("Installs work in the launcher.")}</p>}
      {shown.length === 0 ? (
        <p className="text-[clamp(13px,1.4vh,15px)] text-muted">
          {access === null ? tr("Checking what you own…") : tr("Nothing yet. Items you get on the Marketplace (or as a gift) show here.")}
        </p>
      ) : (
        <div className="flex flex-col gap-2">
          {shown.map((item) => (
            <Row key={item.id} item={item} mod={mods.find((m) => m.id === item.id)} keyOwners={keyOwners} menuKey={menuKey} />
          ))}
        </div>
      )}
    </Panel>
  );
}
