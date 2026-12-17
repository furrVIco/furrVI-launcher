// Darner (TrustNo1's VIctory fork) as a card beside HIGH: Play starts `darner.exe play <game exe>` with only
// DARNER_CACHE_DIR set (src-tauri/src/darner.rs). Its ⋯ menu: Options (settings written into Darner's own
// darner-settings.txt when "Override" is on), Locate darner.exe, Open in Explorer, Pre-compile shaders + pipelines.
import { ArchiveItem } from "@/components/launcher/Archive";
import { useEffect, useRef, useState, type ComponentProps } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { Cpu, Download, FileDown, FileUp, FolderOpen, FolderSearch, Loader2, MoreHorizontal, Plus, ChevronDown, SlidersHorizontal, Trash2 } from "lucide-react";
import { exportMaxSettings, perPc, readMaxSettings } from "@/lib/settingsTransfer";
import { api, isTauri } from "@/services/api";
import { useApp } from "@/stores/app";
import { precompileOnly } from "@/components/launcher/GameControls";
import { PlayGlyph } from "@/components/ui/play-glyph";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Select } from "@/components/ui/controls";
import { DARNER_ITEMS, type DarnerItem } from "@/lib/darnerSettings";
import { Group, Row, Stacked, Toggle } from "@/components/launcher/SettingsForm";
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
  /** skip the title's intro movies (DARNER_SKIP_TO_IIS=1) */
  skipIntro: boolean;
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
  maxJob: {
    running: boolean;
    failed: boolean;
    message: string;
    received: number;
    total: number;
  } | null;
}

const EMPTY: DarnerInfo = {
  prefs: {
    exe: "",
    gameExe: "",
    cacheDir: "",
    selected: false,
    overrideSettings: false,
    settings: {},
    fgCap: 0,
    skipIntro: false,
  },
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

/** `v1.2.10` → [1, 2, 10]; newer(a, b): a is a later version than b */
const parts = (v: string) =>
  v
    .replace(/^v/i, "")
    .split(/[.-]/)
    .map((x) => parseInt(x, 10) || 0);
export function newer(a: string, b: string): boolean {
  const [x, y] = [parts(a), parts(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  }
  return false;
}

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
      useApp.getState().toast({
        kind: "error",
        title: tr("Darner settings not saved"),
        body: errText(e),
      });
      return false;
    }
  },
  install: async () => {
    const toast = useApp.getState().toast;
    try {
      if (isTauri) await invoke("darner_install");
    } catch (e) {
      toast({
        kind: "error",
        title: tr("MAX download failed"),
        body: errText(e),
      });
      return;
    }
    for (;;) {
      await get().refresh();
      const j = get().info?.maxJob;
      if (!j?.running) {
        if (j)
          toast({
            kind: j.failed ? "error" : "ok",
            title: tr("MAX"),
            body: j.message,
          });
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
      toast({
        kind: "info",
        title: tr("Darner is starting"),
        body: tr("Its console window opens and minimises once the game starts."),
      });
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
      <button
        onClick={() => void install()}
        disabled={!!job?.running}
        title={tr("Downloads MAX from github.com/furrVIco/furrVI-max")}
        className={cn(pill, "bg-white text-ink hover:bg-white/90 disabled:cursor-wait disabled:opacity-90", className)}
      >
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
            src={themedArt(theme, "/assets/onboarding-high.webp", "max")}
            alt=""
            draggable={false}
            onError={() => setFailed(true)}
            style={{
              filter: (themed ? "var(--art-filter) brightness(1.4) saturate(1.1) " : "") + "hue-rotate(150deg)",
            }}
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
  const r = await open({
    title,
    multiple: false,
    defaultPath,
    filters: [{ name: "exe", extensions: ["exe"] }],
  });
  return typeof r === "string" ? r : null;
}

function DarnerMenu({ className }: { className?: string }) {
  const info = useDarnerInfo();
  const save = useDarner((s) => s.save);
  const [open, setOpen] = useState(false);
  // the latest furrVI-max release, asked when the menu opens: "Update MAX" only when the installed one is behind it
  const [latest, setLatest] = useState<string | null>(null);
  useEffect(() => {
    if (!open || !isTauri) return;
    let live = true;
    invoke<string | null>("darner_max_latest").then(
      (t) => live && setLatest(t ?? null),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [open]);
  const behind = !!(info?.maxVersion && latest && newer(latest, info.maxVersion));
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
            onClick={act(
              () =>
                info &&
                void api.openPath(info.exe).catch((err) =>
                  useApp.getState().toast({
                    kind: "error",
                    title: tr("Could not open the folder"),
                    body: errText(err),
                  }),
                ),
            )}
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
              if (
                m &&
                info &&
                (await save({
                  ...info.prefs,
                  ...m,
                  settings: { ...mine, ...m.settings },
                }))
              )
                useApp.getState().toast({
                  kind: "ok",
                  title: tr("{0} settings imported", "MAX"),
                  body: m.overrideSettings ? tr("Override is on: written into darner-settings.txt.") : tr("Override is off: turn it on in Options to use the imported Darner settings."),
                });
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
              void exportMaxSettings({
                overrideSettings: info.prefs.overrideSettings,
                settings,
                fgCap: info.prefs.fgCap,
              });
            })}
          >
            <FileUp className="size-4 text-white/60" />
            {tr("Export settings…")}
          </button>
          {(!info?.maxVersion || behind) && (
            <button
              role="menuitem"
              type="button"
              className={item}
              disabled={!!info?.maxJob?.running}
              title={tr("Downloads the latest release of github.com/furrVIco/furrVI-max")}
              onClick={act(() => void useDarner.getState().install())}
            >
              <Download className="size-4 text-white/60" />
              {info?.maxVersion ? tr("Update MAX ({0} → {1})", info.maxVersion, latest ?? "") : tr("Download MAX")}
            </button>
          )}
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
          <ArchiveItem build="max" className={item} onDone={() => setOpen(false)} />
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
/** MAX's F1 rows in cards, as ASTRA's options are laid out; every other row sits under Advanced → Renderer. */
const DARNER_GROUPS: [string, string[]][] = [
  ["Picture", ["DARNER_MENU_PRESET", "DARNER_MENU_RES", "DARNER_MENU_S_RES", "DARNER_MENU_CONSOLE", "DARNER_MENU_S_OUT", "DARNER_MENU_DLSS", "DARNER_DLSS_PRESET", "DARNER_MENU_RT", "DARNER_TEXTURE_QUALITY", "DARNER_FULLSCREEN", "DARNER_HDR"]],
  ["Frames", ["DARNER_ADVISOR", "DARNER_MENU_FRAMEGEN", "DARNER_MENU_FG_TYPE", "DARNER_MOVIE_GATE", "DARNER_MFG_UNLOCKER", "DARNER_FORCE_MFG_RTX40"]],
  ["On-screen stats", ["DARNER_FPS_LINE", "DARNER_HUD_SIDE", "DARNER_PANEL", "DARNER_PANEL_SEE", "DARNER_PANEL_FPS", "DARNER_PANEL_GAME", "DARNER_PANEL_PICTURE", "DARNER_PANEL_GPU", "DARNER_PANEL_MEMORY", "DARNER_PANEL_CPU", "DARNER_PANEL_SPECS", "DARNER_PANEL_GRAPHS", "DARNER_PANEL_COST"]],
  ["Controls", ["DARNER_CONTROLS", "DARNER_MOUSE_CAPTURE", "DARNER_MNK", "DARNER_VEHICLE_AUTO_CENTER", "DARNER_KEY_STICK_MENU", "DARNER_IME_ENGLISH"]],
];
const GROUPED = new Set(DARNER_GROUPS.flatMap(([, k]) => k));
const ITEM: Record<string, DarnerItem> = Object.fromEntries(DARNER_ITEMS.map((i) => [i.key, i]));

/** One F1 row: its name, and a menu whose first choice leaves it to Darner (the file's value in brackets). */
function DarnerRow({ it, has, v, now, set }: { it: DarnerItem; has: boolean; v: string | undefined; now: string | undefined; set: (k: string, v: string | null) => void }) {
  const sel = !has ? UNSET : v === "" ? EMPTY_VALUE : (v as string);
  const choices = it.values.filter(([val]) => !(it.key === "DARNER_MENU_S_OUT" && val === "4k")).map(([val, label]) => [val === "" ? EMPTY_VALUE : val, label] as [string, string]);
  if (has && v && !choices.some(([c]) => c === v)) choices.push([v, v]);
  // The two resolution rows take any size: the presets are suggestions, the field is free.
  const free = it.key === "DARNER_MENU_RES" || it.key === "DARNER_MENU_S_RES";
  return (
    <Row label={it.label} hint={it.key} strong={has}>
      {free ? (
        <div className="flex w-full min-w-0 items-center justify-end gap-2">
          <Select
            label={it.label}
            className="min-w-0 flex-1"
            value={sel}
            onChange={(nv) => set(it.key, nv === UNSET ? null : nv === EMPTY_VALUE ? "" : nv)}
            options={[
              { value: UNSET, label: tr("Darner's choice") + (now !== undefined ? ` (${now || tr("unset")})` : "") },
              ...choices.map(([c, label]) => ({ value: c, label: label || tr("Off / unset") })),
            ]}
          />
          <input
            className={cn(field, "w-[120px] shrink-0")}
            value={v ?? ""}
            placeholder={now ?? tr("Darner's choice")}
            aria-label={tr("Custom value for {0}", it.label)}
            onChange={(e) => set(it.key, e.target.value === "" ? null : e.target.value)}
          />
        </div>
      ) : it.values.length ? (
        <Select
          label={it.label}
          className="w-full min-w-0"
          value={sel}
          onChange={(nv) => set(it.key, nv === UNSET ? null : nv === EMPTY_VALUE ? "" : nv)}
          options={[
            { value: UNSET, label: tr("Darner's choice") + (now !== undefined ? ` (${now || tr("unset")})` : "") },
            ...choices.map(([c, label]) => ({ value: c, label: label || tr("Off / unset") })),
          ]}
        />
      ) : (
        <input className={field} value={v ?? ""} placeholder={now ?? tr("Darner's choice")} onChange={(e) => set(it.key, e.target.value === "" ? null : e.target.value)} />
      )}
    </Row>
  );
}

function DarnerOptions({ info, onClose, inline }: { info: DarnerInfo; onClose: () => void; inline?: boolean }) {
  const Shell = inline ? InlineShell : Dialog;
  const save = useDarner((s) => s.save);
  const fileMap = Object.fromEntries(info.file);
  const [p, setP] = useState<DarnerPrefs>(() => {
    const prefs = { ...info.prefs, settings: { ...info.prefs.settings } };
    // the first time: start from what Darner uses now
    if (Object.keys(prefs.settings).length === 0) for (const [k, v] of info.file) if (k !== "DARNER_MENU_SETTINGS_VERSION") prefs.settings[k] = v;
    return prefs;
  });
  const [busy, setBusy] = useState(false);
  // inline (the Graphics page) saves each change by itself, half a second after the last one, one save at a time,
  // and what is left when the page closes
  const [saved, setSaved] = useState(false);
  const latest = useRef(p);
  latest.current = p;
  const sent = useRef(JSON.stringify(p));
  const saving = useRef(Promise.resolve());
  const autoSave = () => {
    saving.current = saving.current.then(async () => {
      const now = latest.current;
      const json = JSON.stringify(now);
      if (json === sent.current) return;
      sent.current = json;
      setBusy(true);
      const ok = await save(now);
      setBusy(false);
      setSaved(ok);
    });
  };
  useEffect(() => {
    if (!inline || JSON.stringify(p) === sent.current) return;
    const t = setTimeout(autoSave, 500);
    return () => clearTimeout(t);
  }, [p, inline]);
  useEffect(() => () => void (inline && autoSave()), [inline]);
  const [newKey, setNewKey] = useState("");
  const [newVal, setNewVal] = useState("");
  const [advanced, setAdvanced] = useState(false);
  const known = new Set(DARNER_ITEMS.map((i) => i.key));
  // frame generation's multiplier as the next start reads it (DARNER_MENU_FRAMEGEN: 0 off, 1 = 2x, 2 to 6 = that many)
  const fgRow = p.overrideSettings && "DARNER_MENU_FRAMEGEN" in p.settings ? p.settings.DARNER_MENU_FRAMEGEN : fileMap.DARNER_MENU_FRAMEGEN;
  const fgN = Number.parseInt(fgRow ?? "", 10);
  const fgTimes = fgN === 1 ? 2 : fgN >= 2 && fgN <= 6 ? fgN : 1;
  const cap = p.fgCap || 0;
  const extra = Object.keys(p.settings)
    .filter((k) => !known.has(k))
    .sort();
  const set = (k: string, v: string | null) =>
    setP((o) => {
      const s = { ...o.settings };
      if (v === null) delete s[k];
      else s[k] = v;
      return { ...o, settings: s };
    });

  return (
    <Shell
      open
      onOpenChange={(o) => !o && onClose()}
      wide
      title={tr("MAX options")}
      description={
        <span className="text-[12.5px]" title={info.settingsFile}>
          {tr("Saved to Darner's F1 settings.")}
        </span>
      }
      footer={
        inline ? (
          <span className="flex h-5 items-center text-xs text-muted">{busy ? tr("Saving…") : saved ? tr("Saved") : null}</span>
        ) : (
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
                useApp.getState().toast({ kind: "ok", title: tr("MAX options saved"), body: p.overrideSettings ? tr("Used from the next start.") : tr("Darner keeps its own F1 settings.") });
                onClose();
              }
            }}
          >
            {tr("Save")}
          </Button>
        </>
        )
      }
    >
      <div className={cn("space-y-4 text-sm", !inline && "max-h-[62vh] overflow-y-auto pr-1")}>
        <Group title="Launcher">
          <Toggle
            label="Override Darner's settings"
            hint={'On: the values below replace the matching lines in darner-settings.txt before every start and pre-compile (backed up as darner-settings.txt.before-launcher). Rows at "Darner\'s choice" are left alone. Off: F1 decides.'}
            checked={p.overrideSettings}
            onChange={(v) => setP({ ...p, overrideSettings: v })}
          />
          <Row
            label="FPS cap"
            hint={
              cap > 0 && fgTimes > 1
                ? tr("Frame generation ({0}x) shows {1} fps; the game renders {2}.", fgTimes, cap, Math.round((cap / fgTimes) * 10) / 10)
                : "The frames you see, frame generation's included. Empty: no cap."
            }
          >
            <input
              className={cn(field, "text-right")}
              inputMode="numeric"
              placeholder={tr("Off")}
              aria-label={tr("FPS cap")}
              value={cap > 0 ? String(cap) : ""}
              onChange={(e) => {
                const n = Number.parseInt(e.target.value.replace(/\D/g, ""), 10);
                setP({ ...p, fgCap: Number.isFinite(n) ? Math.min(n, 1000) : 0 });
              }}
            />
          </Row>
          <Toggle
            label="Skip intro movies"
            hint="Starts past the opening scenes: the game plays them at 100× speed instead (DARNER_SKIP_TO_IIS=1). Off by default; never use Darner's 'all' value."
            checked={p.skipIntro}
            onChange={(v) => setP({ ...p, skipIntro: v })}
          />
        </Group>

        <div className={cn("space-y-4", !p.overrideSettings && "opacity-50")}>
          {DARNER_GROUPS.map(([title, keys]) => (
            <Group key={title} title={title}>
              {keys.map((k) => {
                const it = ITEM[k];
                return it ? <DarnerRow key={k} it={it} has={k in p.settings} v={p.settings[k]} now={fileMap[k]} set={set} /> : null;
              })}
            </Group>
          ))}
        </div>

        <div>
          <button type="button" onClick={() => setAdvanced((a) => !a)} className="flex cursor-pointer items-center gap-1.5 text-[13px] text-muted hover:text-white">
            <ChevronDown className={cn("h-4 w-4 transition-transform", advanced && "rotate-180")} /> {tr("Advanced")}
          </button>
          {advanced && (
            <div className="mt-3 grid items-start gap-4">
              <Group title="Renderer">
                {DARNER_ITEMS.filter((it) => !GROUPED.has(it.key) && it.key !== "DARNER_MENU_FPS").map((it) => (
                  <DarnerRow key={it.key} it={it} has={it.key in p.settings} v={p.settings[it.key]} now={fileMap[it.key]} set={set} />
                ))}
              </Group>
              <Group title="Paths">
                {(
                  [
                    ["exe", "darner.exe", info.exe],
                    ["gameExe", "game_scarlett_master.exe", info.gameExe],
                    ["cacheDir", "Cache folder", info.cacheDir],
                  ] as const
                ).map(([k, label, now]) => (
                  <Stacked key={k} label={label}>
                    <input className={field} value={p[k] || now} onChange={(e) => setP({ ...p, [k]: e.target.value })} />
                  </Stacked>
                ))}
              </Group>
              <Group title="Other DARNER_ flags">
                {extra.map((k) => (
                  <div key={k} className="grid grid-cols-[1fr_1fr_auto] items-center gap-2 py-1.5">
                    <code className="truncate text-[12.5px] text-white/80">{k}</code>
                    <input className={field} value={p.settings[k]} placeholder={tr("empty = unset")} onChange={(e) => set(k, e.target.value)} />
                    <button type="button" aria-label={tr("Remove")} className="rounded-lg p-2 text-white/60 hover:bg-white/10" onClick={() => set(k, null)}>
                      <Trash2 className="size-4" />
                    </button>
                  </div>
                ))}
                <div className="grid grid-cols-[1fr_1fr_auto] items-center gap-2 py-1.5">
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
              </Group>
            </div>
          )}
        </div>
      </div>
    </Shell>
  );
}

/** The dialog's content on a page: its description, the rows, its buttons under them. */
function InlineShell({ description, footer, children }: ComponentProps<typeof Dialog>) {
  return (
    <div>
      {description && <div className="mb-3 text-soft">{description}</div>}
      {children}
      <div className="mt-4 flex justify-end gap-2">{footer}</div>
    </div>
  );
}

/** MAX's settings on the Graphics page (the same as its card's ⋯ → Options), saved as they change. */
export function DarnerGraphicsPanel() {
  const info = useDarnerInfo();
  if (!info) return <p className="text-sm text-muted">{tr("Loading…")}</p>;
  return <DarnerOptions info={info} inline onClose={() => {}} />;
}
