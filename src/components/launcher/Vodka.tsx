// VODKA (skuza-oss/vodka, a larp fork) as a card beside MAX and ASTRA. Play starts
// `vodka.exe run <game exe> --execute --console <console> …` with the LARP_ settings (src-tauri/src/vodka.rs);
// its output goes to a log in VODKA's run folder. Its ⋯ menu: Options, Locate vodka.exe, Open in Explorer,
// Download/Update, Pre-compile, Archive.
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, Cpu, Download, FolderOpen, FolderSearch, Loader2, MoreHorizontal, Plus, SlidersHorizontal, Trash2 } from "lucide-react";
import { api, isTauri } from "@/services/api";
import { useApp } from "@/stores/app";
import { precompileOnly } from "@/components/launcher/GameControls";
import { ArchiveItem } from "@/components/launcher/Archive";
import { useAstra, usePotato } from "@/components/launcher/Astra";
import { useDarner } from "@/components/launcher/Darner";
import { PlayGlyph } from "@/components/ui/play-glyph";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Select } from "@/components/ui/controls";
import { Badge } from "@/components/ui/primitives";
import { Group, Row, Stacked, Toggle } from "@/components/launcher/SettingsForm";
import { themedArt } from "@/lib/themes";
import { newer, vodkaBadge, vodkaDir } from "@/lib/vodka";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";
import type { VodkaInfo, VodkaPrefs } from "@/types/api";

/** The VODKA card's name and blurb (shaped like ASTRA's EDITIONS). */
export const VODKA_INFO = {
  label: "VODKA",
  repo: "furrVIco/furrvi-VDK",
  sub: "larp · furrVIco/furrvi-VDK",
  desc: "a larp fork as its own card: its build, its settings and its folders.",
  hue: "hue-rotate(190deg) saturate(1.15)",
};

const EMPTY: VodkaInfo = {
  prefs: {
    exe: "",
    gameExe: "",
    root: "",
    dataDir: "",
    cacheDir: "",
    selected: false,
    console: "series-s",
    streamBudget: null,
    cardBudget: null,
    skipIntro: false,
    menu: false,
    overrideSettings: false,
    settings: {},
    extraEnv: "",
    untestedPicks: 0,
  },
  exe: "",
  gameExe: "",
  root: "",
  dataDir: "",
  cacheDir: "",
  settingsFile: "",
  exeOk: false,
  gameOk: false,
  shaderReplace: false,
  vodkaDir: null,
  vodkaVersion: null,
  vodkaJob: null,
};

const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));

interface VodkaStore {
  info: VodkaInfo | null;
  refresh: () => Promise<void>;
  save: (p: VodkaPrefs) => Promise<boolean>;
  select: (on: boolean) => Promise<void>;
  /** downloads the latest furrVIco/furrvi-VDK release and follows it until it ends */
  install: () => Promise<void>;
  /** starts VODKA; the run log's path comes back */
  launch: () => Promise<string>;
  /** the latest release's version, asked when a menu opens */
  latest: () => Promise<string | null>;
}

export const useVodka = create<VodkaStore>((set, get) => ({
  info: null,
  refresh: async () => {
    if (!isTauri) return set({ info: EMPTY });
    try {
      set({ info: await invoke<VodkaInfo>("vodka_get") });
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
      set({ info: await invoke<VodkaInfo>("vodka_save", { prefs }) });
      // one card selected on Home: the others let go (the launcher saved that too), so their cards read again
      if (prefs.selected) {
        void useDarner.getState().refresh();
        void useAstra.getState().refresh();
        void usePotato.getState().refresh();
      }
      return true;
    } catch (e) {
      useApp.getState().toast({ kind: "error", title: tr("VODKA settings not saved"), body: errText(e) });
      return false;
    }
  },
  select: async (on) => {
    const i = get().info;
    if (!i || i.prefs.selected === on) return;
    await get().save({ ...i.prefs, selected: on });
  },
  install: async () => {
    const toast = useApp.getState().toast;
    try {
      if (isTauri) await invoke("vodka_install");
    } catch (e) {
      toast({ kind: "error", title: tr("VODKA download failed"), body: errText(e) });
      return;
    }
    for (;;) {
      await get().refresh();
      const j = get().info?.vodkaJob;
      if (!j?.running) {
        if (j) toast({ kind: j.failed ? "error" : "ok", title: tr("VODKA"), body: j.message });
        return;
      }
      await new Promise((r) => setTimeout(r, 1000));
    }
  },
  launch: async () => (isTauri ? invoke<string>("vodka_launch") : ""),
  latest: async () => (isTauri ? invoke<string | null>("vodka_latest") : null),
}));

export function useVodkaInfo() {
  const info = useVodka((s) => s.info);
  const refresh = useVodka((s) => s.refresh);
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

/** PLAY for VODKA (Home shows the shared PlayButton's Close while any game runs). */
export function VodkaPlayButton({ className }: { className?: string }) {
  const info = useVodkaInfo();
  const install = useVodka((s) => s.install);
  const launch = useVodka((s) => s.launch);
  const toast = useApp((s) => s.toast);
  const refresh = useApp((s) => s.refreshRuntime);
  const minimize = useApp((s) => s.config?.app.minimize);
  const [busy, setBusy] = useState(false);
  const play = async () => {
    setBusy(true);
    try {
      const log = await launch();
      toast({
        kind: "info",
        title: tr("VODKA is starting"),
        body: tr("Its output goes to {0}. The first start of a session holds at the menu while its pipelines are made.", log),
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
  const job = info?.vodkaJob;
  if (info && (!info.exeOk || job?.running)) {
    const pct = job?.running && job.total > 0 ? ` ${Math.floor((job.received * 100) / job.total)}%` : "";
    return (
      <button
        onClick={() => void install()}
        disabled={!!job?.running}
        title={tr("Downloads {0} from github.com/{1}", VODKA_INFO.label, VODKA_INFO.repo)}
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

/** The VODKA photo card (same look as MAX / ASTRA). */
export function VodkaCard({ selected, onSelect }: { selected: boolean; onSelect: () => void }) {
  const theme = useApp((s) => s.config?.app.theme);
  const themed = !!theme && theme !== "night";
  const info = useVodkaInfo();
  const [failed, setFailed] = useState(false);
  // the latest release, for the version badge: asked once an installed version is known
  const [latest, setLatest] = useState<string | null>(null);
  useEffect(() => {
    if (!info?.vodkaVersion) return;
    let live = true;
    void useVodka.getState().latest().then(
      (v) => live && setLatest(v ?? null),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [info?.vodkaVersion]);
  const meta = VODKA_INFO;
  const notSet = !!info && !info.exeOk;
  const badge = vodkaBadge(info?.vodkaVersion, latest);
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
          <span className="mt-[0.4em] flex items-center gap-1.5">
            {info?.vodkaVersion && <span className="font-mono text-[10.5px] leading-none text-white/55">{info.vodkaVersion}</span>}
            {badge === "not-downloaded" ? (
              <Badge tone="warn" className="px-1.5 py-0 text-[9.5px]">
                {tr("Not downloaded")}
              </Badge>
            ) : (
              <Badge tone={badge === "update" ? "brand" : "ok"} className="px-1.5 py-0 text-[9.5px]">
                {badge === "update" ? tr("Update available") : tr("Up to date")}
              </Badge>
            )}
          </span>
          <span className="mt-[0.5em] line-clamp-2 text-[length:var(--fv-desc)] leading-snug text-white/70">{tr(meta.desc)}</span>
        </span>
      </button>
      <VodkaMenu className="absolute right-[0.7em] top-[0.7em] z-10" />
    </div>
  );
}

async function pickExe(title: string, defaultPath?: string): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ title, multiple: false, defaultPath, filters: [{ name: "exe", extensions: ["exe"] }] });
  return typeof r === "string" ? r : null;
}

function VodkaMenu({ className }: { className?: string }) {
  const info = useVodkaInfo();
  const save = useVodka((s) => s.save);
  const buildsDir = useApp((s) => s.config?.paths.buildsDir ?? null);
  const [open, setOpen] = useState(false);
  // the latest furrVIco/furrvi-VDK release, asked when the menu opens: "Update VODKA" only when the installed one is behind it
  const [latest, setLatest] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    let live = true;
    void useVodka.getState().latest().then(
      (v) => live && setLatest(v ?? null),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [open]);
  const behind = !!(info?.vodkaVersion && latest && newer(latest, info.vodkaVersion));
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
        aria-label={tr("{0} build options", VODKA_INFO.label)}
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
            title={tr("Pick vodka.exe")}
            onClick={act(async () => {
              const p = await pickExe(tr("Locate vodka.exe"), info?.exe || info?.vodkaDir || vodkaDir(buildsDir, null) || undefined);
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
          {(!info?.vodkaVersion || behind) && (
            <button
              role="menuitem"
              type="button"
              className={item}
              disabled={!!info?.vodkaJob?.running}
              title={tr("Downloads the latest release of github.com/{0}", VODKA_INFO.repo)}
              onClick={act(() => void useVodka.getState().install())}
            >
              <Download className="size-4 text-white/60" />
              {info?.vodkaVersion ? tr("Update VODKA ({0} → {1})", info.vodkaVersion, latest ?? "") : tr("Download VODKA")}
            </button>
          )}
          <button
            role="menuitem"
            type="button"
            className={item}
            disabled={!info?.exeOk}
            title={tr("VODKA's warm-up on its own: every shader is made and written to the cache, then it closes")}
            onClick={act(() => void precompileOnly("vodka", VODKA_INFO.label))}
          >
            <Cpu className="size-4 text-white/60" />
            {tr("Pre-compile shaders + pipelines")}
          </button>
          <ArchiveItem build="vodka" className={item} onDone={() => setOpen(false)} />
        </div>
      )}
      {options && info && <VodkaOptions info={info} onClose={() => setOptions(false)} />}
    </div>
  );
}

const field = "h-9 w-full rounded-lg bg-white/[0.06] px-3 text-[13px] text-strong ring-1 ring-inset ring-white/[0.12] outline-none focus:ring-white/40";

function normalized(p: VodkaPrefs): VodkaPrefs {
  return {
    ...p,
    console: p.console === "series-x" ? "series-x" : "series-s",
    streamBudget: p.streamBudget ?? null,
    cardBudget: p.cardBudget ?? null,
    // sorted, so the form's dirty check compares the settings and not their order
    settings: Object.fromEntries(Object.entries(p.settings ?? {}).sort(([a], [b]) => a.localeCompare(b))),
    extraEnv: p.extraEnv ?? "",
    untestedPicks: p.untestedPicks ?? 0,
  };
}

/** One of larp's F10 settings, as VODKA's settings.ini lists it (`[picture]` / `[untested]`). */
interface UntestedItem {
  key: string;
  label: string;
  desc: string;
  values: string[];
  value: string;
  when: string;
  /** FurrVI's pick, set for every player once (only over the game's default) */
  pick?: string | null;
  section: "picture" | "untested";
}
const UT_PAGES = [
  ["picture", "Picture (F10)", "Settings whose effect larp read in the game's code."],
  ["untested", "Untested (F10)", "The game's own settings whose effect on PC isn't known."],
] as const;
interface UntestedList {
  path: string | null;
  items: UntestedItem[];
}

/**
 * Every VODKA choice the card keeps (vodka.json, written by src-tauri/src/vodka.rs), the settings.ini writes and
 * larp's F10 settings. Shown in the card's ⋯ → Options dialog and on the Graphics page. Inline, every change saves itself.
 */
function VodkaSettingsForm({ info, inline, onDone, onCancel }: { info: VodkaInfo; inline?: boolean; onDone?: () => void; onCancel?: () => void }) {
  const save = useVodka((s) => s.save);
  const [p, setP] = useState<VodkaPrefs>(() => normalized(info.prefs));
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);
  // inline (the Graphics page) saves each change by itself: editSeq counts edits, savedSeq the last one sent to a save
  const editSeq = useRef(0);
  const savedSeq = useRef(0);
  const [edits, setEdits] = useState(0);
  const edited = () => setEdits((editSeq.current += 1));
  // what is saved replaces the form, unless the form holds edits newer than the last save
  useEffect(() => {
    if (editSeq.current <= savedSeq.current) setP(normalized(info.prefs));
  }, [info.prefs]);
  // larp's F10 settings: read from (and written to) VODKA's settings.ini, not the launcher's prefs
  const [ut, setUt] = useState<UntestedList | null>(null);
  const [utEdits, setUtEdits] = useState<Record<string, string>>({});
  const [utOpen, setUtOpen] = useState(false);
  const [advanced, setAdvanced] = useState(false);
  useEffect(() => {
    if (!isTauri) return;
    invoke<UntestedList>("vodka_untested_get")
      .then(setUt)
      .catch(() => setUt({ path: null, items: [] }));
  }, [info.prefs]);
  const utChanged = Object.keys(utEdits).length;
  const set = <K extends keyof VodkaPrefs>(k: K, v: VodkaPrefs[K]) => {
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
        setUt(await invoke<UntestedList>("vodka_untested_set", { values: sent }));
        // keep what was changed again while saving
        setUtEdits((x) => Object.fromEntries(Object.entries(x).filter(([k, v]) => sent[k] !== v)));
      } catch (e) {
        setBusy(false);
        useApp.getState().toast({ kind: "error", title: tr("Untested settings not saved"), body: errText(e) });
        return;
      }
    }
    const ok = await save(p);
    setBusy(false);
    if (ok && auto) setSaved(true);
    if (ok && !auto) {
      useApp.getState().toast({ kind: "ok", title: tr("VODKA options saved"), body: tr("Used from the next start and pre-compile.") });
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
  const select = <K extends keyof VodkaPrefs>(k: K, opts: [string, string][]) => (
    <Select
      label={String(k)}
      className="w-full min-w-0"
      value={String(p[k] ?? "")}
      onChange={(v) => set(k, v as VodkaPrefs[K])}
      options={opts.map(([v, l]) => ({ value: v, label: tr(l) }))}
    />
  );
  const budget = (k: "streamBudget" | "cardBudget", label: string) => (
    <input
      className={cn(field, "text-right")}
      inputMode="numeric"
      placeholder={tr("VODKA's choice")}
      aria-label={tr(label)}
      value={p[k] ?? ""}
      onChange={(e) => {
        const n = Number.parseInt(e.target.value.replace(/\D/g, ""), 10);
        set(k, Number.isFinite(n) ? n : null);
      }}
    />
  );
  const [newKey, setNewKey] = useState("");
  const [newVal, setNewVal] = useState("");
  const setSetting = (k: string, v: string | null) => {
    setP((o) => {
      const s = { ...o.settings };
      if (v === null) delete s[k];
      else s[k] = v;
      return { ...o, settings: s };
    });
    edited();
  };
  const settingsRows = Object.entries(p.settings).sort(([a], [b]) => a.localeCompare(b));
  const utItems = ut?.items ?? [];
  const changedF10 = utItems.filter((i) => (utEdits[i.key] ?? i.value) !== "default").length;
  const body = (
    <div className="space-y-4 text-sm">
      <div className="grid items-start gap-4">
        <Group title="Game">
          <Row label="Console">{select("console", [
            ["series-s", "Series S"],
            ["series-x", "Series X"],
          ])}</Row>
          <Row label="Stream budget" hint="Memory VODKA may stream with, in MB. Empty is its own choice.">
            {budget("streamBudget", "Stream budget")}
          </Row>
          <Row label="Card budget" hint="Memory VODKA may keep for the card, in MB. Empty is its own choice.">
            {budget("cardBudget", "Card budget")}
          </Row>
          <Toggle
            label="Skip intro movies"
            hint="Starts past the opening scenes (the game plays them at 100× speed): the title's own -skipToIIS switch. Off by default."
            checked={p.skipIntro}
            onChange={(v) => set("skipIntro", v)}
          />
        </Group>

        <Group title="Launcher">
          <Toggle
            label="FurrVI menu"
            hint="Uses the FurrVI menu build beside VODKA, when one exists for the installed version."
            checked={p.menu}
            onChange={(v) => set("menu", v)}
          />
          <Toggle
            label="Override VODKA's settings.ini"
            hint="On: the values below replace the matching lines in settings.ini before every start (backed up first). Off: VODKA's own F10 decides."
            checked={p.overrideSettings}
            onChange={(v) => set("overrideSettings", v)}
          />
        </Group>

        <div className={cn("space-y-4", !p.overrideSettings && "opacity-50")}>
          <Group title="settings.ini">
            {settingsRows.map(([k, v]) => (
              <div key={k} className="grid grid-cols-[1fr_1fr_auto] items-center gap-2 py-1.5">
                <code className="truncate text-[12.5px] text-white/80">{k}</code>
                <input className={field} value={v} onChange={(e) => setSetting(k, e.target.value)} />
                <button type="button" aria-label={tr("Remove")} className="rounded-lg p-2 text-white/60 hover:bg-white/10" onClick={() => setSetting(k, null)}>
                  <Trash2 className="size-4" />
                </button>
              </div>
            ))}
            <div className="grid grid-cols-[1fr_1fr_auto] items-center gap-2 py-1.5">
              <input className={field} value={newKey} placeholder="frame_rate" onChange={(e) => setNewKey(e.target.value)} />
              <input className={field} value={newVal} placeholder={tr("value")} onChange={(e) => setNewVal(e.target.value)} />
              <button
                type="button"
                aria-label={tr("Add")}
                disabled={!newKey.trim()}
                className="rounded-lg p-2 text-white/80 hover:bg-white/10 disabled:opacity-30"
                onClick={() => {
                  setSetting(newKey.trim(), newVal);
                  setNewKey("");
                  setNewVal("");
                }}
              >
                <Plus className="size-4" />
              </button>
            </div>
          </Group>
        </div>

        <Group
          title="larp's F10 settings"
          right={
            utItems.length > 0 ? (
              <button type="button" className="cursor-pointer text-xs text-muted hover:text-white" onClick={() => setUtOpen((o) => !o)}>
                {utOpen ? tr("Hide") : tr("Show all {0}", utItems.length)}
              </button>
            ) : null
          }
        >
          <p className="py-1.5 text-[12.5px] text-muted">
            {ut?.path ? (changedF10 ? tr("{0} changed from default.", changedF10) : tr("All at default.")) : tr("Start {0} once to see them.", VODKA_INFO.label)}
          </p>
          {utOpen &&
            UT_PAGES.flatMap(([page, title]) => {
              const items = utItems.filter((i) => (i.section ?? "untested") === page);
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
            <Group title="Paths">
              <Stacked label="vodka.exe">
                <input className={field} value={p.exe} onChange={(e) => set("exe", e.target.value)} placeholder={info.exe} />
              </Stacked>
              <Stacked label="game_scarlett_master.exe">
                <input className={field} value={p.gameExe} onChange={(e) => set("gameExe", e.target.value)} placeholder={info.gameExe} />
              </Stacked>
              <Stacked label="Run folder (logs)">
                <input className={field} value={p.root} onChange={(e) => set("root", e.target.value)} placeholder={info.root} />
              </Stacked>
              <Stacked label={tr("Data (saves, settings.ini)")}>
                <input className={field} value={p.dataDir} onChange={(e) => set("dataDir", e.target.value)} placeholder={info.dataDir} />
              </Stacked>
              <Stacked label={tr("Cache (shaders)")}>
                <input className={field} value={p.cacheDir} onChange={(e) => set("cacheDir", e.target.value)} placeholder={info.cacheDir} />
              </Stacked>
              <Stacked label="Extra larp settings (test runs)" hint="LARP_ names only; they win over the settings above.">
                <input className={field} value={p.extraEnv ?? ""} onChange={(e) => set("extraEnv", e.target.value)} placeholder="LARP_RT=1; LARP_STREAMING_MB=1024" spellCheck={false} />
              </Stacked>
            </Group>
          </div>
        )}
      </div>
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
        <div className="mt-4 flex h-5 justify-end text-xs text-muted">{busy ? tr("Saving…") : saved ? tr("Saved") : null}</div>
      </div>
    );
  return (
    <Dialog open wide onOpenChange={(o) => !o && onCancel?.()} title={tr("VODKA options")} footer={buttons}>
      <div className="max-h-[62vh] overflow-y-auto pr-1">{body}</div>
    </Dialog>
  );
}

function VodkaOptions({ info, onClose }: { info: VodkaInfo; onClose: () => void }) {
  return <VodkaSettingsForm info={info} onDone={onClose} onCancel={onClose} />;
}

/** VODKA's settings on the Graphics page (the same as its card's ⋯ → Options), saved as they change. */
export function VodkaGraphicsPanel() {
  const info = useVodkaInfo();
  if (!info) return <p className="text-sm text-muted">{tr("Loading…")}</p>;
  return <VodkaSettingsForm info={info} inline />;
}
