import { useCallback, useEffect, useRef, useState } from "react";
import { CheckCircle2, Cpu, Loader2, Play, Square } from "lucide-react";
import type { ShaderTarget } from "@/types/api";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import { Badge, Panel, PanelTitle } from "@/components/ui/primitives";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

const when = (iso: string) => {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
};

/**
 * Pre-compile shaders: every shader of the game translated into a build's shader cache ahead of playing, for HIGH,
 * MAX, ASTRA and each custom build. One build at a time; the game can't start meanwhile. ASTRA (larp) has no offline
 * shader pass: its pre-compile is larp's start warm-up on its own (the listed pipelines made, then the game closes).
 */
export function ShaderPrecompile() {
  const toast = useApp((s) => s.toast);
  const gameRunning = useApp((s) => s.runtime?.running ?? false);
  const [targets, setTargets] = useState<ShaderTarget[] | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const seen = useRef<Record<string, string>>({});
  const err = (e: unknown) => String(e instanceof Error ? e.message : e);

  const refresh = useCallback(async () => {
    const t = await api.shaderTargets().catch(() => null);
    if (!t) return;
    // a finished run says so once
    for (const x of t) {
      const step = x.job?.step;
      const was = seen.current[x.key];
      if (was === "running" && step && step !== "running") {
        toast({ kind: step === "done" ? "ok" : step === "stopped" ? "info" : "error", title: tr("{0}: shaders", x.label), body: tr(x.job!.message) });
      }
      if (step) seen.current[x.key] = step;
    }
    setTargets(t);
  }, [toast]);
  useEffect(() => void refresh(), [refresh]);
  const running = targets?.some((t) => t.job?.step === "running") ?? false;
  useEffect(() => {
    if (!running) return;
    const i = setInterval(() => void refresh(), 1500);
    return () => clearInterval(i);
  }, [running, refresh]);

  const start = async (t: ShaderTarget, allPipelines = false) => {
    setBusyKey(t.key);
    try {
      await api.shaderStart(t.key, undefined, allPipelines);
      seen.current[t.key] = "running";
      await refresh();
    } catch (e) {
      toast({ kind: "error", title: tr("Could not pre-compile shaders"), body: err(e) });
    } finally {
      setBusyKey(null);
    }
  };
  const stop = async (t: ShaderTarget) => {
    await api.shaderStop(t.key).catch(() => undefined);
    await refresh();
  };

  return (
    <Panel>
      <PanelTitle
        icon={<Cpu className="h-4 w-4" />}
        title={tr("Pre-compile shaders")}
        hint={tr("Pre-compile before playing. The standard run warms pipelines from earlier sessions. On furrVI MAX, you can also warm every known pipeline. On ASTRA it runs larp's start warm-up on its own. A full run can take longer.")}
      />
      {targets === null ? (
        <div className="flex items-center gap-2 text-sm text-muted">
          <Loader2 className="h-4 w-4 animate-spin" /> {tr("Checking builds…")}
        </div>
      ) : (
        <ul className="divide-y divide-white/[0.06] overflow-hidden rounded-2xl bg-white/[0.03] ring-1 ring-white/[0.06]">
          {targets.map((t) => {
            const job = t.job;
            const isRunning = job?.step === "running";
            // the last full run's count is the best guess of the total
            const total = t.last?.shaders ?? 0;
            const pct = !isRunning ? null : job?.percent != null ? job.percent : total > 0 ? Math.min(99, Math.round(((job?.shaders ?? 0) / total) * 100)) : null;
            let status: string;
            if (isRunning && job!.phase === "library") status = tr("Building the pipeline library… {0} of {1}", job!.pipelines.toLocaleString(), job!.pipelinesTotal.toLocaleString());
            else if (isRunning && job!.phase === "pipelines") status = job!.pipelinesTotal > 0 ? tr("Warming pipelines… {0} of {1}", job!.pipelines.toLocaleString(), job!.pipelinesTotal.toLocaleString()) : tr("Warming pipelines…");
            else if (isRunning) status = job!.shaders > 0 ? tr("{0} shaders so far…", job!.shaders.toLocaleString()) + (pct !== null ? ` ${pct} %` : "") : tr("Starting…");
            else if (!t.supported) status = tr(t.reason ?? "Not available.");
            else if (job && job.step !== "done") status = tr(job.message);
            else if (t.last && t.current && (t.key === "astra" || t.key === "potato")) status = tr("Up to date · {0} pipelines warmed last run · {1}", (t.last.pipelines ?? 0).toLocaleString(), when(t.last.at));
            else if (t.last && t.current) status = t.last.pipelines ? tr("Up to date · {0} shaders, {1} pipelines warmed last run · {2}", t.last.shaders.toLocaleString(), t.last.pipelines.toLocaleString(), when(t.last.at)) : tr("Up to date · {0} shaders · {1}", t.last.shaders.toLocaleString(), when(t.last.at));
            else if (t.last) status = tr("The build changed since the last pre-compile ({0}). Pre-compile again.", when(t.last.at));
            else if (t.key === "astra" || t.key === "potato") status = tr("Not pre-compiled yet. Opens the game, makes every pipeline your earlier runs met, then closes it.");
            else status = tr("Not pre-compiled yet.");
            return (
              <li key={t.key} className="px-4 py-3">
                <div className="flex items-center gap-3">
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-sm font-semibold text-strong">{tr(t.label)}</span>
                      {t.key.startsWith("custom:") && <Badge tone="muted">{tr("Custom")}</Badge>}
                      {t.supported && !isRunning && t.current && <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-ok" aria-label={tr("Up to date")} />}
                    </div>
                    <div className={cn("mt-0.5 text-xs", !t.supported ? "text-muted" : job?.step === "failed" ? "text-bad" : t.last && !t.current && !isRunning ? "text-warn" : "text-muted")}>{status}</div>
                    {job?.driver && <div className="mt-0.5 text-xs text-muted">{tr(job.driver)}</div>}
                  </div>
                  {t.key === "darner" && !isRunning && (
                    <Button size="sm" disabled={!t.supported || running || gameRunning || busyKey !== null}
                      title={gameRunning ? tr("Close the game first.") : undefined}
                      onClick={() => void start(t, true)}>
                      {tr("Pre-compile all known pipelines")}
                    </Button>
                  )}
                  {isRunning ? (
                    <Button size="sm" variant="ghost" onClick={() => void stop(t)}>
                      <Square className="h-3.5 w-3.5" /> {tr("Stop")}
                    </Button>
                  ) : (
                    <Button
                      size="sm"
                      variant={t.supported && !t.current ? "primary" : undefined}
                      disabled={!t.supported || running || gameRunning || busyKey !== null}
                      loading={busyKey === t.key}
                      title={gameRunning ? tr("Close the game first.") : undefined}
                      onClick={() => void start(t)}
                    >
                      <Play className="h-3.5 w-3.5" /> {t.current ? tr("Run again") : tr("Pre-compile")}
                    </Button>
                  )}
                </div>
                {isRunning && (
                  <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-white/[0.08]" role="progressbar" aria-valuenow={pct ?? undefined} aria-valuemin={0} aria-valuemax={100}>
                    <div className={cn("h-full rounded-full bg-brand-hi transition-[width] duration-700", pct === null && "w-1/3 animate-pulse-soft")} style={pct !== null ? { width: `${pct}%` } : undefined} />
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}
      <p className="mt-3 text-xs text-muted">{tr("Runs in the background at low priority with the same settings a start uses. A build update or a changed host setting means pre-compiling again. The game can't start while it runs.")}</p>
    </Panel>
  );
}
