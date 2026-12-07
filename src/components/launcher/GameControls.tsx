import { useState } from "react";
import { Download as DownloadIcon } from "lucide-react";
import { jobActive, jobLabel, useTierBuild, useTierBuilds } from "@/components/launcher/TierBuilds";
import { Loader2, Pause, Power, RotateCcw, ShieldAlert } from "lucide-react";
import type { LaunchPlan, Tier } from "@/types/api";
import { api, isTauri, windowAction } from "@/services/api";
import { useApp, type Launching } from "@/stores/app";
import { Button } from "@/components/ui/button";
import { ConfirmDialog, Dialog } from "@/components/ui/dialog";
import { StatusIcon } from "@/components/ui/primitives";
import { tierLabel } from "@/lib/format";
import { BANDING_NOTICE } from "@/lib/graphicsRules";
import { cn } from "@/lib/cn";
import { PlayGlyph } from "@/components/ui/play-glyph";

import { tr } from "@/lib/i18n";
/** Starts a tier now (after its plan is ready): the launch call, HIGH's F1 settings taken over, the overlay's next steps.
 *  Outside the Play button, so a launch that waited for shaders still starts after the page changed. */
export async function launchNow(tier: Tier) {
  const st = useApp.getState();
  const plan = await st.refreshPlan(tier);
  if (!plan || !plan.ready) {
    st.setLaunching(null);
    st.toast({ kind: "error", title: tr("{0} can't start yet", tierLabel(tier)), body: plan?.blockers.join("\n") ?? "" });
    return;
  }
  const shaders = useApp.getState().launching?.shaders;
  try {
    await api.launch(tier);
    // HIGH: a start can take over console / DLSS / frame generation chosen in the game's F1 menu
    if (tier === "high") {
      const c = await api.configGet().catch(() => null);
      if (c) useApp.setState((s) => ({ config: s.config ? { ...s.config, graphics: c.graphics } : c }));
    }
    useApp.getState().setLaunching({ tier, since: Date.now(), shaders });
    if (useApp.getState().config?.app.minimize === "minimize-on-launch") void windowAction("minimize");
  } catch (e) {
    useApp.getState().setLaunching(null);
    useApp.getState().toast({ kind: "error", title: tr("Launch failed"), body: errMsg(e) });
  } finally {
    void useApp.getState().refreshRuntime();
  }
}

/** "Pre-compile and play": the launch screen shows the shaders as its first step, then the game starts by itself.
 *  Stopping it (or a failure) still starts the game; the shaders done so far stay in the cache. */
export async function precompileThenPlay(tier: Tier, custom?: { id: string; name: string; launch: () => Promise<void> }) {
  const key = custom ? `custom:${custom.id}` : tier;
  const since = Date.now();
  let shaders: NonNullable<Launching["shaders"]> = { state: "running", count: 0, pct: null };
  const show = (s: Partial<NonNullable<Launching["shaders"]>>) => {
    shaders = { ...shaders, ...s };
    // "Hide" closes the screen; it comes back when the game starts
    const l = useApp.getState().launching;
    if (l && l.tier === tier && l.since === since) useApp.getState().setLaunching({ ...l, shaders });
  };
  useApp.getState().setLaunching({ tier, since, shaders, custom: custom?.name });
  const go = () => (custom ? custom.launch() : launchNow(tier));
  try {
    await api.shaderStart(key);
  } catch (e) {
    show({ state: "failed", note: errMsg(e) });
    return go();
  }
  for (;;) {
    await new Promise((r) => setTimeout(r, 1500));
    const t = (await api.shaderTargets().catch(() => null))?.find((x) => x.key === key);
    const job = t?.job;
    if (!job) break;
    if (job.step === "running") {
      if (job.phase === "pipelines" || job.phase === "library") {
        show({ count: job.shaders, pct: job.percent, pipelines: true });
        continue;
      }
      const pct = job.percent ?? (t?.last?.shaders ? Math.min(99, Math.round((job.shaders / t.last.shaders) * 100)) : null);
      show({ count: job.shaders, pct });
      continue;
    }
    show(job.step === "done" ? { state: "done", count: job.shaders, pct: 100 } : { state: job.step === "stopped" ? "skipped" : "failed", note: job.message });
    break;
  }
  // the launch screen again if it was hidden meanwhile
  if (!useApp.getState().launching) useApp.getState().setLaunching({ tier, since, shaders, custom: custom?.name });
  await go();
}

/** A build's shaders pre-compiled in the background, from its menu (no game start): a toast now and when done. */
export async function precompileOnly(key: string, label: string) {
  const toast = useApp.getState().toast;
  try {
    await api.shaderStart(key);
  } catch (e) {
    toast({ kind: "error", title: tr("Could not pre-compile shaders"), body: errMsg(e) });
    return;
  }
  toast({ kind: "info", title: tr("{0}: pre-compiling shaders", label), body: tr("A few minutes in the background. Progress: Tools → Pre-compile shaders.") });
  for (;;) {
    await new Promise((r) => setTimeout(r, 3000));
    const job = (await api.shaderTargets().catch(() => null))?.find((x) => x.key === key)?.job;
    if (!job || job.step === "running") {
      if (job) continue;
      return;
    }
    toast({ kind: job.step === "done" ? "ok" : job.step === "stopped" ? "info" : "error", title: tr("{0}: shaders", label), body: [tr(job.message), job.driver ? tr(job.driver) : ""].filter(Boolean).join("\n") });
    return;
  }
}

/** Whether a build should be offered a pre-compile before it starts: it can, it never did (or the build changed),
 *  none runs, and the player didn't say "don't ask again" for it. */
export async function shouldNudge(key: string): Promise<boolean> {
  if (localStorage.getItem(`furrvi.shaderNudge.${key}`) === "skip") return false;
  const t = (await api.shaderTargets().catch(() => null))?.find((x) => x.key === key);
  return !!t && t.supported && !t.current && t.job?.step !== "running";
}

/** One empty list, so the store selector below returns the same value while nothing runs (a new [] each read loops React). */
const NO_PROCESSES: never[] = [];

function errMsg(e: unknown) {
  return e instanceof Error ? e.message : String(e);
}

/** Confirmation + close for the running game. Never closes anything without the user's OK. */
export function useCloseGame() {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const toast = useApp((s) => s.toast);
  const refresh = useApp((s) => s.refreshRuntime);
  const processes = useApp((s) => s.runtime?.processes ?? NO_PROCESSES);
  const dialog = (
    <ConfirmDialog
      open={open}
      onOpenChange={setOpen}
      title={tr("Close the running game?")}
      danger
      busy={busy}
      confirmLabel={tr("Close game")}
      body={
        <>
          <p>{tr("Unsaved progress in the game is lost. FurrVI will end:")}</p>
          <ul className="mt-2 space-y-1 font-mono text-xs text-muted">
            {processes.map((p) => (
              <li key={p.pid}>{tr("{0} · pid {1}", tr(p.name), tr(p.pid))}{p.tier ? ` · ${tierLabel(p.tier)}` : ""}
              </li>
            ))}
            {processes.length === 0 && <li>{tr("No game process is running right now.")}</li>}
          </ul>
        </>
      }
      onConfirm={async () => {
        setBusy(true);
        try {
          const msgs = await api.closeGame(true);
          toast({ kind: "ok", title: tr("Game closed"), body: msgs.join("\n") });
          setOpen(false);
        } catch (e) {
          toast({ kind: "error", title: tr("Could not close the game"), body: errMsg(e) });
        } finally {
          setBusy(false);
          void refresh();
        }
      }}
    />
  );
  return { open: () => setOpen(true), dialog };
}

export function useRestartGame(tier: Tier) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const toast = useApp((s) => s.toast);
  const refresh = useApp((s) => s.refreshRuntime);
  const dialog = (
    <ConfirmDialog
      open={open}
      onOpenChange={setOpen}
      title={tr("Restart the game?")}
      busy={busy}
      confirmLabel={tr("Restart")}
      body={
        <>
          <p>{tr(BANDING_NOTICE)}</p>
          <p className="mt-2 text-muted">{tr("FurrVI closes the running game (unsaved progress is lost), waits for it to exit, then starts the same build again with your saved settings.")}</p>
        </>
      }
      onConfirm={async () => {
        setBusy(true);
        try {
          const snap = await api.restartGame(true, tier);
          setOpen(false);
          // MID / HIGH show their launch progress; the other builds start on their own
          if (snap) useApp.getState().setLaunching({ tier, since: Date.now() });
        } catch (e) {
          toast({ kind: "error", title: tr("Restart failed"), body: errMsg(e) });
        } finally {
          setBusy(false);
          void refresh();
        }
      }}
    />
  );
  return { open: () => setOpen(true), dialog };
}

export function PreflightList({ plan }: { plan: LaunchPlan }) {
  return (
    <ul className="space-y-2">
      {plan.checks.map((c) => (
        <li key={c.id} className="flex gap-3 text-sm">
          <StatusIcon status={c.ok ? "ok" : c.blocking ? "fail" : "warn"} className="mt-0.5" />
          <div className="min-w-0">
            <div className="text-strong">{tr(c.label)}</div>
            <div className="selectable break-words text-xs text-muted">{tr(c.detail)}</div>
          </div>
        </li>
      ))}
    </ul>
  );
}

/**
 * The reference's pill: white with a dark play disc on the left (glass with a red disc while the game runs). Home sets
 * --fv-play-* to scale it with the window; the fallbacks are its size in the smallest window.
 */
const pill =
  "inline-flex h-[var(--fv-play-h,48px)] w-fit shrink-0 cursor-pointer select-none items-center gap-[calc(var(--fv-play-h,48px)*0.25)] " +
  "rounded-full pl-[calc((var(--fv-play-h,48px)_-_var(--fv-play-disc,36px))/2)] pr-[calc(var(--fv-play-h,48px)*0.5)] font-display " +
  "text-[length:var(--fv-play-t,15px)] font-semibold uppercase tracking-[0.08em] " +
  "transition-[background-color,opacity,transform] duration-200 active:scale-[0.98]";
const disc = "flex size-[var(--fv-play-disc,36px)] shrink-0 items-center justify-center rounded-full";
const discIcon = "size-[var(--fv-play-icon,16px)]";

/** The big PLAY button. Re-checks the launch plan, refuses on any blocker, then starts the script. */
export function PlayButton({ tier, className }: { tier: Tier; className?: string }) {
  const refreshPlan = useApp((s) => s.refreshPlan);
  const toast = useApp((s) => s.toast);
  const refresh = useApp((s) => s.refreshRuntime);
  const minimize = useApp((s) => s.config?.app.minimize);
  const running = useApp((s) => s.runtime?.running ?? false);
  const launching = useApp((s) => s.runtime?.launch?.running ?? false);
  const [busy, setBusy] = useState(false);
  const [blocked, setBlocked] = useState<LaunchPlan | null>(null);
  // the build's shaders were never pre-compiled (or the build changed since): offer that before the first start
  const [nudge, setNudge] = useState(false);
  const [noAsk, setNoAsk] = useState(false);
  const close = useCloseGame();
  const nudgeKey = `furrvi.shaderNudge.${tier}`;

  const play = async (skipNudge = false) => {
    setBusy(true);
    try {
      const plan = await refreshPlan(tier);
      if (!plan) return;
      if (!plan.ready) {
        setBlocked(plan);
        return;
      }
      // A start without pre-compiled shaders translates thousands of them while the game runs: the world stays black
      // or broken at a few FPS for minutes (issues: HIGH on an RTX 4060, MID on an RX 7800 XT, 2026-11-30).
      if (!skipNudge && (await shouldNudge(tier))) {
        setNudge(true);
        return;
      }
      await api.launch(tier);
      // HIGH: a start can take over console / DLSS / frame generation chosen in the game's F1 menu
      if (tier === "high") {
        const c = await api.configGet().catch(() => null);
        if (c) useApp.setState((s) => ({ config: s.config ? { ...s.config, graphics: c.graphics } : c }));
      }
      useApp.getState().setLaunching({ tier, since: Date.now() });
      if (minimize === "minimize-on-launch") void windowAction("minimize");
    } catch (e) {
      toast({ kind: "error", title: tr("Launch failed"), body: errMsg(e) });
    } finally {
      setBusy(false);
      void refresh();
    }
  };

  const build = useTierBuild(tier);
  const install = useTierBuilds((s) => s.install);
  const needsDownload = !running && !!build && !build.installed;
  const downloading = jobActive(build);

  return (
    <>
      {needsDownload ? (
        <button
          onClick={() => void install(tier)}
          disabled={downloading}
          title={tr("Downloads the {0} build from {1}", tier.toUpperCase(), build?.repoUrl ?? "GitHub")}
          className={cn(pill, "bg-white text-ink hover:bg-white/90 disabled:cursor-wait disabled:opacity-90", className)}
        >
          <span className={cn(disc, "bg-ink text-white")}>
            {downloading ? <Loader2 className={cn(discIcon, "animate-spin")} aria-label={tr("Working")} /> : <DownloadIcon className={discIcon} strokeWidth={2.25} />}
          </span>
          {downloading ? jobLabel(build) : tr("Download")}
        </button>
      ) : running ? (
        <button
          onClick={close.open}
          className={cn(pill, "bg-[#f3b4b6] text-ink hover:bg-[#f3b4b6]/90", className)}
        >
          <span className={cn(disc, "bg-ink text-[#f3b4b6]")}>
            <Pause className={cn(discIcon, "fill-current")} strokeWidth={2.25} />
          </span>{tr("Close")}</button>
      ) : (
        <button
          onClick={() => void play()}
          disabled={busy || launching}
          className={cn(pill, "bg-white text-ink hover:bg-white/90 disabled:cursor-wait disabled:opacity-80", className)}
        >
          <span className={cn(disc, "bg-ink text-white")}>
            {busy || launching ? (
              <Loader2 className={cn(discIcon, "animate-spin")} aria-label={tr("Working")} />
            ) : (
              <PlayGlyph className={cn(discIcon, "scale-[1.15]")} />
            )}
          </span>
          {launching ? tr("Starting") : tr("Play")}
        </button>
      )}
      {tr(close.dialog)}
      <Dialog
        open={nudge}
        onOpenChange={setNudge}
        title={tr("Pre-compile {0}'s shaders first?", tierLabel(tier))}
        footer={
          <>
            <Button
              variant="ghost"
              onClick={() => {
                if (noAsk) localStorage.setItem(nudgeKey, "skip");
                setNudge(false);
                void play(true);
              }}
            >
              {tr("Play anyway")}
            </Button>
            <Button
              variant="primary"
              onClick={async () => {
                if (noAsk) localStorage.setItem(nudgeKey, "skip");
                setNudge(false);
                void precompileThenPlay(tier);
              }}
            >
              {tr("Pre-compile and play")}
            </Button>
          </>
        }
      >
        <div className="space-y-3 text-sm text-soft">
          <p>{tr("Without it, the first start translates thousands of shaders while you play: the world can stay black or glitchy and run at a few FPS for several minutes, even though the FPS counter shows a high number.")}</p>
          <p>{tr("Pre-compiling takes about 2 minutes (about 1 GB of disk) and is needed once per build version. The game starts by itself when it's done.")}</p>
          <label className="flex cursor-pointer items-center gap-2 text-xs text-muted">
            <input type="checkbox" checked={noAsk} onChange={(e) => setNoAsk(e.target.checked)} />
            {tr("Don't ask again for {0}", tierLabel(tier))}
          </label>
        </div>
      </Dialog>
      <Dialog
        open={!!blocked}
        onOpenChange={(o) => !o && setBlocked(null)}
        title={tr("{0} can't start yet", tierLabel(tier))}
        description={tr("FurrVI checks everything the tier launcher needs before starting it. Fix the items marked red:")}
        wide
        footer={
          <>
            {blocked?.checks.some((c) => c.id === "single-instance" && !c.ok) && (
              <Button variant="danger" onClick={() => { setBlocked(null); close.open(); }}>
                <Power className="h-4 w-4" />{" "}{tr("Close running game")}</Button>
            )}
            <Button variant="primary" onClick={() => setBlocked(null)}>{tr("OK")}</Button>
          </>
        }
      >
        {blocked && (
          <div className="max-h-[50vh] overflow-auto pr-2">
            <PreflightList plan={blocked} />
          </div>
        )}
        {!isTauri && (
          <p className="mt-3 flex items-center gap-2 text-xs text-warn">
            <ShieldAlert className="h-4 w-4" />{" "}{tr("Preview mode never launches anything.")}</p>
        )}
      </Dialog>
    </>
  );
}

export function RestartButton({ tier }: { tier: Tier }) {
  const r = useRestartGame(tier);
  return (
    <>
      <Button onClick={r.open}>
        <RotateCcw className="h-4 w-4" />{" "}{tr("Restart game")}</Button>
      {tr(r.dialog)}
    </>
  );
}
