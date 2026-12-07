import { Activity } from "lucide-react";
import type { PerfSample } from "@/types/api";
import type { MonitorState } from "@/hooks";
import { fmtNum, shortPath, timeAgo } from "@/lib/format";
import { cn } from "@/lib/cn";
import { useApp } from "@/stores/app";

import { tr } from "@/lib/i18n";
function median(xs: number[]) {
  if (!xs.length) return null;
  const s = [...xs].sort((a, b) => a - b);
  const m = Math.floor(s.length / 2);
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
}

export function Sparkline({ samples, accent = "brand" }: { samples: PerfSample[]; accent?: "brand" | "cyan" }) {
  const w = 260;
  const h = 56;
  if (samples.length < 2) {
    return <div className="flex h-[clamp(56px,7vh,84px)] items-center text-[clamp(12px,1.25vh,13.5px)] text-muted">{tr("Waiting for frame lines (every 5 s)…")}</div>;
  }
  const fps = samples.map((s) => s.fps);
  const max = Math.max(...fps, 30) * 1.1;
  const pts = fps.map((v, i) => `${(i / (fps.length - 1)) * w},${h - (v / max) * h}`).join(" ");
  // the line is the app icon's violet (#A66BFF to #D8B4FE) on every tier, over a faint fill
  const [from, to] = accent === "cyan" ? ["#22d3ee", "#67e8f9"] : ["var(--violet)", "var(--lilac)"];
  const y30 = h - (30 / max) * h;
  return (
    <svg viewBox={`0 0 ${w} ${h}`} className="h-[clamp(56px,7vh,84px)] w-full" preserveAspectRatio="none" role="img" aria-label={tr("FPS over time")}>
      <defs>
        <linearGradient id={`spark-${accent}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" style={{ stopColor: from }} stopOpacity="0.22" />
          <stop offset="1" style={{ stopColor: from }} stopOpacity="0" />
        </linearGradient>
        <linearGradient id={`spark-line-${accent}`} x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" style={{ stopColor: from }} />
          <stop offset="1" style={{ stopColor: to }} />
        </linearGradient>
      </defs>
      <line x1="0" x2={w} y1={y30} y2={y30} stroke="rgb(255 255 255 / 0.12)" strokeDasharray="3 4" />
      <polygon points={`0,${h} ${pts} ${w},${h}`} fill={`url(#spark-${accent})`} />
      <polyline points={pts} fill="none" stroke={`url(#spark-line-${accent})`} strokeWidth="1.75" vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

/** Live readout from parsed `victory_gpu::host` lines. Shows nothing it has not read. */
/** Frames on screen for a rendered rate: times each frame generator, or Lossless adaptive's target. */
export function shownFps(rendered: number | null | undefined, on: MonitorState["onScreen"]) {
  if (rendered == null || !on) return null;
  const v = rendered * on.multiplier;
  return on.adaptiveTarget != null ? Math.max(v, on.adaptiveTarget) : v;
}

export function PerfReadout({ mon, accent = "brand", compact }: { mon: MonitorState; accent?: "brand" | "cyan"; compact?: boolean }) {
  const running = useApp((s) => s.runtime?.running ?? false);
  // a finished run's last frame line covers the game closing (the window gone, the title suspending): it reads
  // about half the real rate, so the readout of a finished run ends on the line before it
  const samples = !running && mon.samples.length > 2 ? mon.samples.slice(0, -1) : mon.samples;
  const last = samples.at(-1);
  const med = median(samples.map((s) => s.fps));
  const on = mon.onScreen;
  const adds = !!on && on.factors.length > 0;
  return (
    <div className="space-y-[clamp(12px,1.5vh,18px)]">
      <div className="flex items-center gap-2 text-[clamp(12px,1.25vh,13.5px)] text-muted">
        <Activity className={cn("h-3.5 w-3.5", accent === "cyan" ? "text-visual" : "text-[var(--violet-hi)]")} />{tr("Performance ·")}{" "}{tr(mon.source) || tr("looking for a runtime log")}
      </div>
      {adds ? (
        <div className="grid grid-cols-2 gap-3">
          <Metric label={tr("On screen FPS")} value={fmtNum(shownFps(last?.fps, on))} accent={accent} big title={tr("Rendered FPS times the frame generators listed below")} />
          <Metric label={tr("Rendered FPS")} value={fmtNum(last?.fps)} big title={tr("Frames the game renders, from the frame lines in its log")} />
          <Metric label={tr("ms / rendered frame")} value={fmtNum(last?.frameMs)} small />
          <Metric label={tr("median rendered ({0})", samples.length)} value={fmtNum(med)} small />
        </div>
      ) : (
        <div className="grid grid-cols-3 gap-3">
          <Metric label={tr("FPS")} value={fmtNum(last?.fps)} accent={accent} big />
          <Metric label={tr("ms / frame")} value={fmtNum(last?.frameMs)} />
          <Metric label={tr("median ({0})", samples.length)} value={fmtNum(med)} />
        </div>
      )}
      {on && (
        <div className="glass-tile space-y-1 rounded-2xl px-[clamp(12px,1.4vh,16px)] py-[clamp(8px,1.1vh,12px)] text-[clamp(11px,1.15vh,12.5px)]">
          {adds ? (
            on.factors.map((f) => (
              <div key={f.name} className="flex items-baseline justify-between gap-3">
                <span className="text-soft">
                  {tr(f.name)} {f.times !== 1 && <span className="font-semibold text-strong">{fmtNum(f.times)}×</span>}
                </span>
                <span className="truncate text-right text-muted" title={tr(f.source)}>
                  {tr(f.source)}
                </span>
              </div>
            ))
          ) : (
            <div className="text-muted">{tr("No frame generator is on, so the frames on screen are the rendered frames.")}</div>
          )}
          {!compact &&
            on.notes.map((n) => (
              <div key={n} className="leading-relaxed text-muted">
                {tr(n)}
              </div>
            ))}
        </div>
      )}
      <Sparkline samples={samples} accent={accent} />
      {!compact && (
        <div className="grid grid-cols-3 gap-3">
          <Metric label={tr("preparing ms")} value={fmtNum(last?.preparingMs)} small />
          <Metric label={tr("GPU wait ms")} value={fmtNum(last?.gpuWaitMs)} small />
          <Metric label={tr("draws / frame")} value={last?.draws != null ? String(last.draws) : "—"} small />
        </div>
      )}
      <div className="selectable truncate font-mono text-[clamp(11px,1.15vh,12.5px)] text-muted" title={mon.path ?? undefined}>
        {mon.path ? `${shortPath(mon.path, 3)} · ${last?.at ? `last line ${last.at.slice(11, 19)}Z` : `updated ${timeAgo(mon.modified)}`}` : tr("No runtime log found for this tier yet.")}
      </div>
    </div>
  );
}

function Metric({ label, value, big, small, accent, title }: { label: string; value: string; big?: boolean; small?: boolean; accent?: "brand" | "cyan"; title?: string }) {
  return (
    <div className="glass-tile rounded-2xl px-[clamp(12px,1.4vh,16px)] py-[clamp(8px,1.1vh,12px)]" title={tr(title)}>
      <div className="text-[clamp(11px,1.1vh,12px)] font-semibold uppercase tracking-[0.08em] text-muted">{tr(label)}</div>
      <div
        className={cn(
          "font-semibold tabular-nums tracking-[-0.02em] text-strong",
          big ? "text-[clamp(24px,2.9vh,32px)]" : small ? "text-[clamp(14px,1.5vh,16px)]" : "text-[clamp(20px,2.3vh,26px)]",
          big && accent === "cyan" && "text-cyan-300",
          big && accent === "brand" && "text-[var(--violet-hi)]",
        )}
      >
        {tr(value)}
      </div>
    </div>
  );
}
