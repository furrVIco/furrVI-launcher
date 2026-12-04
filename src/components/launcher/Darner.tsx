// Darner (TrustNo1's VIctory fork) as a card beside HIGH: Play starts `darner.exe play <game exe>` with only
// DARNER_CACHE_DIR set (src-tauri/src/darner.rs). Its ⋯ menu: Options (settings written into Darner's own
// darner-settings.txt when "Override" is on), Locate darner.exe, Open in Explorer, Pre-compile shaders + pipelines.
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { Cpu, Download, FileDown, FileUp, FolderOpen, FolderSearch, Loader2, MoreHorizontal, Plus, SlidersHorizontal, Trash2 } from "lucide-react";
import { exportMaxSettings, perPc, readMaxSettings } from "@/lib/settingsTransfer";
import { api, isTauri } from "@/services/api";
import { useApp } from "@/stores/app";
import { precompileOnly } from "@/components/launcher/GameControls";
import { PlayGlyph } from "@/components/ui/play-glyph";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Switch } from "@/components/ui/controls";
import { DARNER_ITEMS } from "@/lib/darnerSettings";
import { themedArt } from "@/lib/themes";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

export interface DarnerPrefs {
  exe: string;
  gameExe: string;
  cacheDir: string;
  selected: boolean;
  overrideSettings: boolean;
  settings: Record<string, string>;
  /** frames a second shown with frame generation (0: off) */
  fgCap: number;
}

export interface DarnerInfo {
  prefs: DarnerPrefs;
  exe: string;
  gameExe: string;
  cacheDir: string;
  exeOk: boolean;
  gameOk: boolean;
  settingsFile: string;
  file: [string, string][];
  maxDir: string | null;
  maxVersion: string | null;
  maxJob: { running: boolean; failed: boolean; message: string; received: number; total: number } | null;
}

const EMPTY: DarnerInfo = {
  prefs: { exe: "", gameExe: "", cacheDir: "", selected: false, overrideSettings: false, settings: {}, fgCap: 0 },
  exe: "",
  gameExe: "",
  cacheDir: "",
  exeOk: false,
  gameOk: false,
  settingsFile: "",
  file: [],
  maxDir: null,
  maxVersion: null,
  maxJob: null,
};

const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));

interface DarnerStore {
  info: DarnerInfo | null;
  refresh: () => Promise<void>;
  save: (p: DarnerPrefs) => Promise<boolean>;
  select: (on: boolean) => Promise<void>;
  /** downloads the latest furrVI-max release and follows it until it ends */
  install: () => Promise<void>;
}

export const useDarner = create<DarnerStore>((set, get) => ({
  info: null,
  refresh: async () => {
    if (!isTauri) return set({ info: EMPTY });
    try {
      set({ info: await invoke<DarnerInfo>("darner_get") });
    } catch {
      set({ info: EMPTY });
    }
  },
  save: async (prefs) => {
    if (!isTauri) {
      set({ info: { ...(get().info ?? EMPTY), prefs } });
      return true;
    }
    try {
      set({ info: await invoke<DarnerInfo>("darner_save", { prefs }) });
      return true;
    } catch (e) {
      useApp.getState().toast({ kind: "error", title: tr("Darner settings not saved"), body: errText(e) });
      return false;
    }
  },
  install: async () => {
    const toast = useApp.getState().toast;
    try {
      if (isTauri) await invoke("darner_install");
    } catch (e) {
      toast({ kind: "error", title: tr("MAX download failed"), body: errText(e) });
      return;
    }
    for (;;) {
      await get().refresh();
      const j = get().info?.maxJob;
      if (!j?.running) {
        if (j) toast({ kind: j.failed ? "error" : "ok", title: tr("MAX"), body: j.message });
        return;
      }
      await new Promise((r) => setTimeout(r, 1000));
    }
  },
  select: async (on) => {
    const i = get().info;
    if (!i || i.prefs.selected === on) return;
    await get().save({ ...i.prefs, selected: on });
  },
}));

export function useDarnerInfo() {
  const info = useDarner((s) => s.info);
  const refresh = useDarner((s) => s.refresh);
  useEffect(() => {
    if (!info) void refresh();
  }, [info, refresh]);
  return info;
}

const pill =
  "inline-flex h-[var(--fv-play-h,48px)] w-fit shrink-0 cursor-pointer select-none items-center gap-[calc(var(--fv-play-h,48px)*0.25)] " +
  "rounded-full pl-[calc((var(--fv-play-h,48px)_-_var(--fv-play-disc,36px))/2)] pr-[calc(var(--fv-play-h,48px)*0.5)] font-display " +
  "text-[length:var(--fv-play-t,15px)] font-semibold uppercase tracking-[0.08em] " +
  "transition-[background-color,opacity,transform] duration-200 active:scale-[0.98]";
const disc = "flex size-[var(--fv-play-disc,36px)] shrink-0 items-center justify-center rounded-full";
const discIcon = "size-[var(--fv-play-icon,16px)]";

/** PLAY for Darner (Home shows the shared PlayButton's Close while any game runs). */
export function DarnerPlayButton({ className }: { className?: string }) {
  const info = useDarnerInfo();
  const install = useDarner((s) => s.install);
  const toast = useApp((s) => s.toast);
  const refresh = useApp((s) => s.refreshRuntime);
  const minimize = useApp((s) => s.config?.app.minimize);
  const [busy, setBusy] = useState(false);
  const play = async () => {
    setBusy(true);
    try {
      if (isTauri) await invoke("darner_launch");
      toast({ kind: "info", title: tr("Darner is starting"), body: tr("Its console window opens and minimises once the game starts.") });
      if (minimize === "minimize-on-launch") {
        const { getCurrentWindow } = await import("@tauri-apps/api/window");
        void getCurrentWindow().minimize();
      }
    } catch (e) {
      toast({ kind: "error", title: tr("Launch failed"), body: errText(e) });
    } finally {
      // the game shows up a few seconds later
      setTimeout(() => {
        setBusy(false);
        void refresh();
      }, 4000);
    }
  };
  const job = info?.maxJob;
  if (info && (!info.exeOk || job?.running)) {
    const pct = job?.running && job.total > 0 ? ` ${Math.floor((job.received * 100) / job.total)}%` : "";
    return (
      <button onClick={() => void install()} disabled={!!job?.running} title={tr("Downloads MAX from github.com/furrVIco/furrVI-max")} className={cn(pill, "bg-white text-ink hover:bg-white/90 disabled:cursor-wait disabled:opacity-90", className)}>
        <span className={cn(disc, "bg-ink text-white")}>
          {job?.running ? <Loader2 className={cn(discIcon, "animate-spin")} aria-label={tr("Working")} /> : <Download className={discIcon} strokeWidth={2.25} />}
        </span>
        {job?.running ? tr("Downloading") + pct : tr("Download")}
      </button>
    );
  }
  return (
    <button onClick={() => void play()} disabled={busy} className={cn(pill, "bg-white text-ink hover:bg-white/90 disabled:cursor-wait disabled:opacity-80", className)}>
      <span className={cn(disc, "bg-ink text-white")}>
        {busy ? <Loader2 className={cn(discIcon, "animate-spin")} aria-label={tr("Working")} /> : <PlayGlyph className={cn(discIcon, "scale-[1.15]")} />}
      </span>
      {busy ? tr("Starting") : tr("Play")}
    </button>
  );
}

/** The Darner photo card (same look as MID / HIGH). */
export function DarnerCard({ selected, onSelect }: { selected: boolean; onSelect: () => void }) {
  const theme = useApp((s) => s.config?.app.theme);
  const themed = !!theme && theme !== "night";
  const info = useDarnerInfo();
  const [failed, setFailed] = useState(false);
  const notSet = !!info && !info.exeOk;
  return (
    <div className="group relative h-[var(--fv-card-h)] min-w-0 max-w-[var(--fv-card-w)] flex-1">
      <button
        onClick={onSelect}
        aria-pressed={selected}
        title={notSet ? tr("Not downloaded yet: select it, then Download") : undefined}
        className={cn(
          "relative h-full w-full cursor-pointer overflow-hidden rounded-[var(--fv-card-r)] text-left outline-none",
          "transition-shadow focus-visible:ring-2 focus-visible:ring-white",
          selected ? "ring-2 ring-white" : "ring-1 ring-white/10 hover:ring-white/40",
        )}
      >
        {!failed ? (
          <img
            src={themedArt(theme, "/assets/onboarding-high.webp")}
            alt=""
            draggable={false}
            onError={() => setFailed(true)}
            style={{ filter: (themed ? "var(--art-filter) brightness(1.4) saturate(1.1) " : "") + "hue-rotate(150deg)" }}
            className={cn("theme-art absolute inset-0 h-full w-full object-cover transition-transform duration-500 group-hover:scale-[1.04]", notSet && "opacity-70")}
          />
        ) : (
          <span className="absolute inset-0 bg-white/[0.04]" />
        )}
        {themed ? (
          <span className="absolute inset-0 bg-gradient-to-r from-black/85 from-5% via-black/50 via-45% to-black/0" />
        ) : (
          <span className="absolute inset-0 bg-gradient-to-t from-black/95 from-15% via-black/65 via-50% to-black/0" />
        )}
        <span className={cn("absolute inset-0 bg-black transition-opacity", selected ? "opacity-0" : "opacity-25 group-hover:opacity-10")} />
        {notSet && (
          <span className="absolute left-[var(--fv-card-pad)] top-[var(--fv-card-pad)] rounded-full bg-black/60 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-[0.1em] text-white/85 ring-1 ring-white/15">
            {tr("Not downloaded")}
          </span>
        )}
        <span className="absolute inset-x-0 bottom-0 flex flex-col p-[var(--fv-card-pad)]">
          <span className="flex items-baseline gap-[0.6em]">
            <span className="font-display text-[length:var(--fv-name)] font-semibold leading-none tracking-[-0.02em] text-white">MAX</span>
            <span className="label-micro truncate text-[length:var(--fv-label)] text-white/65">{tr("Darner · DLSS + frame gen")}</span>
          </span>
          <span className="mt-[0.5em] line-clamp-2 text-[length:var(--fv-desc)] leading-snug text-white/70">{tr("TrustNo1's Darner with its tuned play profile.")}</span>
        </span>
      </button>
      <DarnerMenu className="absolute right-[0.7em] top-[0.7em] z-10" />
    </div>
  );
}

async function pickExe(title: string, defaultPath?: string): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ title, multiple: false, defaultPath, filters: [{ name: "exe", extensions: ["exe"] }] });
  return typeof r === "string" ? r : null;
}

function DarnerMenu({ className }: { className?: string }) {
  const info = useDarnerInfo();
  const save = useDarner((s) => s.save);
  const [open, setOpen] = useState(false);
  const [options, setOptions] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);
  const item = "flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] text-white/85 transition-colors hover:bg-white/[0.08] disabled:cursor-not-allowed disabled:opacity-40";
  const act = (f: () => void) => (e: React.MouseEvent) => {
    e.stopPropagation();
    setOpen(false);
    f();
  };
  return (
    <div ref={ref} className={cn("relative", className)}>
      <button
        type="button"
        aria-label={tr("{0} build options", "MAX")}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={(e) => {
          e.stopPropagation();
          setOpen((o) => !o);
        }}
        className="flex size-[var(--fv-check,26px)] items-center justify-center rounded-full bg-black/55 text-white/85 ring-1 ring-white/15 backdrop-blur transition-colors hover:bg-black/75 hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white"
      >
        <MoreHorizontal className="size-[60%]" />
      </button>
      {open && (
        <div role="menu" className="absolute bottom-[calc(100%+6px)] right-0 z-30 w-60 rounded-xl bg-[#14111c]/95 p-1 shadow-2xl ring-1 ring-white/10 backdrop-blur-xl">
          <button role="menuitem" type="button" className={item} onClick={act(() => setOptions(true))}>
            <SlidersHorizontal className="size-4 text-white/60" />
            {tr("Options…")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={item}
            title={tr("Pick darner.exe")}
            onClick={act(async () => {
              const p = await pickExe(tr("Locate darner.exe"), info?.exe || undefined);
              if (p && info) await save({ ...info.prefs, exe: p });
            })}
          >
            <FolderSearch className="size-4 text-white/60" />
            {tr("Locate…")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={item}
            disabled={!info?.exeOk}
            onClick={act(() => info && void api.openPath(info.exe).catch((err) => useApp.getState().toast({ kind: "error", title: tr("Could not open the folder"), body: errText(err) })))}
          >
            <FolderOpen className="size-4 text-white/60" />
            {tr("Open in Explorer")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={item}
            disabled={!info}
            title={tr("Darner settings, Override and the FPS cap from a file (paths stay this PC's)")}
            onClick={act(async () => {
              const m = await readMaxSettings();
              // this PC's own lines (its graphics card, paths) stay; the file's settings replace the rest
              const mine = Object.fromEntries(Object.entries(info?.prefs.settings ?? {}).filter(([k, v]) => perPc(k, v)));
              if (m && info && (await save({ ...info.prefs, ...m, settings: { ...mine, ...m.settings } })))
                useApp.getState().toast({ kind: "ok", title: tr("{0} settings imported", "MAX"), body: m.overrideSettings ? tr("Override is on: written into darner-settings.txt.") : tr("Override is off: turn it on in Options to use the imported Darner settings.") });
            })}
          >
            <FileDown className="size-4 text-white/60" />
            {tr("Import settings…")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={item}
            disabled={!info}
            title={tr("Saves MAX's Darner settings, Override and the FPS cap to a file you can share")}
            onClick={act(() => {
              if (!info) return;
              // nothing set in Options yet: what Darner uses now
              const settings = Object.keys(info.prefs.settings).length ? info.prefs.settings : Object.fromEntries(info.file.filter(([k]) => k !== "DARNER_MENU_SETTINGS_VERSION"));
              void exportMaxSettings({ overrideSettings: info.prefs.overrideSettings, settings, fgCap: info.prefs.fgCap });
            })}
          >
            <FileUp className="size-4 text-white/60" />
            {tr("Export settings…")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={item}
            disabled={!!info?.maxJob?.running}
            title={tr("Downloads the latest release of github.com/furrVIco/furrVI-max")}
            onClick={act(() => void useDarner.getState().install())}
          >
            <Download className="size-4 text-white/60" />
            {info?.maxVersion ? tr("Update MAX ({0})", info.maxVersion) : tr("Download MAX")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={item}
            disabled={!info?.exeOk}
            title={tr("darner preload: every shader, then the pipelines your runs wrote down, into the pipeline library")}
            onClick={act(() => void precompileOnly("darner", "MAX"))}
          >
            <Cpu className="size-4 text-white/60" />
            {tr("Pre-compile shaders + pipelines")}
          </button>
        </div>
      )}
      {options && info && <DarnerOptions info={info} onClose={() => setOptions(false)} />}
    </div>
  );
}

const UNSET = "__unset__";
const EMPTY_VALUE = "__empty__";
const field = "h-9 w-full rounded-lg bg-white/[0.06] px-3 text-[13px] text-strong ring-1 ring-inset ring-white/[0.12] outline-none focus:ring-white/40";

/** Every F1 row plus any DARNER_ flag. Rows left at "Darner's choice" are not written; with Override on, the rest replace Darner's lines at every start. */
function DarnerOptions({ info, onClose }: { info: DarnerInfo; onClose: () => void }) {
  const save = useDarner((s) => s.save);
  const fileMap = Object.fromEntries(info.file);
  const [p, setP] = useState<DarnerPrefs>(() => {
    const prefs = { ...info.prefs, settings: { ...info.prefs.settings } };
    // the first time: start from what Darner uses now
    if (Object.keys(prefs.settings).length === 0) for (const [k, v] of info.file) if (k !== "DARNER_MENU_SETTINGS_VERSION") prefs.settings[k] = v;
    return prefs;
  });
  const [busy, setBusy] = useState(false);
  const [newKey, setNewKey] = useState("");
  const [newVal, setNewVal] = useState("");
  const known = new Set(DARNER_ITEMS.map((i) => i.key));
  // frame generation's multiplier as the next start reads it (DARNER_MENU_FRAMEGEN: 0 off, 1 = 2x, 2 to 6 = that many)
  const fgRow = p.overrideSettings && "DARNER_MENU_FRAMEGEN" in p.settings ? p.settings.DARNER_MENU_FRAMEGEN : fileMap.DARNER_MENU_FRAMEGEN;
  const fgN = Number.parseInt(fgRow ?? "", 10);
  const fgTimes = fgN === 1 ? 2 : fgN >= 2 && fgN <= 6 ? fgN : 1;
  const cap = p.fgCap || 0;
  const extra = Object.keys(p.settings).filter((k) => !known.has(k)).sort();
  const set = (k: string, v: string | null) =>
    setP((o) => {
      const s = { ...o.settings };
      if (v === null) delete s[k];
      else s[k] = v;
      return { ...o, settings: s };
    });

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      wide
      title={tr("MAX options (Darner)")}
      description={
        <span className="text-[12.5px]">
          {tr("Written into Darner's own settings file, the one its F1 menu saves and every start reads:")} <code className="text-white/80">{info.settingsFile}</code>
        </span>
      }
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            {tr("Cancel")}
          </Button>
          <Button
            variant="primary"
            loading={busy}
            onClick={async () => {
              setBusy(true);
              const ok = await save(p);
              setBusy(false);
              if (ok) {
                useApp.getState().toast({ kind: "ok", title: tr("Darner options saved"), body: p.overrideSettings ? tr("Written into darner-settings.txt; applied again before every start and pre-compile.") : tr("Override is off: Darner keeps its own F1 settings.") });
                onClose();
              }
            }}
          >
            {tr("Save")}
          </Button>
        </>
      }
    >
      <div className="max-h-[62vh] space-y-5 overflow-y-auto pr-1 text-sm">
        <div className="flex items-start justify-between gap-4 rounded-xl bg-white/[0.04] p-3 ring-1 ring-white/10">
          <div>
            <div className="font-semibold text-strong">{tr("Override Darner's settings")}</div>
            <div className="mt-1 text-[12.5px] text-soft">
              {tr("On: the values below replace the matching lines in darner-settings.txt before every start and pre-compile (the file is backed up as darner-settings.txt.before-launcher). Rows at \"Darner's choice\" are left alone. Off: the file is never touched and F1 decides.")}
            </div>
          </div>
          <Switch checked={p.overrideSettings} onChange={(v) => setP({ ...p, overrideSettings: v })} label="Override Darner's settings" />
        </div>

        <div className="flex items-start justify-between gap-4 rounded-xl bg-white/[0.04] p-3 ring-1 ring-white/10">
          <div>
            <div className="font-semibold text-strong">{tr("FPS cap (with frame gen)")}</div>
            <div className="mt-1 text-[12.5px] text-soft">
              {cap > 0
                ? fgTimes > 1
                  ? tr("Frame generation ({0}x) shows {1} fps; the game renders {2}. Replaces Darner's own frame rate cap.", fgTimes, cap, Math.round((cap / fgTimes) * 10) / 10)
                  : tr("Frame generation is off: the game is capped at {0} fps. Replaces Darner's own frame rate cap.", cap)
                : tr("The frames you see, frame generation's included. Empty or 0: Darner's own frame rate cap (F1) applies.")}
            </div>
          </div>
          <input
            className={cn(field, "w-24 text-right")}
            inputMode="numeric"
            placeholder={tr("Off")}
            aria-label={tr("FPS cap (with frame gen)")}
            value={cap > 0 ? String(cap) : ""}
            onChange={(e) => {
              const n = Number.parseInt(e.target.value.replace(/\D/g, ""), 10);
              setP({ ...p, fgCap: Number.isFinite(n) ? Math.min(n, 1000) : 0 });
            }}
          />
        </div>

        <section className="space-y-2">
          <h3 className="label-micro text-white/60">{tr("Paths")}</h3>
          {(
            [
              ["exe", "darner.exe", info.exe],
              ["gameExe", "game_scarlett_master.exe", info.gameExe],
              ["cacheDir", "DARNER_CACHE_DIR", info.cacheDir],
            ] as const
          ).map(([k, label, now]) => (
            <label key={k} className="grid grid-cols-[180px_1fr] items-center gap-3">
              <span className="text-[13px] text-soft">{label}</span>
              <input className={field} value={p[k] || now} onChange={(e) => setP({ ...p, [k]: e.target.value })} />
            </label>
          ))}
        </section>

        <section className="space-y-2">
          <h3 className="label-micro text-white/60">{tr("Settings (Darner's F1 menu)")}</h3>
          {DARNER_ITEMS.map((it) => {
            const has = it.key in p.settings;
            const v = p.settings[it.key];
            const now = fileMap[it.key];
            const sel = !has ? UNSET : v === "" ? EMPTY_VALUE : v;
            const choices = it.values.map(([val, label]) => [val === "" ? EMPTY_VALUE : val, label] as [string, string]);
            if (has && v !== "" && !choices.some(([c]) => c === v)) choices.push([v, v]);
            return (
              <div key={it.key} className="grid grid-cols-[180px_1fr] items-center gap-3">
                <span className="text-[13px] text-soft" title={it.key}>
                  {it.label}
                </span>
                {it.values.length ? (
                  <select className={field} value={sel} onChange={(e) => set(it.key, e.target.value === UNSET ? null : e.target.value === EMPTY_VALUE ? "" : e.target.value)}>
                    <option value={UNSET}>{tr("Darner's choice")}{now !== undefined ? ` (${now || tr("unset")})` : ""}</option>
                    {choices.map(([c, label]) => (
                      <option key={c} value={c}>
                        {label || tr("Off / unset")}
                      </option>
                    ))}
                  </select>
                ) : (
                  <input className={field} value={v ?? ""} placeholder={now ?? tr("Darner's choice")} onChange={(e) => set(it.key, e.target.value === "" ? null : e.target.value)} />
                )}
              </div>
            );
          })}
        </section>

        <section className="space-y-2">
          <h3 className="label-micro text-white/60">{tr("Other DARNER_ flags")}</h3>
          {extra.map((k) => (
            <div key={k} className="grid grid-cols-[1fr_1fr_auto] items-center gap-2">
              <code className="truncate text-[12.5px] text-white/80">{k}</code>
              <input className={field} value={p.settings[k]} placeholder={tr("empty = unset")} onChange={(e) => set(k, e.target.value)} />
              <button type="button" aria-label={tr("Remove")} className="rounded-lg p-2 text-white/60 hover:bg-white/10" onClick={() => set(k, null)}>
                <Trash2 className="size-4" />
              </button>
            </div>
          ))}
          <div className="grid grid-cols-[1fr_1fr_auto] items-center gap-2">
            <input className={field} value={newKey} placeholder="DARNER_…" onChange={(e) => setNewKey(e.target.value.toUpperCase())} />
            <input className={field} value={newVal} placeholder={tr("value")} onChange={(e) => setNewVal(e.target.value)} />
            <button
              type="button"
              aria-label={tr("Add")}
              disabled={!/^DARNER_[A-Z0-9_]+$/.test(newKey)}
              className="rounded-lg p-2 text-white/80 hover:bg-white/10 disabled:opacity-30"
              onClick={() => {
                set(newKey, newVal);
                setNewKey("");
                setNewVal("");
              }}
            >
              <Plus className="size-4" />
            </button>
          </div>
        </section>
      </div>
    </Dialog>
  );
}
