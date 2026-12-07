// ASTRA: the larp build (github.com/gamingwithhomie/larp) as a card beside MAX. Play starts
// `larp.exe run <game exe> --execute --console …` with the LARP_* settings (src-tauri/src/astra.rs); its output
// goes to a log in ASTRA's folder. Its ⋯ menu: Options, Locate larp.exe, Open in Explorer, Import/Export settings, Download/Update, Pre-compile pipelines.
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { Cpu, Download, FileDown, FileUp, FolderOpen, FolderSearch, Loader2, MoreHorizontal, SlidersHorizontal } from "lucide-react";
import { exportAstraSettings, readAstraSettings } from "@/lib/settingsTransfer";
import { api, isTauri } from "@/services/api";
import { useApp } from "@/stores/app";
import { precompileOnly } from "@/components/launcher/GameControls";
import { newer } from "@/components/launcher/Darner";
import { PlayGlyph } from "@/components/ui/play-glyph";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Switch } from "@/components/ui/controls";
import { themedArt } from "@/lib/themes";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

export interface AstraPrefs {
  exe: string;
  gameExe: string;
  root: string;
  selected: boolean;
  rt: boolean;
  frameGen: boolean;
  /** off, 2x, 3x, 4x */
  frameGeneration: string;
  /** dlss, fsr, mvfg (larp's own, any card, up to 4x) or ditto (DittoSR's, 2x) */
  frameGenerator: string;
  /** dlss, fsr, dittosr or off */
  upscaler: string;
  /** DittoSR's sharpness, 0 to 1 ("" = 0.6) */
  dittoSharpness?: string;
  /** DittoSR's frame weight, 0.25 to 4 ("" = 2.0) */
  dittoFrameWeight?: string;
  reflex: string;
  controls: string;
  /** "" = larp's default */
  sharpening: string;
  hdr: boolean;
  console: "series-s" | "series-x";
  resolution: string;
  upscalerScale: string;
  frameRate: number;
  /** more LARP_ settings for test runs, `LARP_NAME=value; …` */
  extraEnv?: string;
  /** pre-compile by itself in the background when the ASTRA build changes (default on) */
  autoPrecompile?: boolean;
  /** LARP_TEXTURE_DETAIL: "" (larp's F10 value), full, 1 level down, 2 levels down */
  textureDetail?: string;
  /** limit frame-time spikes: larp's pipeline wait budget (8 ms) and quad variants without waiting */
  limitSpikes?: boolean;
  /** LARP_DISPLAY_MODE: "" (larp's F10 value), windowed, borderless, fullscreen (larp's is borderless) */
  displayMode?: string;
}

/** The larp cards: ASTRA and POTATO (the same code, each with its own build, folder and settings). */
export type Edition = "astra" | "potato";
export const EDITIONS: Record<Edition, { label: string; repo: string; sub: string; desc: string; hue: string }> = {
  astra: {
    label: "ASTRA",
    repo: "furrVIco/furrVI-astra",
    sub: "larp · DLSS + frame gen",
    desc: "The larp build: copy-queue heap feed, ray tracing on.",
    hue: "hue-rotate(260deg)",
  },
  potato: {
    label: "POTATO",
    repo: "furrVIco/furrvi-potato",
    sub: "larp · RTX 30 tuned",
    desc: "Ray tracing kept, tuned for real fps and steady frame times on RTX 30 cards.",
    hue: "hue-rotate(35deg) saturate(1.2)",
  },
};

export interface AstraInfo {
  /** "astra" or "potato" */
  edition?: Edition;
  prefs: AstraPrefs;
  exe: string;
  gameExe: string;
  root: string;
  exeOk: boolean;
  gameOk: boolean;
  agilityOk: boolean;
  dlssDir: string | null;
  astraDir: string | null;
  astraVersion: string | null;
  astraJob: { running: boolean; failed: boolean; message: string; received: number; total: number } | null;
  /** AMD's FidelityFX runtime beside larp.exe (binsr): FSR frame generation */
  fsrOk?: boolean;
  /** the card has DLSS frame generation (RTX 40 / 50); null before the hardware is read */
  dlssFgCard?: boolean | null;
  /** the FSR runtime's download (by itself on such cards, or from the button) */
  fsrJob?: { running: boolean; failed: boolean; message: string; received: number; total: number } | null;
  /** DittoSR in bin\dittosr beside larp.exe: the dittosr upscaler and the ditto frame generator */
  dittoOk?: boolean;
  /** the frame generator files' download (AMD FSR + DittoSR), from the button */
  dittoJob?: { running: boolean; failed: boolean; message: string; received: number; total: number } | null;
}

const EMPTY: AstraInfo = {
  prefs: {
    exe: "",
    gameExe: "",
    root: "",
    selected: false,
    rt: true,
    frameGen: true,
    frameGeneration: "2x",
    frameGenerator: "dlss",
    upscaler: "dlss",
    reflex: "on",
    controls: "mnk",
    sharpening: "",
    hdr: false,
    console: "series-s",
    resolution: "1920x1080",
    upscalerScale: "0.667",
    frameRate: 60,
  },
  exe: "",
  gameExe: "",
  root: "",
  exeOk: false,
  gameOk: false,
  agilityOk: false,
  dlssDir: null,
  astraDir: null,
  astraVersion: null,
  astraJob: null,
};

const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));

interface AstraStore {
  info: AstraInfo | null;
  refresh: () => Promise<void>;
  save: (p: AstraPrefs) => Promise<boolean>;
  select: (on: boolean) => Promise<void>;
  /** downloads the latest furrVI-astra release and follows it until it ends */
  install: () => Promise<void>;
  /** downloads AMD's FSR runtime into ASTRA's bin\fsr and follows it until it ends */
  installFsr: () => Promise<void>;
  /** downloads every frame generator's files (AMD FSR if missing, DittoSR) and follows it until it ends */
  installFgFiles: () => Promise<void>;
}

const makeStore = (edition: Edition) => create<AstraStore>((set, get) => ({
  info: null,
  refresh: async () => {
    if (!isTauri) return set({ info: EMPTY });
    try {
      set({ info: await invoke<AstraInfo>("astra_get", { edition }) });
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
      set({ info: await invoke<AstraInfo>("astra_save", { prefs, edition }) });
      // choosing one larp card lets the other go (the launcher saved that too)
      if (prefs.selected) void stores[edition === "astra" ? "potato" : "astra"].getState().refresh();
      return true;
    } catch (e) {
      useApp.getState().toast({ kind: "error", title: tr("{0} settings not saved", EDITIONS[edition].label), body: errText(e) });
      return false;
    }
  },
  install: async () => {
    const toast = useApp.getState().toast;
    try {
      if (isTauri) await invoke("astra_install", { edition });
    } catch (e) {
      toast({ kind: "error", title: tr("{0} download failed", EDITIONS[edition].label), body: errText(e) });
      return;
    }
    for (;;) {
      await get().refresh();
      const j = get().info?.astraJob;
      if (!j?.running) {
        if (j) toast({ kind: j.failed ? "error" : "ok", title: EDITIONS[edition].label, body: j.message });
        return;
      }
      await new Promise((r) => setTimeout(r, 1000));
    }
  },
  installFsr: async () => {
    const toast = useApp.getState().toast;
    try {
      if (isTauri) await invoke("astra_install_fsr", { edition });
    } catch (e) {
      toast({ kind: "error", title: tr("FSR download failed"), body: errText(e) });
      return;
    }
    for (;;) {
      await get().refresh();
      const j = get().info?.fsrJob;
      if (!j?.running) {
        if (j) toast({ kind: j.failed ? "error" : "ok", title: tr("FSR frame generation"), body: j.message });
        return;
      }
      await new Promise((r) => setTimeout(r, 1000));
    }
  },
  installFgFiles: async () => {
    const toast = useApp.getState().toast;
    try {
      if (isTauri) await invoke("astra_install_fg_files", { edition });
    } catch (e) {
      toast({ kind: "error", title: tr("Frame generator files not downloaded"), body: errText(e) });
      return;
    }
    for (;;) {
      await get().refresh();
      const j = get().info?.dittoJob;
      if (!j?.running) {
        if (j) toast({ kind: j.failed ? "error" : "ok", title: tr("Frame generator files"), body: j.message });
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

const stores = { astra: makeStore("astra"), potato: makeStore("potato") };
export const useAstra = stores.astra;
export const usePotato = stores.potato;
/** The store of a larp card. */
export const storeOf = (edition: Edition) => stores[edition];

export function useAstraInfo(edition: Edition = "astra") {
  const useStore = stores[edition];
  const info = useStore((s) => s.info);
  const refresh = useStore((s) => s.refresh);
  useEffect(() => {
    if (!info) void refresh();
  }, [info, refresh]);
  // follows the FSR runtime's download the launcher starts by itself, and asks again while the card is not known yet
  const asks = useRef(0);
  useEffect(() => {
    if (!info || !isTauri) return;
    const busy = !!info.fsrJob?.running || !!info.dittoJob?.running;
    if (!busy && (info.dlssFgCard != null || asks.current >= 10)) return;
    const t = setTimeout(() => {
      if (!busy) asks.current += 1;
      void refresh();
    }, busy ? 1000 : 3000);
    return () => clearTimeout(t);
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

/** PLAY for ASTRA or POTATO (Home shows the shared PlayButton's Close while any game runs). */
export function AstraPlayButton({ className, edition = "astra" }: { className?: string; edition?: Edition }) {
  const info = useAstraInfo(edition);
  const install = stores[edition]((s) => s.install);
  const meta = EDITIONS[edition];
  const toast = useApp((s) => s.toast);
  const refresh = useApp((s) => s.refreshRuntime);
  const minimize = useApp((s) => s.config?.app.minimize);
  const [busy, setBusy] = useState(false);
  const play = async () => {
    setBusy(true);
    try {
      const log = isTauri ? await invoke<string>("astra_launch", { edition }) : "";
      toast({
        kind: "info",
        title: tr("{0} is starting", meta.label),
        body: tr("larp's output goes to {0}. The first start of a session holds at the menu while its pipelines are made.", log),
      });
      if (minimize === "minimize-on-launch") {
        const { getCurrentWindow } = await import("@tauri-apps/api/window");
        void getCurrentWindow().minimize();
      }
    } catch (e) {
      toast({ kind: "error", title: tr("Launch failed"), body: errText(e) });
    } finally {
      setTimeout(() => {
        setBusy(false);
        void refresh();
      }, 4000);
    }
  };
  const job = info?.astraJob;
  if (info && (!info.exeOk || job?.running)) {
    const pct = job?.running && job.total > 0 ? ` ${Math.floor((job.received * 100) / job.total)}%` : "";
    return (
      <button
        onClick={() => void install()}
        disabled={!!job?.running}
        title={tr("Downloads {0} from github.com/{1}", meta.label, meta.repo)}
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

/** The ASTRA (or POTATO) photo card (same look as the others). */
export function AstraCard({ selected, onSelect, edition = "astra" }: { selected: boolean; onSelect: () => void; edition?: Edition }) {
  const theme = useApp((s) => s.config?.app.theme);
  const themed = !!theme && theme !== "night";
  const info = useAstraInfo(edition);
  const meta = EDITIONS[edition];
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
            src={themedArt(theme, "/assets/onboarding-high.webp", "astra")}
            alt=""
            draggable={false}
            onError={() => setFailed(true)}
            style={{ filter: (themed ? "var(--art-filter) brightness(1.4) saturate(1.1) " : "") + meta.hue }}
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
            <span className="font-display text-[length:var(--fv-name)] font-semibold leading-none tracking-[-0.02em] text-white">{meta.label}</span>
            <span className="label-micro truncate text-[length:var(--fv-label)] text-white/65">{tr(meta.sub)}</span>
          </span>
          <span className="mt-[0.5em] line-clamp-2 text-[length:var(--fv-desc)] leading-snug text-white/70">{tr(meta.desc)}</span>
        </span>
      </button>
      <AstraMenu className="absolute right-[0.7em] top-[0.7em] z-10" edition={edition} />
    </div>
  );
}

async function pickExe(title: string, defaultPath?: string): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ title, multiple: false, defaultPath, filters: [{ name: "exe", extensions: ["exe"] }] });
  return typeof r === "string" ? r : null;
}

function AstraMenu({ className, edition }: { className?: string; edition: Edition }) {
  const info = useAstraInfo(edition);
  const save = stores[edition]((s) => s.save);
  const meta = EDITIONS[edition];
  const [open, setOpen] = useState(false);
  // the latest furrVI-astra release, asked when the menu opens: "Update ASTRA" only when the installed one is behind it
  const [latest, setLatest] = useState<string | null>(null);
  useEffect(() => {
    if (!open || !isTauri) return;
    let live = true;
    invoke<string | null>("astra_latest", { edition }).then(
      (t) => live && setLatest(t ?? null),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [open, edition]);
  const behind = !!(info?.astraVersion && latest && newer(latest, info.astraVersion));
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
        aria-label={tr("{0} build options", meta.label)}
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
            title={tr("Pick larp.exe")}
            onClick={act(async () => {
              const p = await pickExe(tr("Locate larp.exe"), info?.exe || undefined);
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
            title={tr("{0}'s options from a file (larp.exe, the game and the cache folder stay this PC's)", meta.label)}
            onClick={act(async () => {
              const m = await readAstraSettings();
              if (m && info && (await save({ ...info.prefs, ...m, frameGen: String(m.frameGeneration ?? info.prefs.frameGeneration) !== "off" } as AstraPrefs)))
                useApp.getState().toast({ kind: "ok", title: tr("{0} settings imported", meta.label), body: tr("Used from the next start and pre-compile.") });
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
            title={tr("Saves {0}'s options to a file you can share (no paths)", meta.label)}
            onClick={act(() => info && void exportAstraSettings(info.prefs as unknown as Record<string, unknown>))}
          >
            <FileUp className="size-4 text-white/60" />
            {tr("Export settings…")}
          </button>
          {(!info?.astraVersion || behind) && (
            <button
              role="menuitem"
              type="button"
              className={item}
              disabled={!!info?.astraJob?.running}
              title={tr("Downloads the latest release of github.com/{0}", meta.repo)}
              onClick={act(() => void stores[edition].getState().install())}
            >
              <Download className="size-4 text-white/60" />
              {info?.astraVersion ? tr("Update {0} ({1} → {2})", meta.label, info.astraVersion, latest ?? "") : tr("Download {0}", meta.label)}
            </button>
          )}
          <button
            role="menuitem"
            type="button"
            className={item}
            disabled={!info?.exeOk}
            title={tr("larp's start warm-up on its own: every pipeline your runs listed is made and written to the cache, then the game closes")}
            onClick={act(() => void precompileOnly(edition, meta.label))}
          >
            <Cpu className="size-4 text-white/60" />
            {tr("Pre-compile shaders + pipelines")}
          </button>
        </div>
      )}
      {options && info && <AstraOptions info={info} edition={edition} onClose={() => setOptions(false)} />}

    </div>
  );
}

const field = "h-9 w-full rounded-lg bg-white/[0.06] px-3 text-[13px] text-strong ring-1 ring-inset ring-white/[0.12] outline-none focus:ring-white/40";

// larp's own choices (larp-game/src/settings.rs)
const RESOLUTIONS = ["3840x2160", "2560x1440", "1920x1080", "1664x936", "1280x720"];
const SCALES: [string, string][] = [
  ["0.5", "Performance (0.5)"],
  ["0.58", "Balanced (0.58)"],
  ["0.667", "Quality (0.667)"],
  ["0.77", "Ultra quality (0.77)"],
  ["1.0", "Native / DLAA (1.0)"],
];
const UPSCALERS: [string, string][] = [
  ["dlss", "DLSS"],
  ["fsr", "FSR"],
  ["dittosr", "DittoSR"],
  ["off", "Off"],
];
const FRAME_GEN: [string, string][] = [
  ["off", "Off"],
  ["2x", "2x"],
  ["3x", "3x"],
  ["4x", "4x"],
];
const GENERATORS: [string, string][] = [
  ["dlss", "DLSS (RTX 40 / 50, up to 4x)"],
  ["fsr", "AMD FSR (2x)"],
  ["mvfg", "MVFG, larp's own (any card, up to 4x)"],
  ["ditto", "DittoSR (2x, experimental: its author has it off by default; AMD FSR's looks cleaner)"],

];
/** How many frames each generator makes to one of the game's, at most (larp: FSR and DittoSR make one). */
const GENERATOR_MOST: Record<string, number> = { dlss: 4, fsr: 2, mvfg: 4, ditto: 2 };
const DITTO_SHARPNESS: [string, string][] = [
  ["", "0.6 (DittoSR's default)"],
  ...["0", "0.2", "0.4", "0.5", "0.7", "0.8", "1"].map((v) => [v, v] as [string, string]),
];
const DITTO_FRAME_WEIGHT: [string, string][] = [
  ["", "2.0 (DittoSR's default)"],
  ["0.5", "0.5 (steadiest, softer in motion)"],
  ["1", "1.0 (steadier)"],
  ["1.5", "1.5"],
  ["3", "3.0 (crisper in motion, more shimmer)"],
  ["4", "4.0 (sharpest motion, most shimmer)"],
];
const REFLEX: [string, string][] = [
  ["off", "Off"],
  ["on", "On"],
  ["boost", "On + Boost"],
];
const CONTROLS: [string, string][] = [
  ["mnk", "Mouse and keyboard"],
  ["pad", "Controller"],
  ["auto", "Automatic"],
];
const SHARPENING: [string, string][] = [
  ["", "larp's default"],
  ...["0", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"].map((v) => [v, v] as [string, string]),
];

/** Prefs from before frame generation had its own mode: the old on/off as 2x / off. */
/** One of larp's untested settings, as its settings.ini lists it (`[untested]`). */
interface UntestedItem {
  key: string;
  label: string;
  desc: string;
  values: string[];
  value: string;
  when: string;
  /** FurrVI's pick, set for every player once (only over the game's default) */
  pick?: string | null;
  /** larp's F10 page it is on */
  section: "picture" | "untested";
}
const UT_PAGES = [
  ["picture", "Picture (F10)", "Settings whose effect larp read in the game's code (the ones this form sets above are left out)."],
  ["untested", "Untested (F10)", "The game's own settings whose effect on PC isn't known."],
] as const;
interface UntestedList {
  path: string | null;
  items: UntestedItem[];
}

function normalized(p: AstraPrefs): AstraPrefs {
  return {
    ...p,
    frameGeneration: p.frameGeneration || (p.frameGen ? "2x" : "off"),
    frameGenerator: p.frameGenerator || "dlss",
    upscaler: p.upscaler || "dlss",
    reflex: p.reflex || "on",
    controls: p.controls || "mnk",
    sharpening: p.sharpening ?? "",
    dittoSharpness: p.dittoSharpness ?? "",
    dittoFrameWeight: p.dittoFrameWeight ?? "",
    hdr: !!p.hdr,
    textureDetail: p.textureDetail ?? "",
    limitSpikes: !!p.limitSpikes,
    displayMode: p.displayMode ?? "",
  };
}

const DISPLAY_MODES: [string, string][] = [
  ["", "F10's (larp's own setting)"],
  ["windowed", "Windowed"],
  ["borderless", "Borderless"],
  ["fullscreen", "Fullscreen"],
];

const TEXTURE_DETAIL: [string, string][] = [
  ["", "F10's (larp's own setting)"],
  ["full", "Full"],
  ["1 level down", "1 level down (about ¾ less video memory for near textures)"],
  ["2 levels down", "2 levels down"],
];

/**
 * Every ASTRA setting the launcher passes to larp (LARP_ variables, which win over larp's settings.ini). Shown in the
 * card's ⋯ → Options dialog and on the Graphics page. `onDone` runs after a save (the dialog closes on it).
 */
function AstraSettingsForm({ info, inline, onDone, onCancel }: { info: AstraInfo; inline?: boolean; onDone?: () => void; onCancel?: () => void }) {
  const edition: Edition = info.edition === "potato" ? "potato" : "astra";
  const meta = EDITIONS[edition];
  const save = stores[edition]((s) => s.save);
  const [p, setP] = useState<AstraPrefs>(() => normalized(info.prefs));
  const [busy, setBusy] = useState(false);
  useEffect(() => setP(normalized(info.prefs)), [info.prefs]);
  // larp's untested settings: read from (and written to) its settings.ini, not the launcher's prefs
  const [ut, setUt] = useState<UntestedList | null>(null);
  const [utEdits, setUtEdits] = useState<Record<string, string>>({});
  const [utOpen, setUtOpen] = useState(false);
  useEffect(() => {
    if (!isTauri) return;
    invoke<UntestedList>("astra_untested_get", { edition })
      .then(setUt)
      .catch(() => setUt({ path: null, items: [] }));
  }, [info.prefs, edition]);
  const utChanged = Object.keys(utEdits).length;
  const set = <K extends keyof AstraPrefs>(k: K, v: AstraPrefs[K]) => setP((x) => ({ ...x, [k]: v }));
  const dirty = JSON.stringify(p) !== JSON.stringify(normalized(info.prefs)) || utChanged > 0;
  const submit = async () => {
    setBusy(true);
    if (utChanged) {
      try {
        setUt(await invoke<UntestedList>("astra_untested_set", { values: utEdits, edition }));
        setUtEdits({});
      } catch (e) {
        setBusy(false);
        useApp.getState().toast({ kind: "error", title: tr("Untested settings not saved"), body: String(e) });
        return;
      }
    }
    const ok = await save({ ...p, frameGen: p.frameGeneration !== "off" });
    setBusy(false);
    if (ok) {
      useApp.getState().toast({ kind: "ok", title: tr("{0} options saved", meta.label), body: tr("Used from the next start and pre-compile.") });
      onDone?.();
    }
  };
  const row = "grid grid-cols-[minmax(150px,220px)_1fr] items-center gap-3";
  const label = (t: string, env: string) => (
    <span className="text-[13px] text-soft">
      {tr(t)} <span className="text-[11px] text-white/35">{env}</span>
    </span>
  );
  const select = <K extends keyof AstraPrefs>(k: K, opts: [string, string][]) => (
    <select className={field} value={String(p[k])} onChange={(e) => set(k, (typeof p[k] === "number" ? Number(e.target.value) : e.target.value) as AstraPrefs[K])}>
      {opts.map(([v, l]) => (
        <option key={v} value={v}>
          {tr(l)}
        </option>
      ))}
    </select>
  );
  const scales = SCALES.some(([v]) => v === p.upscalerScale) ? SCALES : [...SCALES, [p.upscalerScale, p.upscalerScale] as [string, string]];
  const resolutions: [string, string][] = (RESOLUTIONS.includes(p.resolution) ? RESOLUTIONS : [...RESOLUTIONS, p.resolution]).map((r) => [r, r.replace("x", " × ")]);
  const body = (
    <div className="space-y-5 text-sm">
      <section className="space-y-2">
        <h3 className="label-micro text-white/60">{tr("Display")}</h3>
        <div className={row}>
          {label("Display mode", "LARP_DISPLAY_MODE")}
          {select("displayMode", DISPLAY_MODES)}
        </div>
        <p className="text-[12px] text-soft">
          {tr("larp has no exclusive fullscreen: Fullscreen and Borderless both cover the monitor with a frameless window (on Windows 11 that presents as directly as exclusive mode).")}
        </p>
      </section>
      <section className="space-y-2">
        <h3 className="label-micro text-white/60">{tr("Picture")}</h3>
        <div className="flex items-center justify-between gap-4 rounded-xl bg-white/[0.04] p-3 ring-1 ring-white/10">
          <div>
            <div className="font-semibold text-strong">{tr("Ray tracing")}</div>
            <div className="mt-0.5 text-[12.5px] text-soft">{tr("larp's host ray tracing (LARP_RT). Off is faster; on looks like the console.")}</div>
          </div>
          <Switch checked={p.rt} onChange={(v) => set("rt", v)} label="Ray tracing" />
        </div>
        <div className={row}>
          {label("Output resolution", "LARP_RESOLUTION")}
          {select("resolution", resolutions)}
        </div>
        <div className={row}>
          {label("Upscaler", "LARP_UPSCALER")}
          {select("upscaler", UPSCALERS)}
        </div>
        <div className={row}>
          {label("Render scale", "LARP_UPSCALER_SCALE")}
          {select("upscalerScale", scales)}
        </div>
        <div className={row}>
          {label("Sharpening", "LARP_SHARPENING")}
          {select("sharpening", SHARPENING)}
        </div>
        <div className={row}>
          {label("Texture detail", "LARP_TEXTURE_DETAIL")}
          {select("textureDetail", TEXTURE_DETAIL)}
        </div>
        <div className="flex items-center justify-between gap-4 py-1">
          {label("HDR", "LARP_HDR")}
          <Switch checked={p.hdr} onChange={(v) => set("hdr", v)} label="HDR" />
        </div>
      </section>
      <section className="space-y-2">
        <h3 className="label-micro text-white/60">{tr("Frames")}</h3>
        <div className={row}>
          {label("Frame generation", "LARP_FRAME_GENERATION")}
          {select("frameGeneration", FRAME_GEN)}
        </div>
        <div className={row}>
          {label("Frame generator", "LARP_FRAME_GENERATOR")}
          {select("frameGenerator", GENERATORS)}
        </div>
        {(() => {
          const ditto = p.frameGenerator === "ditto" || p.upscaler === "dittosr";
          const most = GENERATOR_MOST[p.frameGenerator] ?? 4;
          const asked = p.frameGeneration === "off" ? 1 : Number.parseInt(p.frameGeneration, 10);
          const job = info.dittoJob;
          const missing = !info.dittoOk || !info.fsrOk;
          const note =
            p.frameGenerator === "mvfg"
              ? tr("MVFG is larp's own frame generation from the game's motion vectors: any card, 2x to 4x, no extra files. It needs an upscaler (DLSS, FSR or DittoSR).")
              : p.frameGenerator === "ditto"
                ? info.dittoOk
                  ? tr(
                      "DittoSR makes one frame to each of the game's (2x). Its frame generation is experimental: DittoSR's author turned it off by default (0.5.6) and it leaves trails behind moving things. For DittoSR's sharper upscaling with cleaner in-between frames, keep the DittoSR upscaler and pick AMD FSR here.",
                    )
                  : tr("DittoSR's files are not installed yet: use the button below, then start {0}.", meta.label)
                : p.frameGenerator === "fsr"
                  ? info.fsrOk
                    ? tr("AMD FSR makes one frame to each of the game's (2x).")
                    : tr("AMD FSR's files are not installed yet: use the button below.")
                  : null;
          return (
            <div className="space-y-2 rounded-xl bg-white/[0.04] px-3 py-2 text-[12.5px] text-soft">
              {note && <div>{note}</div>}
              {asked > most && (
                <div className="text-amber-200">{tr("{0} makes at most {1}x: larp uses {1}x.", GENERATORS.find(([v]) => v === p.frameGenerator)?.[1] ?? p.frameGenerator, most)}</div>
              )}
              {p.upscaler === "dittosr" && !info.dittoOk && <div className="text-amber-200">{tr("The DittoSR upscaler needs DittoSR's files: use the button below.")}</div>}
              <div className="flex flex-wrap items-center gap-3">
                <span className="min-w-0 flex-1 text-white/50">
                  {missing
                    ? tr("Frame generator files: AMD FSR {0}, DittoSR {1}. MVFG and DLSS need none.", info.fsrOk ? tr("installed") : tr("missing"), info.dittoOk ? tr("installed") : tr("missing"))
                    : tr("Frame generator files installed: AMD FSR and DittoSR. MVFG and DLSS need none.")}
                </span>
                {isTauri && (
                  <Button size="sm" variant={missing ? "primary" : "ghost"} disabled={!!job?.running || !!info.fsrJob?.running} onClick={() => void stores[edition].getState().installFgFiles()}>
                    {job?.running ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}{" "}
                    {job?.running
                      ? tr("Downloading") + (job.total > 0 ? ` ${Math.floor((job.received * 100) / job.total)}%` : "…")
                      : job?.failed
                        ? tr("Try again")
                        : missing
                          ? tr("Install frame generator files")
                          : tr("Reinstall frame generator files")}
                  </Button>
                )}
                {job && (job.running || job.failed) && <span className={cn("basis-full text-[12px]", job.failed ? "text-red-300" : "text-white/50")}>{job.message}</span>}
              </div>
              {ditto && (
                <>
                  <div className={row}>
                    {label("DittoSR sharpness", "dittosr.ini")}
                    {select("dittoSharpness", DITTO_SHARPNESS)}
                  </div>
                  <div className={row}>
                    {label("DittoSR frame weight", "dittosr.ini")}
                    {select("dittoFrameWeight", DITTO_FRAME_WEIGHT)}
                  </div>
                </>
              )}
            </div>
          );
        })()}
        {info.dlssFgCard === false && (
          <div className="flex flex-wrap items-center gap-3 rounded-xl bg-white/[0.04] px-3 py-2 text-[12.5px] text-soft">
            <span className="min-w-0 flex-1">
              {info.fsrOk
                ? tr("This card has no DLSS frame generation (RTX 40 and 50 only): with frame generation on, {0} uses AMD FSR frame generation instead.", meta.label)
                : tr("This card has no DLSS frame generation (RTX 40 and 50 only; DLSS upscaling still works). AMD FSR frame generation works on it: the launcher downloads it by itself.")}
            </span>
            {!info.fsrOk && isTauri && (
              <Button size="sm" variant="primary" disabled={!!info.fsrJob?.running} onClick={() => void stores[edition].getState().installFsr()}>
                {info.fsrJob?.running ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}{" "}
                {info.fsrJob?.running
                  ? tr("Downloading") + (info.fsrJob.total > 0 ? ` ${Math.floor((info.fsrJob.received * 100) / info.fsrJob.total)}%` : "…")
                  : info.fsrJob?.failed
                    ? tr("Try again")
                    : tr("Download FSR frame generation")}
              </Button>
            )}
            {/* the launcher downloads it by itself on these cards; its progress and a failure show here */}
            {!info.fsrOk && info.fsrJob && (info.fsrJob.running || info.fsrJob.failed) && (
              <span className={cn("basis-full text-[12px]", info.fsrJob.failed ? "text-red-300" : "text-white/50")}>{info.fsrJob.message}</span>
            )}
          </div>
        )}
        <div className={row}>
          {label("Game frame-rate cap", "LARP_FRAME_RATE")}
          {select("frameRate", [
            ["30", "30"],
            ["40", "40"],
            ["60", "60"],
          ])}
        </div>
        <div className={row}>
          {label("NVIDIA Reflex", "LARP_REFLEX")}
          {select("reflex", REFLEX)}
        </div>
        <div className="flex items-center justify-between gap-4 rounded-xl bg-white/[0.04] p-3 ring-1 ring-white/10">
          <div>
            <div className="font-semibold text-strong">{tr("Limit frame-time spikes")}</div>
            <div className="mt-0.5 text-[12.5px] text-soft">
              {tr(
                "A pipeline still compiling in play waits at most 8 ms a frame (its draws skipped meanwhile) instead of the game stopping 0.3 to 3 s for it. Something can pop in a frame late. (LARP_PIPELINE_WAIT_MS=8, LARP_PIPELINE_WAIT_MULTI_DROP, LARP_QUAD_NO_WAIT)",
              )}
            </div>
          </div>
          <Switch checked={!!p.limitSpikes} onChange={(v) => set("limitSpikes", v)} label="Limit frame-time spikes" />
        </div>
        <p className="text-[12px] text-muted">
          {p.frameGeneration !== "off"
            ? tr(
                "You see about {0} fps: the game's {1} times {2}.",
                p.frameRate * Math.min(Number.parseInt(p.frameGeneration, 10), GENERATOR_MOST[p.frameGenerator] ?? 4),
                p.frameRate,
                `${Math.min(Number.parseInt(p.frameGeneration, 10), GENERATOR_MOST[p.frameGenerator] ?? 4)}x`,
              )
            : tr("Frame generation is off: you see the game's own frames, up to {0} fps.", p.frameRate)}
        </p>
      </section>
      <section className="space-y-2">
        <h3 className="label-micro text-white/60">{tr("Game")}</h3>
        <div className={row}>
          {label("Console", "--console")}
          {select("console", [
            ["series-s", "Series S"],
            ["series-x", "Series X"],
          ])}
        </div>
        <div className={row}>
          {label("Controls", "LARP_CONTROLS")}
          {select("controls", CONTROLS)}
        </div>
      </section>
      <section className="space-y-2">
        <div className="flex items-center justify-between gap-3">
          <h3 className="label-micro text-white/60">{tr("Game settings (larp's F10)")}</h3>
          {ut && ut.items.length > 0 && (
            <Button size="sm" variant="secondary" onClick={() => setUtOpen((o) => !o)}>
              {utOpen ? tr("Hide settings") : tr("Show all {0} settings", ut.items.length)}
            </Button>

          )}
        </div>
        <p className="text-[12px] text-muted">
          {ut?.path
            ? tr("The settings of larp's F10 menu: its Picture and Untested pages. Saved into larp's settings.ini, used from the next start (same as F10). {0} changed from default.", ut.items.filter((i) => (utEdits[i.key] ?? i.value) !== "default").length)
            : tr("Start {0} once: larp writes its settings.ini, and these show here.", meta.label)}
        </p>
        {utOpen &&
          UT_PAGES.flatMap(([page, title, about]) => {
            const items = ut?.items.filter((i) => (i.section ?? "untested") === page) ?? [];
            if (!items.length) return [];
            return [
              <div key={`h-${page}`} className="pt-2">
                <h4 className="text-[12px] font-medium text-white/70">
                  {tr(title)} <span className="text-white/35">· {items.length}</span>
                </h4>
                <p className="text-[11px] text-muted">{tr(about)}</p>
              </div>,
              ...items.map((i) => {
            const v = utEdits[i.key] ?? i.value;
            const opts = i.values.includes(v) ? i.values : [v, ...i.values];
            return (
              <div key={i.key} className={row} title={[i.desc, i.when].filter(Boolean).join(" ")}>
                <span className={cn("text-[13px]", v !== "default" ? "text-strong" : "text-soft")}>
                  {i.label} <span className="text-[11px] text-white/35">{i.key}</span>
                </span>
                <select
                  className={field}
                  value={v}
                  onChange={(e) =>
                    setUtEdits((x) => {
                      const n = { ...x };
                      if (e.target.value === i.value) delete n[i.key];
                      else n[i.key] = e.target.value;
                      return n;
                    })
                  }
                >
                  {opts.map((o) => (
                    <option key={o} value={o}>
                      {o === "default" ? tr("Default (the game's)") : o === i.pick ? tr("{0} (FurrVI pick)", o) : o}
                    </option>
                  ))}
                </select>
              </div>
            );
              }),
            ];
          })}
      </section>
      <section className="space-y-2">
        <h3 className="label-micro text-white/60">{tr("Shaders")}</h3>
        <div className="flex items-center justify-between gap-4 rounded-xl bg-white/[0.04] p-3 ring-1 ring-white/10">
          <div>
            <div className="font-semibold text-strong">{tr("Pre-compile new builds by itself")}</div>
            <div className="mt-0.5 text-[12.5px] text-soft">
              {tr(
                "When the {0} build changes (an update, another larp.exe), the launcher warms its pipelines in the background, with the game's window kept off screen, so Play doesn't wait at the start screen. Play stops it if you start sooner.",
                meta.label,
              )}
            </div>
          </div>
          <Switch checked={p.autoPrecompile !== false} onChange={(v) => set("autoPrecompile", v)} label="Pre-compile new builds by itself" />
        </div>
      </section>
      <section className="space-y-2">
        <h3 className="label-micro text-white/60">{tr("Test settings")}</h3>
        <label className={row}>
          <span className="text-[13px] text-soft">{tr("Extra larp settings")}</span>
          <input className={field} value={p.extraEnv ?? ""} onChange={(e) => set("extraEnv", e.target.value)} placeholder="LARP_RT_WHOLE=1; LARP_RT_POSITIONS_MB=1024" spellCheck={false} />
        </label>
        <p className="text-[12px] text-muted">{tr("For test runs: LARP_ names only, they win over the settings above and show in the log's name. Pre-compile leaves them out.")}</p>
      </section>
      <section className="space-y-2">
        <h3 className="label-micro text-white/60">{tr("Paths")}</h3>
        <label className={row}>
          <span className="text-[13px] text-soft">larp.exe</span>
          <input className={field} value={p.exe} onChange={(e) => set("exe", e.target.value)} placeholder={info.exe} />
        </label>
        <label className={row}>
          <span className="text-[13px] text-soft">game_scarlett_master.exe</span>
          <input className={field} value={p.gameExe} onChange={(e) => set("gameExe", e.target.value)} placeholder={info.gameExe} />
        </label>
        <label className={row}>
          <span className="text-[13px] text-soft">{tr("Cache, saves, logs")}</span>
          <input className={field} value={p.root} onChange={(e) => set("root", e.target.value)} placeholder={info.root} />
        </label>
        <div className="space-y-0.5 pt-1 text-xs text-muted">
          <div>{info.agilityOk ? tr("Agility SDK: found next to larp.exe.") : tr("Agility SDK missing: D3D12\\D3D12Core.dll must sit next to larp.exe.")}</div>
          <div>{info.dlssDir ? tr("DLSS: {0}", info.dlssDir) : tr("DLSS: no Streamline folder found (download ASTRA or HIGH).")}</div>
          <div>{tr("The FurrVI mod menu loads when it is on (Mods page); press F4 in game.")}</div>
        </div>
      </section>
    </div>
  );
  const buttons = (
    <>
      {onCancel ? (
        <Button variant="ghost" onClick={onCancel}>
          {tr("Cancel")}
        </Button>
      ) : (
        <Button
          variant="ghost"
          disabled={!dirty}
          onClick={() => {
            setP(normalized(info.prefs));
            setUtEdits({});
          }}
        >
          {tr("Undo changes")}
        </Button>
      )}
      <Button variant="primary" loading={busy} disabled={inline && !dirty} onClick={() => void submit()}>
        {tr("Save")}
      </Button>
    </>
  );
  if (inline)
    return (
      <div>
        {body}
        <div className="mt-4 flex justify-end gap-2">{buttons}</div>
      </div>
    );
  return (
    <Dialog
      open
      wide
      onOpenChange={(o) => !o && onCancel?.()}
      title={tr("{0} options (larp)", meta.label)}
      description={<span className="text-[12.5px]">{tr("Set as LARP_ variables at every start and pre-compile; they win over larp's own settings.ini.")}</span>}
      footer={buttons}
    >
      <div className="max-h-[62vh] overflow-y-auto pr-1">{body}</div>
    </Dialog>
  );
}

function AstraOptions({ info, edition, onClose }: { info: AstraInfo; edition: Edition; onClose: () => void }) {
  return <AstraSettingsForm info={{ ...info, edition }} onDone={onClose} onCancel={onClose} />;
}

/** ASTRA's (or POTATO's) settings on the Graphics page (the same as its card's ⋯ → Options). */
export function AstraGraphicsPanel({ edition = "astra" }: { edition?: Edition }) {
  const info = useAstraInfo(edition);

  if (!info) return <p className="text-sm text-muted">{tr("Loading…")}</p>;
  return <AstraSettingsForm info={info} inline />;
}
