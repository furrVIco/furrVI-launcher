// KELVAROK as a card beside MAX, ASTRA and VODKA. Play starts the game directly through
// bin\native\kelvaroq-engine.exe with the Graphics page's settings written first (never Kelvarok's GUI launcher);
// its output goes to a log in KELVAROK's run folder. Its ⋯ menu: Options, Locate kelvarok-engine.exe,
// Open in Explorer, Download/Update, Archive.
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, Download, FolderOpen, FolderSearch, Loader2, MoreHorizontal, RotateCcw, SlidersHorizontal } from "lucide-react";
import { api, isTauri } from "@/services/api";
import { useApp } from "@/stores/app";
import { useAstra, usePotato } from "@/components/launcher/Astra";
import { useDarner } from "@/components/launcher/Darner";
import { useVodka } from "@/components/launcher/Vodka";
import { ArchiveItem } from "@/components/launcher/Archive";
import { PlayGlyph } from "@/components/ui/play-glyph";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Select, Slider } from "@/components/ui/controls";
import { Badge } from "@/components/ui/primitives";
import { Group, Row, Stacked, Toggle } from "@/components/launcher/SettingsForm";
import { themedArt } from "@/lib/themes";
import { boolPair, byGroup, isOn, kelvarokBadge, kelvarokDir, newer, numberBounds, presetDiffCount } from "@/lib/kelvarok";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";
import type { KelvarokInfo, KelvarokPrefs, KelvarokSetting } from "@/types/api";

/** The KELVAROK card's name and blurb (shaped like VODKA's INFO). */
export const KELVAROK_INFO = {
  label: "KELVAROK",
  sub: "console-compat runtime",
  desc: "Kelvarok's own launcher as a third build: its settings, its folders and its engine.",
  hue: "hue-rotate(120deg) saturate(1.1)",
};

const EMPTY: KelvarokInfo = {
  prefs: {
    exe: "",
    gameExe: "",
    root: "",
    selected: false,
    console: "series-s",
    skipIntro: false,
    menu: false,
    overrideSettings: false,
    settings: {},
    extraEnv: "",
  },
  exe: "",
  gameExe: "",
  root: "",
  titleHome: "",
  graphicsFile: "",
  settingsFile: "",
  exeOk: false,
  gameOk: false,
  kelvarokDir: null,
  kelvarokVersion: null,
  kelvarokJob: null,
  catalogue: [],
};

const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));

interface KelvarokStore {
  info: KelvarokInfo | null;
  refresh: () => Promise<void>;
  save: (p: KelvarokPrefs) => Promise<boolean>;
  select: (on: boolean) => Promise<void>;
  /** downloads or updates KELVAROK and follows the job until it ends */
  install: () => Promise<void>;
  /** starts the game through KELVAROK; the run log's path comes back */
  launch: () => Promise<string>;
  /** the latest release's version, asked when a menu opens */
  latest: () => Promise<string | null>;
}

export const useKelvarok = create<KelvarokStore>((set, get) => ({
  info: null,
  refresh: async () => {
    if (!isTauri) return set({ info: EMPTY });
    try {
      set({ info: await invoke<KelvarokInfo>("kelvarok_get") });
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
      set({ info: await invoke<KelvarokInfo>("kelvarok_save", { prefs }) });
      // one card selected on Home: the others let go (the launcher saved that too), so their cards read again
      if (prefs.selected) {
        void useDarner.getState().refresh();
        void useAstra.getState().refresh();
        void usePotato.getState().refresh();
        void useVodka.getState().refresh();
      }
      return true;
    } catch (e) {
      useApp.getState().toast({ kind: "error", title: tr("KELVAROK settings not saved"), body: errText(e) });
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
      if (isTauri) await invoke("kelvarok_install");
    } catch (e) {
      toast({ kind: "error", title: tr("KELVAROK download failed"), body: errText(e) });
      return;
    }
    for (;;) {
      await get().refresh();
      const j = get().info?.kelvarokJob;
      if (!j?.running) {
        if (j) toast({ kind: j.failed ? "error" : "ok", title: KELVAROK_INFO.label, body: j.message });
        return;
      }
      await new Promise<void>((r) => setTimeout(r, 1000));
    }
  },
  launch: async () => {
    if (!isTauri) return "";
    const log = await invoke<string>("kelvarok_launch");
    const app = useApp.getState();
    app.toast({
      kind: "info",
      title: tr("KELVAROK is starting"),
      body: tr("Its output goes to {0}. The first start of a session holds at the menu while its pipelines are made.", log),
    });
    if (app.config?.app.minimize === "minimize-on-launch") {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      void getCurrentWindow().minimize();
    }
    // the game shows up a few seconds later
    setTimeout(() => void app.refreshRuntime(), 4000);
    return log;
  },
  latest: async () => (isTauri ? invoke<string | null>("kelvarok_latest") : null),
}));

export function useKelvarokInfo() {
  const info = useKelvarok((s) => s.info);
  const refresh = useKelvarok((s) => s.refresh);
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

/** PLAY for KELVAROK (Home shows the shared PlayButton's Close while any game runs). */
export function KelvarokPlayButton({ className }: { className?: string }) {
  const info = useKelvarokInfo();
  const install = useKelvarok((s) => s.install);
  const launch = useKelvarok((s) => s.launch);
  const toast = useApp((s) => s.toast);
  const [busy, setBusy] = useState(false);
  const play = async () => {
    setBusy(true);
    try {
      await launch();
    } catch (e) {
      toast({ kind: "error", title: tr("Launch failed"), body: errText(e) });
    } finally {
      setTimeout(() => setBusy(false), 4000);
    }
  };
  const job = info?.kelvarokJob;
  if (info && (!info.exeOk || job?.running)) {
    const pct = job?.running && job.total > 0 ? ` ${Math.floor((job.received * 100) / job.total)}%` : "";
    return (
      <button
        onClick={() => void install()}
        disabled={!!job?.running}
        title={tr("Downloads or updates {0}", KELVAROK_INFO.label)}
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

/** The KELVAROK photo card (same look as MAX / ASTRA / VODKA). */
export function KelvarokCard({ selected, onSelect }: { selected: boolean; onSelect: () => void }) {
  const theme = useApp((s) => s.config?.app.theme);
  const themed = !!theme && theme !== "night";
  const info = useKelvarokInfo();
  const [failed, setFailed] = useState(false);
  // the latest release, for the version badge: asked once an installed version is known
  const [latest, setLatest] = useState<string | null>(null);
  useEffect(() => {
    if (!info?.kelvarokVersion) return;
    let live = true;
    void useKelvarok.getState().latest().then(
      (v) => live && setLatest(v ?? null),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [info?.kelvarokVersion]);
  const meta = KELVAROK_INFO;
  const notSet = !!info && !info.exeOk;
  const badge = kelvarokBadge(info?.kelvarokVersion, latest);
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
            {info?.kelvarokVersion && <span className="font-mono text-[10.5px] leading-none text-white/55">{info.kelvarokVersion}</span>}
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
      <KelvarokMenu className="absolute right-[0.7em] top-[0.7em] z-10" />
    </div>
  );
}

async function pickExe(title: string, defaultPath?: string): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ title, multiple: false, defaultPath, filters: [{ name: "exe", extensions: ["exe"] }] });
  return typeof r === "string" ? r : null;
}

function KelvarokMenu({ className }: { className?: string }) {
  const info = useKelvarokInfo();
  const save = useKelvarok((s) => s.save);
  const buildsDir = useApp((s) => s.config?.paths.buildsDir ?? null);
  const [open, setOpen] = useState(false);
  // the latest release, asked when the menu opens: "Update KELVAROK" only when the installed one is behind it
  const [latest, setLatest] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    let live = true;
    void useKelvarok.getState().latest().then(
      (v) => live && setLatest(v ?? null),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [open]);
  const behind = !!(info?.kelvarokVersion && latest && newer(latest, info.kelvarokVersion));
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
        aria-label={tr("{0} build options", KELVAROK_INFO.label)}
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
            title={tr("Pick kelvarok-engine.exe")}
            onClick={act(async () => {
              const p = await pickExe(tr("Locate kelvarok-engine.exe"), info?.exe || info?.kelvarokDir || kelvarokDir(buildsDir, null) || undefined);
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
          {(!info?.kelvarokVersion || behind) && (
            <button
              role="menuitem"
              type="button"
              className={item}
              disabled={!!info?.kelvarokJob?.running}
              title={tr("Downloads or updates {0}", KELVAROK_INFO.label)}
              onClick={act(() => void useKelvarok.getState().install())}
            >
              <Download className="size-4 text-white/60" />
              {info?.kelvarokVersion ? tr("Update KELVAROK ({0} → {1})", info.kelvarokVersion, latest ?? "") : tr("Download KELVAROK")}
            </button>
          )}
          {/* No pre-compile entry: the backend contract has no KELVAROK pre-compile command (yet). */}
          <ArchiveItem build="kelvarok" className={item} onDone={() => setOpen(false)} />
        </div>
      )}
      {options && info && <KelvarokOptions info={info} onClose={() => setOptions(false)} />}
    </div>
  );
}

const field = "h-9 w-full rounded-lg bg-white/[0.06] px-3 text-[13px] text-strong ring-1 ring-inset ring-white/[0.12] outline-none focus:ring-white/40";

function normalized(p: KelvarokPrefs): KelvarokPrefs {
  return {
    ...p,
    console: p.console === "series-x" ? "series-x" : "series-s",
    // sorted, so the form's dirty check compares the settings and not their order
    settings: Object.fromEntries(Object.entries(p.settings ?? {}).sort(([a], [b]) => a.localeCompare(b))),
    extraEnv: p.extraEnv ?? "",
  };
}

/**
 * Every KELVAROK choice the card keeps (kelvarok.json, written by src-tauri/src/kelvarok.rs): the launcher's own
 * options and Kelvarok's settings catalogue. Shown in the card's ⋯ → Options dialog and on the Graphics page.
 * Inline, every change saves itself.
 */
function KelvarokSettingsForm({ info, inline, onDone, onCancel }: { info: KelvarokInfo; inline?: boolean; onDone?: () => void; onCancel?: () => void }) {
  const save = useKelvarok((s) => s.save);
  const [p, setP] = useState<KelvarokPrefs>(() => normalized(info.prefs));
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);
  const [advanced, setAdvanced] = useState(false);
  // inline (the Graphics page) saves each change by itself: editSeq counts edits, savedSeq the last one sent to a save
  const editSeq = useRef(0);
  const savedSeq = useRef(0);
  const [edits, setEdits] = useState(0);
  const edited = () => setEdits((editSeq.current += 1));
  // what is saved replaces the form, unless the form holds edits newer than the last save
  useEffect(() => {
    if (editSeq.current <= savedSeq.current) setP(normalized(info.prefs));
  }, [info.prefs]);
  const set = <K extends keyof KelvarokPrefs>(k: K, v: KelvarokPrefs[K]) => {
    setP((x) => ({ ...x, [k]: v }));
    edited();
  };
  const setSetting = (k: string, v: string | null) => {
    setP((o) => {
      const s = { ...o.settings };
      if (v === null) delete s[k];
      else s[k] = v;
      return { ...o, settings: s };
    });
    edited();
  };
  const dirty = JSON.stringify(p) !== JSON.stringify(normalized(info.prefs));
  const submit = async (auto = false) => {
    savedSeq.current = editSeq.current;
    setBusy(true);
    const ok = await save(p);
    setBusy(false);
    if (ok && auto) setSaved(true);
    if (ok && !auto) {
      useApp.getState().toast({ kind: "ok", title: tr("KELVAROK options saved"), body: tr("Used from the next start.") });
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

  const resetGroup = (g: string) => {
    const keys = new Set(info.catalogue.filter((s) => s.group === g).map((s) => s.key));
    setP((o) => ({ ...o, settings: Object.fromEntries(Object.entries(o.settings).filter(([k]) => !keys.has(k))) }));
    edited();
  };
  const resetAll = () => {
    setP((o) => ({ ...o, settings: {} }));
    edited();
  };
  const diff = presetDiffCount(info.catalogue, p.settings, null);

  const rowFor = (s: KelvarokSetting) => {
    const v = p.settings[s.key] ?? s.value ?? s.default ?? "";
    const over = p.settings[s.key] !== undefined;
    const hint = s.hint ?? undefined;
    if (s.kind === "bool") {
      const [on, off] = boolPair(s);
      return <Toggle key={s.key} label={s.label} hint={hint} checked={isOn(v)} onChange={(b) => setSetting(s.key, b ? on : off)} />;
    }
    if (s.kind === "select" && (s.values?.length ?? 0) > 0) {
      const options = (s.values ?? []).map(([value, label]) => ({ value, label }));
      // a file value the catalogue no longer lists stays selectable
      if (v && !options.some((o) => o.value === v)) options.unshift({ value: v, label: v });
      // nothing set and no default: say so instead of an empty pill
      if (!v) options.unshift({ value: "", label: `${tr("Game's default")}${s.default ? ` (${s.default})` : ""}` });
      return (
        <Row key={s.key} label={s.label} hint={hint} strong={over}>
          <Select label={s.label} className="w-full min-w-0" value={v} onChange={(nv) => setSetting(s.key, nv)} options={options} />
        </Row>
      );
    }
    if (s.kind === "number") {
      const b = numberBounds(s);
      const n = Number(v);
      return (
        <Row key={s.key} label={s.label} hint={hint} strong={over}>
          {b ? (
            <Slider
              label={s.label}
              value={Number.isFinite(n) ? Math.min(b.max, Math.max(b.min, n)) : b.min}
              min={b.min}
              max={b.max}
              step={b.step}
              onChange={(x) => setSetting(s.key, String(x))}
            />
          ) : (
            <input className={field} inputMode="numeric" aria-label={tr(s.label)} value={v} onChange={(e) => setSetting(s.key, e.target.value)} />
          )}
        </Row>
      );
    }
    return (
      <Row key={s.key} label={s.label} hint={hint} strong={over}>
        <input className={field} aria-label={tr(s.label)} value={v} onChange={(e) => setSetting(s.key, e.target.value)} />
      </Row>
    );
  };

  const body = (
    <div className="space-y-4 text-sm">
      <div className="grid items-start gap-4">
        <Group title="Game">
          <Row label="Console">
            <Select
              label="Console"
              className="w-full min-w-0"
              value={p.console}
              onChange={(v) => set("console", v === "series-x" ? "series-x" : "series-s")}
              options={[
                { value: "series-s", label: "Series S" },
                { value: "series-x", label: "Series X" },
              ]}
            />
          </Row>
          <Toggle
            label="Skip intro movies"
            hint="Starts past the opening scenes: the title's own -skipToIIS switch. Off by default."
            checked={p.skipIntro}
            onChange={(v) => set("skipIntro", v)}
          />
        </Group>

        <Group title="Launcher">
          <Toggle
            label="FurrVI menu"
            hint="Uses the FurrVI menu build beside KELVAROK, when one exists for the installed version."
            checked={p.menu}
            onChange={(v) => set("menu", v)}
          />
          <Toggle
            label="Override Kelvarok's settings"
            hint="On: the values below replace Kelvarok's own before every start (backed up first). Off: Kelvarok's own UI decides."
            checked={p.overrideSettings}
            onChange={(v) => set("overrideSettings", v)}
          />
        </Group>

        <div className="flex items-center justify-between gap-3 px-1">
          <p className="text-[12.5px] text-muted">{diff > 0 ? tr("{0} settings differ", diff) : tr("All at default.")}</p>
          <button
            type="button"
            disabled={!Object.keys(p.settings).length}
            onClick={resetAll}
            className="flex cursor-pointer items-center gap-1.5 text-xs text-muted hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
          >
            <RotateCcw className="size-3.5" />
            {tr("Reset to defaults")}
          </button>
        </div>

        {/* the catalogue has no preset concept (no preset field, no preset list in KelvarokInfo): no preset chips */}
        <div className={cn("grid items-start gap-4", !p.overrideSettings && "opacity-50")}>
          {byGroup(info.catalogue).map(([g, items]) => (
            <Group
              key={g}
              title={g}
              right={
                <button
                  type="button"
                  disabled={!items.some((s) => p.settings[s.key] !== undefined)}
                  onClick={() => resetGroup(g)}
                  className="cursor-pointer text-xs text-muted hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                >
                  {tr("Reset")}
                </button>
              }
            >
              {items.map(rowFor)}
            </Group>
          ))}
        </div>
      </div>

      <div>
        <button type="button" onClick={() => setAdvanced((a) => !a)} className="flex cursor-pointer items-center gap-1.5 text-[13px] text-muted hover:text-white">
          <ChevronDown className={cn("h-4 w-4 transition-transform", advanced && "rotate-180")} /> {tr("Advanced")}
        </button>
        {advanced && (
          <div className="mt-3 grid items-start gap-4">
            <Group title="Paths">
              <Stacked label="kelvarok-engine.exe">
                <input className={field} value={p.exe} onChange={(e) => set("exe", e.target.value)} placeholder={info.exe} />
              </Stacked>
              <Stacked label="game_scarlett_master.exe">
                <input className={field} value={p.gameExe} onChange={(e) => set("gameExe", e.target.value)} placeholder={info.gameExe} />
              </Stacked>
              <Stacked label="Run folder (logs)">
                <input className={field} value={p.root} onChange={(e) => set("root", e.target.value)} placeholder={info.root} />
              </Stacked>
              <Stacked label="Extra settings (test runs)" hint="NAME=value pairs; they win over the settings above.">
                <input className={field} value={p.extraEnv} onChange={(e) => set("extraEnv", e.target.value)} placeholder="process_priority=above_normal" spellCheck={false} />
              </Stacked>
            </Group>
            <Group title="Files">
              <div className="space-y-0.5 py-2 text-xs text-muted">
                <div className="truncate">{tr("Title home: {0}", info.titleHome)}</div>
                <div className="truncate">{tr("Graphics file: {0}", info.graphicsFile)}</div>
                <div className="truncate">{tr("Settings file: {0}", info.settingsFile)}</div>
              </div>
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
    <Dialog open wide onOpenChange={(o) => !o && onCancel?.()} title={tr("KELVAROK options")} footer={buttons}>
      <div className="max-h-[62vh] overflow-y-auto pr-1">{body}</div>
    </Dialog>
  );
}

function KelvarokOptions({ info, onClose }: { info: KelvarokInfo; onClose: () => void }) {
  return <KelvarokSettingsForm info={info} onDone={onClose} onCancel={onClose} />;
}

/** KELVAROK's settings on the Graphics page (the same as its card's ⋯ → Options), saved as they change. */
export function KelvarokGraphicsPanel() {
  const info = useKelvarokInfo();
  if (!info) return <p className="text-sm text-muted">{tr("Loading…")}</p>;
  return <KelvarokSettingsForm info={info} inline />;
}
