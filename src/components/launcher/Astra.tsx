// ASTRA: the larp build (github.com/gamingwithhomie/larp) as a card beside MAX. Play starts
// `larp.exe run <game exe> --execute --console …` with the LARP_* settings (src-tauri/src/astra.rs); its output
// goes to a log in ASTRA's folder. Its ⋯ menu: Options, Locate larp.exe, Open in Explorer, Import/Export settings, Download/Update, Pre-compile pipelines.
import { ArchiveItem } from "@/components/launcher/Archive";
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, Cpu, Download, FileDown, FileUp, FolderOpen, FolderSearch, Loader2, MoreHorizontal, SlidersHorizontal } from "lucide-react";
import { exportAstraSettings, readAstraSettings } from "@/lib/settingsTransfer";
import { api, isTauri } from "@/services/api";
import { useApp } from "@/stores/app";
import { precompileOnly } from "@/components/launcher/GameControls";
import { newer } from "@/components/launcher/Darner";
import { PlayGlyph } from "@/components/ui/play-glyph";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Select } from "@/components/ui/controls";
import { Group, Row, Stacked, Toggle } from "@/components/launcher/SettingsForm";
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
  /** the title's -skipToIIS after `--`: the intro scenes play at 100× */
  skipIntro: boolean;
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
  /** OptiScaler beside larp.exe: "" / off, on (its upscaler), xefg or fsrfg (its frame generation) */
  optiscaler?: string;
  /** DLSS 5 neural rendering (LARP_DLSS_NR), in ASTRA builds that have it, with the player's model installed */
  dlss5?: boolean;
  /** the part of the output's size DLSS 5 runs at: "" (larp's F10 value), 1.0, 0.75, 0.67, 0.5 */
  dlss5Scale?: string;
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
  /** OptiScaler's files in bin\optiscaler beside larp.exe */
  optiscalerOk?: boolean;
  /** their download, from the button */
  optiscalerJob?: { running: boolean; failed: boolean; message: string; received: number; total: number } | null;
  /** larp.exe has DLSS 5 */
  dlss5Code?: boolean;
  /** the DLSS 5 model (nvngx_dlssnr.dll) in dlssnr beside larp.exe, and which build the launcher put there */
  dlss5Ok?: boolean;
  dlss5Build?: string | null;
  /** 20 / 30 / 40 / 50; null where it is not an RTX card or not read yet */
  rtxGeneration?: number | null;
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
    controls: "auto",
    sharpening: "",
    hdr: false,
    console: "series-s",
    resolution: "1920x1080",
    skipIntro: false,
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
  /** downloads OptiScaler into bin\optiscaler and follows it until it ends */
  installOptiscaler: () => Promise<void>;
  /** asks for the player's nvngx_dlssnr.dll and takes it into dlssnr beside larp.exe when larp accepts it */
  installDlss5: () => Promise<void>;
  /** downloads FurrVI's DLSS 5 model (checked by SHA-256) into dlssnr beside larp.exe */
  downloadDlss5: () => Promise<void>;
  /** the DLSS 5 model is downloading */
  dlss5Busy: boolean;
}

const makeStore = (edition: Edition) => create<AstraStore>((set, get) => ({
  info: null,
  dlss5Busy: false,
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
  installOptiscaler: async () => {
    const toast = useApp.getState().toast;
    try {
      if (isTauri) await invoke("astra_install_optiscaler", { edition });
    } catch (e) {
      toast({ kind: "error", title: tr("OptiScaler not downloaded"), body: errText(e) });
      return;
    }
    for (;;) {
      await get().refresh();
      const j = get().info?.optiscalerJob;
      if (!j?.running) {
        if (j) toast({ kind: j.failed ? "error" : "ok", title: tr("OptiScaler"), body: j.message });
        return;
      }
      await new Promise((r) => setTimeout(r, 1000));
    }
  },
  installDlss5: async () => {
    if (!isTauri) return;
    const toast = useApp.getState().toast;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({ title: tr("Pick nvngx_dlssnr.dll (the DLSS 5 model)"), multiple: false, filters: [{ name: "nvngx_dlssnr.dll", extensions: ["dll"] }] });
    if (typeof path !== "string") return;
    try {
      const message = await invoke<string>("astra_install_dlss5", { path, edition });
      toast({ kind: "ok", title: "DLSS 5", body: message });
    } catch (e) {
      toast({ kind: "error", title: tr("DLSS 5 model not installed"), body: errText(e) });
    }
    await get().refresh();
  },
  downloadDlss5: async () => {
    if (!isTauri || get().dlss5Busy) return;
    const toast = useApp.getState().toast;
    set({ dlss5Busy: true });
    try {
      const message = await invoke<string>("astra_download_dlss5", { edition });
      toast({ kind: "ok", title: "DLSS 5", body: message });
    } catch (e) {
      toast({ kind: "error", title: tr("DLSS 5 not downloaded"), body: errText(e) });
    } finally {
      set({ dlss5Busy: false });
    }
    await get().refresh();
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
    const busy = !!info.fsrJob?.running || !!info.dittoJob?.running || !!info.optiscalerJob?.running;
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
          <ArchiveItem build="astra" className={item} onDone={() => setOpen(false)} />
        </div>
      )}
      {options && info && <AstraOptions info={info} edition={edition} onClose={() => setOptions(false)} />}

    </div>
  );
}

const DEFAULT_PICK = "__default__";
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
/** OptiScaler (github.com/optiscaler/OptiScaler): its upscaler in larp's place, and its frame generation if picked */
const OPTISCALER: [string, string][] = [
  ["", "Off"],
  ["on", "On (its upscaler, frame generation as above)"],
  ["xefg", "On + Intel XeFG frame generation"],
  ["fsrfg", "On + AMD FSR frame generation"],
];
/** DLSS 5's size: the part of the output's size it runs at; its change is carried up to the full picture */
const DLSS5_SCALES: [string, string][] = [
  ["", "larp's (F10 → DLSS 5)"],
  ["1.0", "100% (full size, slowest)"],
  ["0.75", "75%"],
  ["0.67", "67% (about half the cost)"],
  ["0.5", "50% (fastest)"],
];
const REFLEX: [string, string][] = [
  ["off", "Off"],
  ["on", "On"],
  ["boost", "On + Boost"],
];
const CONTROLS: [string, string][] = [
  ["auto", "Automatic"],
  ["mnk", "Mouse and keyboard"],
  ["pad", "Controller"],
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
    controls: p.controls || "auto",
    sharpening: p.sharpening ?? "",
    dittoSharpness: p.dittoSharpness ?? "",
    dittoFrameWeight: p.dittoFrameWeight ?? "",
    hdr: !!p.hdr,
    textureDetail: p.textureDetail ?? "",
    limitSpikes: !!p.limitSpikes,
    displayMode: p.displayMode ?? "",
    dlss5: !!p.dlss5,
    dlss5Scale: p.dlss5Scale ?? "",
  };
}

const DISPLAY_MODES: [string, string][] = [
  ["", "Default (F10)"],
  ["windowed", "Windowed"],
  ["borderless", "Borderless"],
  ["fullscreen", "Fullscreen"],
];

const TEXTURE_DETAIL: [string, string][] = [
  ["", "Default (F10)"],
  ["full", "Full"],
  ["1 level down", "1 level down"],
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
  const dlss5Busy = stores[edition]((s) => s.dlss5Busy);
  const [p, setP] = useState<AstraPrefs>(() => normalized(info.prefs));
  const [busy, setBusy] = useState(false);
  // inline (the Graphics page) saves each change by itself: editSeq counts edits, savedSeq the last one sent to a save
  const editSeq = useRef(0);
  const savedSeq = useRef(0);
  const [edits, setEdits] = useState(0);
  const [saved, setSaved] = useState(false);
  const edited = () => setEdits((editSeq.current += 1));
  // what is saved replaces the form, unless the form holds edits newer than the last save
  useEffect(() => {
    if (editSeq.current <= savedSeq.current) setP(normalized(info.prefs));
  }, [info.prefs]);
  // larp's untested settings: read from (and written to) its settings.ini, not the launcher's prefs
  const [ut, setUt] = useState<UntestedList | null>(null);
  const [utEdits, setUtEdits] = useState<Record<string, string>>({});
  const [utOpen, setUtOpen] = useState(false);
  const [advanced, setAdvanced] = useState(false);
  useEffect(() => {
    if (!isTauri) return;
    invoke<UntestedList>("astra_untested_get", { edition })
      .then(setUt)
      .catch(() => setUt({ path: null, items: [] }));
  }, [info.prefs, edition]);
  const utChanged = Object.keys(utEdits).length;
  const set = <K extends keyof AstraPrefs>(k: K, v: AstraPrefs[K]) => {
    setP((x) => ({ ...x, [k]: v }));
    edited();
  };
  const dirty = JSON.stringify(p) !== JSON.stringify(normalized(info.prefs)) || utChanged > 0;
  const submit = async (auto = false) => {
    savedSeq.current = editSeq.current;
    setBusy(true);
    if (utChanged) {
      const sent = utEdits;
      try {
        setUt(await invoke<UntestedList>("astra_untested_set", { values: sent, edition }));
        // keep what was changed again while saving
        setUtEdits((x) => Object.fromEntries(Object.entries(x).filter(([k, v]) => sent[k] !== v)));
      } catch (e) {
        setBusy(false);
        useApp.getState().toast({ kind: "error", title: tr("Untested settings not saved"), body: String(e) });
        return;
      }
    }
    const ok = await save({ ...p, frameGen: p.frameGeneration !== "off" });
    setBusy(false);
    if (ok && auto) setSaved(true);
    if (ok && !auto) {
      useApp.getState().toast({ kind: "ok", title: tr("{0} options saved", meta.label), body: tr("Used from the next start and pre-compile.") });
      onDone?.();
    }
  };
  // inline: save half a second after the last change, one save at a time, and what is left when the page closes
  const submitRef = useRef(submit);
  submitRef.current = submit;
  const saving = useRef(Promise.resolve());
  const autoSave = () => {
    saving.current = saving.current.then(() => (editSeq.current > savedSeq.current ? submitRef.current(true) : undefined));
  };
  useEffect(() => {
    if (!inline || edits === 0) return;
    const t = setTimeout(autoSave, 500);
    return () => clearTimeout(t);
  }, [edits, inline]);
  useEffect(() => () => void (inline && autoSave()), [inline]);
  const select = <K extends keyof AstraPrefs>(k: K, opts: [string, string][]) => (
    <Select
      label={String(k)}
      className="w-full min-w-0"
      // the menu can't hold an empty value, so "" (the game's default) travels as a stand-in
      value={String(p[k] ?? "") || DEFAULT_PICK}
      onChange={(v) => {
        const raw = v === DEFAULT_PICK ? "" : v;
        set(k, (typeof p[k] === "number" ? Number(raw) : raw) as AstraPrefs[K]);
      }}
      options={opts.map(([v, l]) => ({ value: v || DEFAULT_PICK, label: tr(l) }))}
    />
  );
  const scales = SCALES.some(([v]) => v === p.upscalerScale) ? SCALES : [...SCALES, [p.upscalerScale, p.upscalerScale] as [string, string]];
  const most = GENERATOR_MOST[p.frameGenerator] ?? 4;
  const asked = p.frameGeneration === "off" ? 1 : Number.parseInt(p.frameGeneration, 10);
  const ditto = p.frameGenerator === "ditto" || p.upscaler === "dittosr";
  const job = info.dittoJob;
  const fgMissing = !info.dittoOk || !info.fsrOk;
  // only what needs doing shows; the rest is in each row's tooltip
  const fgNeedsFiles = (p.frameGenerator === "ditto" || p.upscaler === "dittosr") && !info.dittoOk ? true : p.frameGenerator === "fsr" && !info.fsrOk;
  const generatorHint =
    p.frameGenerator === "mvfg"
      ? "larp's own frame generation from the game's motion vectors: any card, 2x to 4x, no extra files. Needs an upscaler."
      : p.frameGenerator === "ditto"
        ? "One extra frame per game frame (2x). Experimental: can leave trails behind moving things."
        : p.frameGenerator === "fsr"
          ? "AMD FSR: one extra frame per game frame (2x)."
          : "NVIDIA DLSS: RTX 40 and 50, up to 4x.";
  const installFg = (
    <Button size="sm" variant={fgNeedsFiles ? "primary" : "ghost"} disabled={!!job?.running || !!info.fsrJob?.running} onClick={() => void stores[edition].getState().installFgFiles()}>
      {job?.running ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}{" "}
      {job?.running
        ? tr("Downloading") + (job.total > 0 ? ` ${Math.floor((job.received * 100) / job.total)}%` : "…")
        : job?.failed
          ? tr("Try again")
          : fgMissing
            ? tr("Install frame generator files")
            : tr("Reinstall frame generator files")}
    </Button>
  );
  const optiOn = !!p.optiscaler && p.optiscaler !== "off";
  const optiFrames = p.optiscaler === "xefg" || p.optiscaler === "fsrfg";
  const optiJob = info.optiscalerJob;
  const changedF10 = ut?.items.filter((i) => (utEdits[i.key] ?? i.value) !== "default").length ?? 0;
  const body = (
    <div className="space-y-4 text-sm">
      <div className="grid items-start gap-4">
        <Group title="Picture">
          <Row label="Display mode" hint="larp has no exclusive fullscreen: Fullscreen and Borderless both cover the monitor with a frameless window.">
            {select("displayMode", DISPLAY_MODES)}
          </Row>
          <Row label="Resolution" hint="larp's output size: any width × height, e.g. 2560x1080. The presets are suggestions.">
            <input
              className={field}
              list={`${edition}-resolution-presets`}
              value={p.resolution}
              onChange={(e) => set("resolution", e.target.value)}
              placeholder="1920x1080"
            />
            <datalist id={`${edition}-resolution-presets`}>
              {RESOLUTIONS.map((r) => (
                <option key={r} value={r} />
              ))}
            </datalist>
          </Row>
          <Toggle label="Skip intro movies" hint="Starts past the opening scenes (the game plays them at 100× speed): the title's own -skipToIIS switch, as Vodka's launcher has it. Off by default." checked={p.skipIntro} onChange={(v) => set("skipIntro", v)} />
          <Row label="Upscaler">{select("upscaler", UPSCALERS)}</Row>
          {isTauri && !info.dlssDir && (p.upscaler === "dlss" || (p.frameGenerator === "dlss" && p.frameGeneration !== "off") || p.dlss5) && (
            <div className="py-2 text-[12.5px] text-amber-200">
              {tr("DLSS's files (nvngx_dlss.dll) aren't found next to this larp.exe or in a downloaded ASTRA, POTATO or HIGH: DLSS, its frame generation and DLSS 5 stay off. Download {0} to get them.", meta.label)}
            </div>
          )}
          <Row label="Render scale">{select("upscalerScale", scales)}</Row>
          <Row label="Sharpening">{select("sharpening", SHARPENING)}</Row>
          <Row label="Texture detail" hint="1 level down uses about ¾ less video memory for near textures.">
            {select("textureDetail", TEXTURE_DETAIL)}
          </Row>
          <Toggle label="Ray tracing" hint="Off is faster; on looks like the console." checked={p.rt} onChange={(v) => set("rt", v)} />
          <Toggle label="HDR" checked={p.hdr} onChange={(v) => set("hdr", v)} />
          <Toggle
            label="DLSS 5 (experimental)"
            hint="NVIDIA's neural rendering re-lights every frame: a different look, and it costs fps. In game F11 turns it off and on, Ctrl+F11 compares side by side, F10 → DLSS 5 has its settings."
            checked={!!p.dlss5}
            onChange={(v) => {
              set("dlss5", v);
              // turning it on is all the player does: the model comes by itself when it isn't there yet
              if (v && isTauri && !info.dlss5Ok && info.dlss5Code !== false) void stores[edition].getState().downloadDlss5();
            }}
          />
          {p.dlss5 && <Row label="DLSS 5 size" hint="Smaller runs faster; only its change is scaled, the picture keeps its detail.">{select("dlss5Scale", DLSS5_SCALES)}</Row>}
          {p.dlss5 && isTauri && (
            <div className="space-y-2 py-2 text-[12.5px] text-amber-200">
              {info.dlss5Code === false && <div>{tr("This {0} build has no DLSS 5: it starts without it.", meta.label)}</div>}
              {info.rtxGeneration != null && info.rtxGeneration < 40 && (
                <div>{tr("DLSS 5 is made for RTX 50 cards (RTX 40 through openNR). On this card it may not run.")}</div>
              )}
              {info.dlss5Ok ? (
                <div className="text-white/70">{tr("Model: {0}", info.dlss5Build || "nvngx_dlssnr.dll")}</div>
              ) : dlss5Busy ? (
                <div className="text-white/70">{tr("Downloading the DLSS 5 model (about 260 MB)…")}</div>
              ) : (
                <div>{tr("DLSS 5 needs its model (about 260 MB). Click Download: it is checked and put in place for you.")}</div>
              )}
              <div className="flex flex-wrap gap-2">
                {!info.dlss5Ok && (
                  <Button size="sm" variant="primary" disabled={dlss5Busy} onClick={() => void stores[edition].getState().downloadDlss5()}>
                    {dlss5Busy ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}{" "}
                    {dlss5Busy ? tr("Downloading DLSS 5…") : tr("Download DLSS 5")}
                  </Button>
                )}
                <Button size="sm" variant="ghost" disabled={dlss5Busy} onClick={() => void stores[edition].getState().installDlss5()}>
                  <FolderOpen className="h-3.5 w-3.5" /> {info.dlss5Ok ? tr("Replace DLSS 5 model…") : tr("Use my own file…")}
                </Button>
              </div>
            </div>
          )}
        </Group>

        <Group title="Frames">
          <Row
            label="Frame generation"
            hint={p.frameGeneration !== "off" ? `The game's ${p.frameRate} fps times ${Math.min(asked, most)}.` : "Off: you see the game's own frames."}
          >
            {select("frameGeneration", FRAME_GEN)}
          </Row>
          <Row label="Generator" hint={generatorHint}>
            {select("frameGenerator", GENERATORS)}
          </Row>
          {ditto && (
            <>
              <Row label="DittoSR sharpness">{select("dittoSharpness", DITTO_SHARPNESS)}</Row>
              <Row label="DittoSR frame weight">{select("dittoFrameWeight", DITTO_FRAME_WEIGHT)}</Row>
            </>
          )}
          <Row
            label="OptiScaler"
            hint={
              optiOn
                ? optiFrames
                  ? "OptiScaler makes the extra frames (2x); the generator above is not used. Insert opens its menu in game."
                  : "OptiScaler's upscaler in larp's place. Insert opens its menu in game, where the upscaler can be changed."
                : "Experimental: OptiScaler swaps the upscaler and can make the extra frames itself."
            }
          >
            {select("optiscaler", OPTISCALER)}
          </Row>
          {optiOn && isTauri && (!info.optiscalerOk || optiJob?.running || optiJob?.failed) && (
            <div className="space-y-2 py-2 text-[12.5px] text-amber-200">
              {!info.optiscalerOk && <div>{tr("OptiScaler's files aren't installed yet (about 130 MB).")}</div>}
              <Button size="sm" variant="primary" disabled={!!optiJob?.running} onClick={() => void stores[edition].getState().installOptiscaler()}>
                {optiJob?.running ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}{" "}
                {optiJob?.running
                  ? tr("Downloading") + (optiJob.total > 0 ? ` ${Math.floor((optiJob.received * 100) / optiJob.total)}%` : "…")
                  : optiJob?.failed
                    ? tr("Try again")
                    : tr("Install OptiScaler")}
              </Button>
              {optiJob?.failed && <div className="text-red-300">{optiJob.message}</div>}
            </div>
          )}
          <Row label="Frame-rate cap">
            {select("frameRate", [
              ["30", "30"],
              ["40", "40"],
              ["60", "60"],
            ])}
          </Row>
          <Row label="NVIDIA Reflex">{select("reflex", REFLEX)}</Row>
          <Toggle
            label="Limit frame-time spikes"
            hint="A pipeline still compiling waits at most 8 ms a frame instead of freezing the game 0.3 to 3 s. Something can pop in a frame late."
            checked={!!p.limitSpikes}
            onChange={(v) => set("limitSpikes", v)}
          />
          {(fgNeedsFiles || asked > most || info.dlssFgCard === false) && (
            <div className="space-y-2 py-2 text-[12.5px] text-amber-200">
              {asked > most && <div>{tr("This generator makes at most {0}x: larp uses {0}x.", most)}</div>}
              {info.dlssFgCard === false && <div>{tr("No DLSS frame generation on this card: FSR frame generation is used instead.")}</div>}
              {fgNeedsFiles && isTauri && installFg}
              {!info.fsrOk && info.dlssFgCard === false && isTauri && (
                <Button size="sm" variant="primary" disabled={!!info.fsrJob?.running} onClick={() => void stores[edition].getState().installFsr()}>
                  {info.fsrJob?.running ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}{" "}
                  {info.fsrJob?.running ? tr("Downloading") + (info.fsrJob.total > 0 ? ` ${Math.floor((info.fsrJob.received * 100) / info.fsrJob.total)}%` : "…") : tr("Download FSR frame generation")}
                </Button>
              )}
            </div>
          )}
          {job && (job.running || job.failed) && <div className={cn("py-1 text-[12px]", job.failed ? "text-red-300" : "text-white/50")}>{job.message}</div>}
          {info.fsrJob && (info.fsrJob.running || info.fsrJob.failed) && <div className={cn("py-1 text-[12px]", info.fsrJob.failed ? "text-red-300" : "text-white/50")}>{info.fsrJob.message}</div>}
        </Group>

        <Group title="Game">
          <Row label="Console">
            {select("console", [
              ["series-s", "Series S"],
              ["series-x", "Series X"],
            ])}
          </Row>
          <Row label="Controls" hint="Automatic: button prompts follow the last device you touched (PlayStation symbols for a DualSense or DS4).">{select("controls", CONTROLS)}</Row>
        </Group>

        <Group
          title="larp's F10 settings"
          right={
            ut && ut.items.length > 0 ? (
              <button type="button" className="cursor-pointer text-xs text-muted hover:text-white" onClick={() => setUtOpen((o) => !o)}>
                {utOpen ? tr("Hide") : tr("Show all {0}", ut.items.length)}
              </button>
            ) : null
          }
        >
          <p className="py-1.5 text-[12.5px] text-muted">
            {ut?.path ? (changedF10 ? tr("{0} changed from default.", changedF10) : tr("All at default.")) : tr("Start {0} once to see them.", meta.label)}
          </p>
          {utOpen &&
            UT_PAGES.flatMap(([page, title]) => {
              const items = ut?.items.filter((i) => (i.section ?? "untested") === page) ?? [];
              if (!items.length) return [];
              return [
                <div key={`h-${page}`} className="label-micro pt-3 text-white/40">
                  {tr(title)}
                </div>,
                ...items.map((i) => {
                  const v = utEdits[i.key] ?? i.value;
                  const opts = i.values.includes(v) ? i.values : [v, ...i.values];
                  return (
                    <Row key={i.key} label={i.label} hint={[i.desc, i.when].filter(Boolean).join(" ")} strong={v !== "default"}>
                      <Select
                        label={i.label}
                        className="w-full min-w-0"
                        value={v}
                        onChange={(nv) => {
                          setUtEdits((x) => {
                            const n = { ...x };
                            if (nv === i.value) delete n[i.key];
                            else n[i.key] = nv;
                            return n;
                          });
                          edited();
                        }}
                        options={opts.map((o) => ({ value: o, label: o === "default" ? tr("Default") : o === i.pick ? tr("{0} (FurrVI pick)", o) : o }))}
                      />
                    </Row>
                  );
                }),
              ];
            })}
        </Group>
      </div>

      <div>
        <button type="button" onClick={() => setAdvanced((a) => !a)} className="flex cursor-pointer items-center gap-1.5 text-[13px] text-muted hover:text-white">
          <ChevronDown className={cn("h-4 w-4 transition-transform", advanced && "rotate-180")} /> {tr("Advanced")}
        </button>
        {advanced && (
          <div className="mt-3 grid items-start gap-4">
            <Group title="Shaders and files">
              {isTauri && <div className="py-2">{installFg}</div>}
              <div className="space-y-0.5 py-2 text-xs text-muted">
                <div>{info.agilityOk ? tr("Agility SDK found.") : tr("Agility SDK missing: D3D12\\D3D12Core.dll must sit next to larp.exe.")}</div>
                <div>{info.dlssDir ? tr("DLSS found.") : tr("DLSS: no Streamline folder found (download ASTRA or HIGH).")}</div>
              </div>
            </Group>
            <Group title="Paths">
              <Stacked label="larp.exe">
                <input className={field} value={p.exe} onChange={(e) => set("exe", e.target.value)} placeholder={info.exe} />
              </Stacked>
              <Stacked label="game_scarlett_master.exe">
                <input className={field} value={p.gameExe} onChange={(e) => set("gameExe", e.target.value)} placeholder={info.gameExe} />
              </Stacked>
              <Stacked label="Cache, saves, logs">
                <input className={field} value={p.root} onChange={(e) => set("root", e.target.value)} placeholder={info.root} />
              </Stacked>
              <Stacked label="Extra larp settings (test runs)" hint="LARP_ names only; they win over the settings above and show in the log's name. Pre-compile leaves them out.">
                <input className={field} value={p.extraEnv ?? ""} onChange={(e) => set("extraEnv", e.target.value)} placeholder="LARP_RT_WHOLE=1; LARP_RT_POSITIONS_MB=1024" spellCheck={false} />
              </Stacked>
            </Group>
          </div>
        )}
      </div>
    </div>
  );  const buttons = (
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
        <div className="mt-4 flex h-5 justify-end text-xs text-muted">{busy ? tr("Saving…") : saved ? tr("Saved") : null}</div>
      </div>
    );
  return (
    <Dialog
      open
      wide
      onOpenChange={(o) => !o && onCancel?.()}
      title={tr("{0} options", meta.label)}
      footer={buttons}
    >
      <div className="max-h-[62vh] overflow-y-auto pr-1">{body}</div>
    </Dialog>
  );
}

/** A titled card of settings rows (the ASTRA / POTATO form). */
function AstraOptions({ info, edition, onClose }: { info: AstraInfo; edition: Edition; onClose: () => void }) {
  return <AstraSettingsForm info={{ ...info, edition }} onDone={onClose} onCancel={onClose} />;
}

/** ASTRA's (or POTATO's) settings on the Graphics page (the same as its card's ⋯ → Options). */
export function AstraGraphicsPanel({ edition = "astra" }: { edition?: Edition }) {
  const info = useAstraInfo(edition);

  if (!info) return <p className="text-sm text-muted">{tr("Loading…")}</p>;
  // keyed: switching ASTRA / POTATO saves the one left and starts the other afresh
  return <AstraSettingsForm key={edition} info={info} inline />;
}
