import { useEffect, useRef, useState } from "react";
import { CheckCircle2, Cpu, Loader2, Square, X } from "lucide-react";
import type { ShaderJob } from "@/types/api";
import { api, isTauri } from "@/services/api";
import { useApp } from "@/stores/app";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

const noDrag = { WebkitAppRegion: "no-drag" } as React.CSSProperties;

/** How far a job is, 0-100, when it can tell. */
function pct(j: ShaderJob): number | null {
  if (j.step !== "running") return j.step === "done" ? 100 : null;
  return j.percent ?? null;
}

function phaseText(j: ShaderJob): string {
  if (j.step === "running") {
    if (j.phase === "library") return tr("Building the pipeline library… {0} of {1}", j.pipelines.toLocaleString(), j.pipelinesTotal.toLocaleString());
    if (j.phase === "pipelines") {
      return j.pipelinesTotal > 0 ? tr("Warming pipelines… {0} of {1}", j.pipelines.toLocaleString(), j.pipelinesTotal.toLocaleString()) : tr("Warming pipelines…");
    }
    return j.shaders > 0 ? tr("Pre-compiling shaders… {0}", j.shaders.toLocaleString()) : tr("Starting…");
  }
  return tr(j.message);
}

/**
 * Pre-compiling in the title bar, next to the game status: a chip while a build's shaders / pipelines are being
 * prepared (with how far), and a check once it finished. Clicking it shows each run's progress, with Stop.
 */
export function ShaderActivity() {
  const go = useApp((s) => s.go);
  const [jobs, setJobs] = useState<[string, ShaderJob][]>([]);
  const [labels, setLabels] = useState<Record<string, string>>({});
  const [open, setOpen] = useState(false);
  // finished runs stay until their panel was seen
  const [seen, setSeen] = useState<Record<string, string>>({});
  const ref = useRef<HTMLDivElement>(null);

  const running = jobs.some(([, j]) => j.step === "running");
  useEffect(() => {
    if (!isTauri) return;
    let alive = true;
    const tick = () => void api.shaderJobs().then((j) => alive && setJobs(j)).catch(() => undefined);
    tick();
    const t = setInterval(tick, running ? 1500 : 4000);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [running]);
  useEffect(() => {
    if (!open) return;
    void api.shaderTargets().then((t) => setLabels(Object.fromEntries(t.map((x) => [x.key, x.label])))).catch(() => undefined);
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);

  const shown = jobs.filter(([k, j]) => j.step === "running" || seen[k] !== j.startedAt);
  if (!shown.length) return null;
  const live = shown.filter(([, j]) => j.step === "running");
  const p = live.length === 1 ? pct(live[0][1]) : null;
  const failed = shown.some(([, j]) => j.step === "failed");
  const label = (k: string) => labels[k] ?? (k === "mid" ? "FurrVI MID" : k === "high" ? "FurrVI HIGH" : k === "darner" ? "furrVI MAX" : k === "potato" ? "furrVI POTATO" : k === "astra" ? "furrVI ASTRA" : k === "vodka" ? "furrVI VODKA" : k === "kelvarok" ? "furrVI KELVAROK" : tr("Custom build"));
  const dismiss = () => setSeen((s) => ({ ...s, ...Object.fromEntries(shown.filter(([, j]) => j.step !== "running").map(([k, j]) => [k, j.startedAt])) }));

  return (
    <div ref={ref} className="relative" style={noDrag}>
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-expanded={open}
        aria-label={live.length ? tr("Pre-compiling: show progress") : tr("Pre-compile finished: show details")}
        title={live.length ? tr("Pre-compiling shaders") : tr("Pre-compile finished")}
        className={cn(
          "glass flex h-11 cursor-pointer items-center gap-2 rounded-full px-3.5 text-[12px] font-semibold uppercase tracking-[0.1em] transition-colors hover:bg-white/[0.08]",
          failed && !live.length ? "text-bad" : "text-white",
        )}
      >
        {live.length ? <Loader2 className="h-4 w-4 animate-spin" aria-hidden /> : failed ? <Cpu className="h-4 w-4" aria-hidden /> : <CheckCircle2 className="h-4 w-4 text-ok" aria-hidden />}
        {live.length ? (p != null ? `${p}%` : tr("Shaders")) : failed ? tr("Failed") : tr("Done")}
      </button>
      {open && (
        <div role="dialog" aria-label={tr("Pre-compile progress")} className="absolute right-0 top-[calc(100%+8px)] z-50 w-[min(380px,80vw)] rounded-2xl bg-[#14111c]/95 p-3 shadow-2xl ring-1 ring-white/10 backdrop-blur-xl">
          <div className="mb-2 flex items-center justify-between gap-2 px-1">
            <span className="text-[13px] font-semibold text-strong">{tr("Pre-compile shaders")}</span>
            {!live.length && (
              <button type="button" onClick={() => { dismiss(); setOpen(false); }} className="grid h-7 w-7 cursor-pointer place-items-center rounded-full text-white/60 hover:bg-white/10 hover:text-white" aria-label={tr("Dismiss")} title={tr("Dismiss")}>
                <X className="h-4 w-4" />
              </button>
            )}
          </div>
          <ul className="space-y-2">
            {shown.map(([k, j]) => {
              const v = pct(j);
              return (
                <li key={k} className="rounded-xl bg-white/[0.04] px-3 py-2.5 ring-1 ring-white/[0.06]">
                  <div className="flex items-center gap-2">
                    <span className="min-w-0 flex-1 truncate text-[13px] font-semibold text-strong">{label(k)}</span>
                    {j.step === "running" ? (
                      <Button size="sm" variant="ghost" onClick={() => void api.shaderStop(k).catch(() => undefined)}>
                        <Square className="h-3.5 w-3.5" /> {tr("Stop")}
                      </Button>
                    ) : j.step === "done" ? (
                      <CheckCircle2 className="h-4 w-4 shrink-0 text-ok" aria-label={tr("Done")} />
                    ) : null}
                  </div>
                  <div className={cn("mt-0.5 text-xs", j.step === "failed" ? "text-bad" : "text-muted")}>{phaseText(j)}</div>
                  {j.driver && <div className="mt-0.5 text-xs text-muted">{tr(j.driver)}</div>}
                  {j.step === "running" && (
                    <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-white/[0.08]" role="progressbar" aria-valuenow={v ?? undefined} aria-valuemin={0} aria-valuemax={100}>
                      <div className={cn("h-full rounded-full bg-brand-hi transition-[width] duration-700", v === null && "w-1/3 animate-pulse-soft")} style={v !== null ? { width: `${v}%` } : undefined} />
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
          <button type="button" onClick={() => { setOpen(false); go("tools"); }} className="mt-2 w-full cursor-pointer rounded-lg px-2 py-1.5 text-left text-xs font-medium text-white/70 hover:bg-white/[0.06] hover:text-white">
            {tr("Open Tools → Pre-compile shaders")}
          </button>
        </div>
      )}
    </div>
  );
}
