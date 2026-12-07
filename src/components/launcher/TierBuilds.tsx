import { ArchiveItem } from "@/components/launcher/Archive";
import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { Cpu, Download, ExternalLink, FileDown, FileUp, FolderOpen, FolderSearch, Loader2, MoreHorizontal, RefreshCw, Trash2 } from "lucide-react";
import { exportTierSettings, importTierSettings } from "@/lib/settingsTransfer";
import { precompileOnly } from "@/components/launcher/GameControls";
import type { LauncherUpdate, Tier, TierBuildStatus, TierRelease } from "@/types/api";
import { invoke } from "@tauri-apps/api/core";
import { api, isTauri, openExternalUrl, pickFolder } from "@/services/api";
import { useApp } from "@/stores/app";
import { Button } from "@/components/ui/button";
import { ConfirmDialog, Dialog } from "@/components/ui/dialog";
import { Badge, KV, Panel } from "@/components/ui/primitives";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";
import { newer, useDarner, useDarnerInfo } from "@/components/launcher/Darner";
import { useAstra, useAstraInfo, usePotato } from "@/components/launcher/Astra";

/**
 * MID and HIGH as downloadable builds (GitHub releases of furrVIco/furrVI-mid and furrVI-high): one shared
 * status store, polled every second while a download runs and every 8 s otherwise, read by the Home cards,
 * PLAY (which turns into Download) and Settings → Updates.
 */

const ACTIVE = new Set(["checking", "downloading", "extracting"]);

interface TierBuildsStore {
  builds: Partial<Record<Tier, TierBuildStatus>>;
  latest: Partial<Record<Tier, TierRelease | { error: string }>>;
  checking: boolean;
  /** the latest launcher release against this launcher */
  launcher: LauncherUpdate | { error: string } | null;
  launcherBusy: boolean;
  /** downloads and starts the launcher's own update (the launcher then closes and restarts) */
  updateLauncher: () => Promise<void>;
  refresh: () => Promise<void>;
  install: (tier: Tier) => Promise<void>;
  remove: (tier: Tier) => Promise<void>;
  locate: (tier: Tier) => Promise<void>;
  check: () => Promise<void>;
}

const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));

export const useTierBuilds = create<TierBuildsStore>((set, get) => ({
  builds: {},
  latest: {},
  checking: false,
  launcher: null,
  launcherBusy: false,
  updateLauncher: async () => {
    set({ launcherBusy: true });
    try {
      await api.launcherUpdateInstall();
      // the launcher closes itself while the setup runs; nothing more happens here
    } catch (e) {
      set({ launcherBusy: false });
      useApp.getState().toast({ kind: "error", title: tr("Launcher not updated"), body: errText(e) });
    }
  },
  refresh: async () => {
    try {
      const list = await api.tierBuilds();
      const prev = get().builds;
      const next: Partial<Record<Tier, TierBuildStatus>> = {};
      for (const b of list) {
        next[b.tier] = b;
        // a download that just finished or failed: tell the user once, and refresh what PLAY will do
        const was = prev[b.tier]?.job?.step;
        const now = b.job?.step;
        if (was && ACTIVE.has(was) && now === "done") {
          useApp.getState().toast({ kind: "ok", title: tr("{0} build ready", b.tier.toUpperCase()), body: b.job?.message ?? "" });
          void useApp.getState().refreshPlan(b.tier);
        } else if (was && ACTIVE.has(was) && now === "failed") {
          useApp.getState().toast({ kind: "error", title: tr("{0} download failed", b.tier.toUpperCase()), body: b.job?.message ?? "" });
        }
      }
      set({ builds: next });
    } catch {
      /* the next poll tries again */
    }
  },
  install: async (tier) => {
    try {
      const s = await api.tierBuildInstall(tier);
      set({ builds: { ...get().builds, [tier]: s } });
      schedule(1000);
    } catch (e) {
      useApp.getState().toast({ kind: "error", title: tr("Download failed"), body: errText(e) });
    }
  },
  remove: async (tier) => {
    try {
      const s = await api.tierBuildDelete(tier, true);
      set({ builds: { ...get().builds, [tier]: s } });
      useApp.getState().toast({ kind: "ok", title: tr("{0} build deleted", tier.toUpperCase()), body: "" });
      void useApp.getState().refreshPlan(tier);
    } catch (e) {
      useApp.getState().toast({ kind: "error", title: tr("Delete failed"), body: errText(e) });
    }
  },
  locate: async (tier) => {
    const dir = await pickFolder(tr("Where is your {0} build? Pick the folder its setup installed to (or where you unzipped it)", tier.toUpperCase()));
    if (!dir) return;
    try {
      const s = await api.tierBuildLocate(tier, dir);
      set({ builds: { ...get().builds, [tier]: s } });
      useApp.getState().toast({ kind: "ok", title: tr("{0} build found", tier.toUpperCase()), body: `${s.dir ?? dir}${s.version ? ` · ${s.version}` : ""}` });
      void useApp.getState().refreshPlan(tier);
    } catch (e) {
      useApp.getState().toast({ kind: "error", title: tr("That isn't a {0} build", tier.toUpperCase()), body: errText(e) });
    }
  },
  check: async () => {
    set({ checking: true });
    const latest: Partial<Record<Tier, TierRelease | { error: string }>> = {};
    let launcher: LauncherUpdate | { error: string } | null = null;
    await Promise.all([
      ...(["mid", "high"] as Tier[]).map(async (t) => {
        try {
          latest[t] = await api.tierBuildCheck(t);
        } catch (e) {
          latest[t] = { error: errText(e) };
        }
      }),
      (async () => {
        try {
          launcher = await api.launcherUpdateCheck();
        } catch (e) {
          launcher = { error: errText(e) };
        }
      })(),
    ]);
    set({ latest, launcher, checking: false });
  },
}));

// one poller for the whole app
let timer: ReturnType<typeof setTimeout> | null = null;
let users = 0;
function schedule(ms?: number) {
  if (timer) clearTimeout(timer);
  if (users === 0) return;
  const busy = Object.values(useTierBuilds.getState().builds).some((b) => b?.job && ACTIVE.has(b.job.step));
  timer = setTimeout(async () => {
    await useTierBuilds.getState().refresh();
    schedule();
  }, ms ?? (busy ? 1000 : 8000));
}

/** The tier's build status, kept fresh while the component is on screen. */
export function useTierBuild(tier: Tier): TierBuildStatus | undefined {
  useEffect(() => {
    users++;
    if (users === 1) void useTierBuilds.getState().refresh().then(() => schedule());
    return () => {
      users--;
      if (users === 0 && timer) clearTimeout(timer);
    };
  }, []);
  return useTierBuilds((s) => s.builds[tier]);
}

export function jobActive(b: TierBuildStatus | undefined) {
  return !!b?.job && ACTIVE.has(b.job.step);
}

export function jobLabel(b: TierBuildStatus | undefined): string {
  const j = b?.job;
  if (!j) return "";
  if (j.step === "downloading") return j.total > 0 ? tr("Downloading {0}%", Math.floor((j.received / j.total) * 100)) : tr("Downloading");
  if (j.step === "extracting") return tr("Installing");
  if (j.step === "checking") return tr("Checking");
  return "";
}

/**
 * The three dots on a tier card: Locate a build folder (a MID / HIGH setup's, or one unzipped by hand: checked
 * before it is taken), open the build's folder, or delete it (after a confirmation). The original MID/HIGH
 * folders on this PC can be opened but not deleted from here.
 */
export function TierCardMenu({ tier, className }: { tier: Tier; className?: string }) {
  const b = useTierBuild(tier);
  const remove = useTierBuilds((s) => s.remove);
  const locate = useTierBuilds((s) => s.locate);
  const [open, setOpen] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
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

  if (!b) return null;
  const canDelete = b.source === "downloaded" && !jobActive(b);
  const item = "flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] text-white/85 transition-colors hover:bg-white/[0.08] disabled:cursor-not-allowed disabled:opacity-40";

  return (
    <div ref={ref} className={cn("relative", className)}>
      <button
        type="button"
        aria-label={tr("{0} build options", tier.toUpperCase())}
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
        <div role="menu" className="absolute bottom-[calc(100%+6px)] right-0 z-30 w-52 rounded-xl bg-[#14111c]/95 p-1 shadow-2xl ring-1 ring-white/10 backdrop-blur-xl">
          <button
            role="menuitem"
            type="button"
            className={item}
            disabled={jobActive(b)}
            title={tr("Pick the folder a {0} setup installed to, or where you unzipped the build", tier.toUpperCase())}
            onClick={(e) => {
              e.stopPropagation();
              setOpen(false);
              void locate(tier);
            }}
          >
            <FolderSearch className="size-4 text-white/60" />
            {tr("Locate…")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={item}
            disabled={!b.installed || !b.dir}
            onClick={(e) => {
              e.stopPropagation();
              setOpen(false);
              if (b.dir) void api.openPath(b.dir).catch((err) => useApp.getState().toast({ kind: "error", title: tr("Could not open the folder"), body: errText(err) }));
            }}
          >
            <FolderOpen className="size-4 text-white/60" />
            {tr("Open in Explorer")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={item}
            title={tr("Graphics and Game and host settings of {0} from a file", tier.toUpperCase())}
            onClick={(e) => {
              e.stopPropagation();
              setOpen(false);
              void importTierSettings(tier);
            }}
          >
            <FileDown className="size-4 text-white/60" />
            {tr("Import settings…")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={item}
            title={tr("Saves {0}'s graphics and Game and host settings to a file you can share", tier.toUpperCase())}
            onClick={(e) => {
              e.stopPropagation();
              setOpen(false);
              void exportTierSettings(tier);
            }}
          >
            <FileUp className="size-4 text-white/60" />
            {tr("Export settings…")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={item}
            disabled={jobActive(b)}
            title={tr("Translates every shader of the game ahead of time, so the first start doesn't stutter")}
            onClick={(e) => {
              e.stopPropagation();
              setOpen(false);
              void precompileOnly(tier, tier === "mid" ? "FurrVI MID" : "FurrVI HIGH");
            }}
          >
            <Cpu className="size-4 text-white/60" />
            {tr("Pre-compile shaders")}
          </button>
          <button
            role="menuitem"
            type="button"
            className={cn(item, canDelete && "text-[#f3b4b6] hover:bg-[#f3b4b6]/10")}
            disabled={!b.installed || !canDelete}
            title={b.source === "local" ? tr("This is the original build on this PC; only downloaded builds can be deleted here.") : undefined}
            onClick={(e) => {
              e.stopPropagation();
              setOpen(false);
              setConfirm(true);
            }}
          >
            <Trash2 className="size-4" />
            {tr("Delete")}
          </button>
          <ArchiveItem build={tier === "mid" ? "high" : tier} className={item} onDone={() => setOpen(false)} />
        </div>
      )}
      <ConfirmDialog
        open={confirm}
        onOpenChange={setConfirm}
        title={tr("Delete the {0} build?", tier.toUpperCase())}
        body={tr("This removes {0} from your computer. Your game files and saves stay. You can download the build again at any time.", b.dir ?? "")}
        confirmLabel={tr("Delete")}
        danger
        busy={busy}
        onConfirm={async () => {
          setBusy(true);
          await remove(tier);
          setBusy(false);
          setConfirm(false);
        }}
      />
    </div>
  );
}

/** A short "Download" / progress badge for a tier card that has no build yet. */
export function TierCardBadge({ tier, className }: { tier: Tier; className?: string }) {
  const b = useTierBuild(tier);
  if (!b || b.installed) return null;
  const active = jobActive(b);
  return (
    <span className={cn("inline-flex items-center gap-1 rounded-full bg-black/60 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-[0.1em] text-white/85 ring-1 ring-white/15", className)}>
      {active ? <Loader2 className="size-2.5 animate-spin" aria-hidden /> : <Download className="size-2.5" aria-hidden />} {active ? jobLabel(b) : tr("Download")}
    </span>
  );
}

const fmtSize = (n: number) => (n >= 1 << 30 ? `${(n / (1 << 30)).toFixed(1)} GB` : `${Math.max(1, Math.round(n / (1 << 20)))} MB`);

/** Settings → Updates: each build's installed and latest version, Check for updates, and Install update. */
export function TierUpdatesPanel() {
  const high = useTierBuild("high");
  const { latest, checking, check, install } = useTierBuilds();
  useEffect(() => {
    void check();
  }, [check]);

  return (
    <Panel>
      <div className="mb-1 flex items-center justify-between gap-2">
        <div className="text-[clamp(14px,1.5vh,16px)] font-medium text-strong">{tr("Game builds")}</div>
        <Button size="sm" variant="secondary" onClick={() => void check()} loading={checking}>
          <RefreshCw className="size-3.5" /> {tr("Check for updates")}
        </Button>
      </div>
      {/* MID isn't offered on Home any more: only HIGH here */}
      {([high] as (TierBuildStatus | undefined)[]).map((b, i) => {
        const tier = (["high"] as Tier[])[i];
        const rel = latest[tier];
        const release = rel && !("error" in rel) ? rel : null;
        const active = jobActive(b);
        const newer = !!release && !!b?.installed && b.source === "downloaded" && release.tag !== b.version;
        const missing = !!b && !b.installed;
        return (
          <div key={tier} className="border-t border-white/[0.06] py-3 first-of-type:border-t-0">
            <div className="flex items-center justify-between gap-3">
              <div className="min-w-0">
                <div className="flex items-center gap-2 font-semibold text-white">
                  {tier.toUpperCase()}
                  {b?.source === "local" && <Badge tone="muted">{tr("Your own build")}</Badge>}
                  {b?.source === "downloaded" && !newer && release && <Badge tone="ok">{tr("Up to date")}</Badge>}
                  {newer && <Badge tone="brand">{tr("Update available")}</Badge>}
                  {missing && <Badge tone="warn">{tr("Not downloaded")}</Badge>}
                </div>
                <a
                  href={b?.repoUrl}
                  onClick={(e) => {
                    e.preventDefault();
                    if (b?.repoUrl) void openExternalUrl(b.repoUrl);
                  }}
                  className="mt-0.5 inline-flex items-center gap-1 truncate font-mono text-[12px] text-muted hover:text-white"
                >
                  {b?.repo ?? `furrVIco/furrVI-${tier}`} <ExternalLink className="size-3" />
                </a>
              </div>
              {(missing || newer) && (
                <Button size="sm" variant="primary" disabled={active} loading={active} onClick={() => void install(tier)}>
                  <Download className="size-3.5" /> {active ? jobLabel(b) : missing ? tr("Download") : tr("Install update")}
                </Button>
              )}
            </div>
            <div className="mt-2 grid gap-0.5">
              <KV k="Installed" v={b?.source === "local" ? tr("Original scripts on this PC") : b?.version ?? (b?.installed ? tr("Unknown version") : "—")} />
              <KV
                k="Latest"
                v={rel ? ("error" in rel ? <span className="text-warn">{tr(rel.error)}</span> : `${release!.tag}${release!.size ? ` · ${fmtSize(release!.size)}` : ""}`) : checking ? tr("Checking…") : "—"}
              />
              {active && b?.job && <KV k="Progress" v={tr(b.job.message)} />}
              {!active && b?.job?.step === "failed" && <KV k="Last attempt" v={<span className="text-warn">{tr(b.job.message)}</span>} />}
            </div>
          </div>
        );
      })}
      <MaxAstraRows checking={checking} />
    </Panel>
  );
}

type Job = { running: boolean; failed: boolean; message: string; received: number; total: number } | null | undefined;

/** MAX (furrVIco/furrVI-max) and ASTRA (furrVIco/furrVI-astra): their own download commands, under the same Check for updates. */
function MaxAstraRows({ checking }: { checking: boolean }) {
  const max = useDarnerInfo();
  const astra = useAstraInfo();
  const potato = useAstraInfo("potato");
  const [latest, setLatest] = useState<{ max?: string | null; astra?: string | null; potato?: string | null }>({});
  useEffect(() => {
    if (checking || !isTauri) return;
    let live = true;
    void Promise.all([
      invoke<string | null>("darner_max_latest").catch(() => null),
      invoke<string | null>("astra_latest").catch(() => null),
      invoke<string | null>("astra_latest", { edition: "potato" }).catch(() => null),
    ]).then(([m, a, p]) => live && setLatest({ max: m, astra: a, potato: p }));
    return () => {
      live = false;
    };
  }, [checking]);
  const rows = [
    { key: "max", name: "MAX", repo: "furrVIco/furrVI-max", version: max?.maxVersion ?? null, own: !max?.maxVersion && !!max?.exeOk, job: max?.maxJob as Job, latest: latest.max, install: () => void useDarner.getState().install() },
    { key: "astra", name: "ASTRA", repo: "furrVIco/furrVI-astra", version: astra?.astraVersion ?? null, own: !astra?.astraVersion && !!astra?.exeOk, job: astra?.astraJob as Job, latest: latest.astra, install: () => void useAstra.getState().install() },
    { key: "potato", name: "POTATO", repo: "furrVIco/furrvi-potato", version: potato?.astraVersion ?? null, own: !potato?.astraVersion && !!potato?.exeOk, job: potato?.astraJob as Job, latest: latest.potato, install: () => void usePotato.getState().install() },

  ];
  return (
    <>
      {rows.map((r) => {
        const active = !!r.job?.running;
        const isNewer = !!r.version && !!r.latest && newer(r.latest, r.version);
        const missing = !r.version && !r.own;
        const pct = r.job && r.job.total > 0 ? tr("Downloading {0}%", Math.floor((r.job.received / r.job.total) * 100)) : tr("Downloading");
        return (
          <div key={r.key} className="border-t border-white/[0.06] py-3">
            <div className="flex items-center justify-between gap-3">
              <div className="min-w-0">
                <div className="flex items-center gap-2 font-semibold text-white">
                  {r.name}
                  {r.own && <Badge tone="muted">{tr("Your own build")}</Badge>}
                  {r.version && !isNewer && r.latest && <Badge tone="ok">{tr("Up to date")}</Badge>}
                  {isNewer && <Badge tone="brand">{tr("Update available")}</Badge>}
                  {missing && <Badge tone="warn">{tr("Not downloaded")}</Badge>}
                </div>
                <a
                  href={`https://github.com/${r.repo}`}
                  onClick={(e) => {
                    e.preventDefault();
                    void openExternalUrl(`https://github.com/${r.repo}`);
                  }}
                  className="mt-0.5 inline-flex items-center gap-1 truncate font-mono text-[12px] text-muted hover:text-white"
                >
                  {r.repo} <ExternalLink className="size-3" />
                </a>
              </div>
              {(missing || isNewer) && (
                <Button size="sm" variant="primary" disabled={active} loading={active} onClick={r.install}>
                  <Download className="size-3.5" /> {active ? pct : missing ? tr("Download") : tr("Install update")}
                </Button>
              )}
            </div>
            <div className="mt-2 grid gap-0.5">
              <KV k="Installed" v={r.own ? tr("Your own build") : r.version ?? "—"} />
              <KV k="Latest" v={r.latest ?? (checking || r.latest === undefined ? tr("Checking…") : "—")} />
              {active && r.job && <KV k="Progress" v={tr(r.job.message)} />}
              {!active && r.job?.failed && <KV k="Last attempt" v={<span className="text-warn">{tr(r.job.message)}</span>} />}
            </div>
          </div>
        );
      })}
    </>
  );
}

/** "v1.2.3" → [1, 2, 3]; a newer release has a larger tuple. */
function versionParts(tag: string): number[] {
  return (tag.match(/\d+/g) ?? []).map(Number);
}

export function isNewer(latest: string, installed: string): boolean {
  const a = versionParts(latest);
  const b = versionParts(installed);
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    const d = (a[i] ?? 0) - (b[i] ?? 0);
    if (d) return d > 0;
  }
  return false;
}

const CHECK_EVERY_MS = 30 * 60 * 1000;
/** answered "Later" this session: asked again at the next start, or for a newer release */
const later = new Set<string>();

/**
 * Looks for new MID / HIGH releases shortly after start and every 30 minutes, and asks before updating a build
 * the launcher manages. Nothing is downloaded without "Update now". The update copies the release's files over
 * the build in place; the launcher's settings, the game's own graphics settings and saves are not in that folder
 * and stay as they are.
 */
export function BuildUpdatePrompt() {
  const mid = useTierBuild("mid");
  const high = useTierBuild("high");
  const latest = useTierBuilds((s) => s.latest);
  const install = useTierBuilds((s) => s.install);
  const launcher = useTierBuilds((s) => s.launcher);
  const launcherBusy = useTierBuilds((s) => s.launcherBusy);
  const updateLauncher = useTierBuilds((s) => s.updateLauncher);
  const [, bump] = useState(0);

  useEffect(() => {
    // players' MID / HIGH download or update by themselves (the backend skips the developer's PC and, for HIGH,
    // cards that can't run it); followed here until done, which toasts and refreshes what PLAY will do
    let follow: ReturnType<typeof setTimeout> | null = null;
    const watch = async () => {
      await useTierBuilds.getState().refresh();
      const busy = Object.values(useTierBuilds.getState().builds).some((b) => b && jobActive(b));
      if (busy) follow = setTimeout(() => void watch(), 1500);
    };
    const auto = async () => {
      try {
        const started = await api.tierBuildsAuto();
        if (started.length > 0) await watch();
      } catch {
        /* offline or no builds folder: the next check tries again */
      }
    };
    const run = () => {
      void useTierBuilds.getState().check();
      void auto();
    };
    const first = setTimeout(run, 6000);
    const every = setInterval(run, CHECK_EVERY_MS);
    return () => {
      clearTimeout(first);
      clearInterval(every);
      if (follow) clearTimeout(follow);
    };
  }, []);

  const launcherRel = launcher && !("error" in launcher) && launcher.newer && !later.has(`launcher@${launcher.latest}`) ? launcher : null;
  if (launcherRel) {
    const closeLauncher = () => {
      later.add(`launcher@${launcherRel.latest}`);
      bump((n) => n + 1);
    };
    return (
      <Dialog
        open
        onOpenChange={(o) => !o && !launcherBusy && closeLauncher()}
        title={tr("FurrVI launcher update")}
        description={tr("FurrVI {0} is out. You have {1}.", launcherRel.latest, launcherRel.current)}
        footer={
          <>
            <Button variant="ghost" onClick={closeLauncher} disabled={launcherBusy}>{tr("Later")}</Button>
            <Button variant="primary" loading={launcherBusy} onClick={() => void updateLauncher()}>
              <Download className="h-4 w-4" /> {launcherBusy ? tr("Downloading…") : tr("Update now")}
            </Button>
          </>
        }
      >
        <div className="space-y-3 text-sm leading-relaxed text-soft">
          <p>{tr("FurrVI downloads the new setup ({0}), checks it, installs it and starts again by itself.", launcherRel.size ? `${Math.round(launcherRel.size / 1048576)} MB` : launcherRel.assetName)}</p>
          <p>{tr("Your settings, builds and saves stay as they are.")}</p>
          <p className="text-muted">{tr("Close the game first if it is running.")}</p>
          {launcherRel.htmlUrl && (
            <button type="button" onClick={() => void openExternalUrl(launcherRel.htmlUrl)} className="inline-flex cursor-pointer items-center gap-1.5 text-white/70 transition-colors hover:text-white">
              {tr("What's new")} <ExternalLink className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </Dialog>
    );
  }

  const offer = ([mid, high] as (TierBuildStatus | undefined)[])
    .map((b) => {
      const rel = b && latest[b.tier];
      if (!b || !rel || "error" in rel || b.source !== "downloaded" || !b.version || jobActive(b)) return null;
      if (!isNewer(rel.tag, b.version) || later.has(`${b.tier}@${rel.tag}`)) return null;
      return { b, rel };
    })
    .find(Boolean);
  if (!offer) return null;
  const { b, rel } = offer;
  const name = b.tier.toUpperCase();
  const close = () => {
    later.add(`${b.tier}@${rel.tag}`);
    bump((n) => n + 1);
  };

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && close()}
      title={tr("{0} update available", name)}
      description={tr("FurrVI {0} {1} is out. You have {2}.", name, rel.tag, b.version)}
      footer={
        <>
          <Button variant="ghost" onClick={close}>{tr("Later")}</Button>
          <Button
            variant="primary"
            onClick={() => {
              close();
              void install(b.tier);
            }}
          >
            <Download className="h-4 w-4" /> {tr("Update now")}
          </Button>
        </>
      }
    >
      <div className="space-y-3 text-sm leading-relaxed text-soft">
        <p>{tr("Only the build's own files are replaced ({0}).", rel.size ? `${Math.round(rel.size / 1048576)} MB` : rel.assetName)}</p>
        <p>{tr("Your launcher settings, the game's graphics settings and your saves stay as they are.")}</p>
        <p className="text-muted">{tr("Close the game first if it is running.")}</p>
        {rel.htmlUrl && (
          <button type="button" onClick={() => void openExternalUrl(rel.htmlUrl)} className="inline-flex cursor-pointer items-center gap-1.5 text-white/70 transition-colors hover:text-white">
            {tr("What's new")} <ExternalLink className="h-3.5 w-3.5" />
          </button>
        )}
      </div>
    </Dialog>
  );
}

/** Settings → Updates: this launcher against its latest GitHub release, with a consented update. */
export function LauncherUpdatePanel({ version }: { version?: string }) {
  const { launcher, checking, check, launcherBusy, updateLauncher } = useTierBuilds();
  const [confirm, setConfirm] = useState(false);
  useEffect(() => {
    if (!useTierBuilds.getState().launcher) void check();
  }, [check]);
  const rel = launcher && !("error" in launcher) ? launcher : null;
  return (
    <Panel>
      <div className="mb-1 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-[clamp(14px,1.5vh,16px)] font-medium text-strong">
          {tr("FurrVI launcher")}
          {rel?.edition && <Badge tone="cyan">{tr(rel.edition)}</Badge>}
          {rel && (rel.newer ? <Badge tone="brand">{tr("Update available")}</Badge> : <Badge tone="ok">{tr("Up to date")}</Badge>)}
        </div>
        <Button size="sm" variant="secondary" onClick={() => void check()} loading={checking}>
          <RefreshCw className="size-3.5" /> {tr("Check for updates")}
        </Button>
      </div>
      <div className="grid gap-0.5 py-2">
        <KV k="Installed" v={version ?? rel?.current ?? "?"} />
        <KV
          k="Latest"
          v={launcher ? ("error" in launcher ? <span className="text-warn">{tr(launcher.error)}</span> : `${launcher.latest}${launcher.size ? ` · ${fmtSize(launcher.size)}` : ""}`) : checking ? tr("Checking…") : "—"}
        />
      </div>
      {rel?.newer && (
        <div className="flex justify-end">
          <Button size="sm" variant="primary" loading={launcherBusy} onClick={() => setConfirm(true)}>
            <Download className="size-3.5" /> {launcherBusy ? tr("Downloading…") : tr("Update now")}
          </Button>
        </div>
      )}
      <p className="mt-2 text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">
        {tr("FurrVI checks for a new launcher when it starts and every 30 minutes, and asks before updating. The update downloads the new setup from GitHub, checks it, installs it and starts FurrVI again. Settings, builds and saves stay.")}
      </p>
      <ConfirmDialog
        open={confirm}
        onOpenChange={setConfirm}
        title={tr("Update the launcher?")}
        body={rel ? tr("FurrVI {0} replaces {1}. FurrVI closes, installs the update and starts again.", rel.latest, rel.current) : ""}
        confirmLabel={tr("Update now")}
        busy={launcherBusy}
        onConfirm={() => {
          setConfirm(false);
          void updateLauncher();
        }}
      />
    </Panel>
  );
}
