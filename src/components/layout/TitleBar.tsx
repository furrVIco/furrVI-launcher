import { useEffect, useState } from "react";
import { AlertTriangle, Minus, Square, X } from "lucide-react";
import { api, isTauri, windowAction } from "@/services/api";
import { useApp } from "@/stores/app";
import { tierLabel } from "@/lib/format";
import { cn } from "@/lib/cn";
import { DEMO } from "@/lib/demo";
import { ShaderActivity } from "@/components/layout/ShaderActivity";
import { Tip } from "@/components/ui/controls";

import { tr } from "@/lib/i18n";
const noDrag = { WebkitAppRegion: "no-drag" } as React.CSSProperties;

/** Flat window buttons along the top edge (onboarding). */
export function WindowControls() {
  return (
    <div className="flex h-full" style={noDrag}>
      <ChromeButton label={tr("Minimize")} onClick={() => windowAction("minimize")}>
        <Minus className="h-4 w-4" />
      </ChromeButton>
      <ChromeButton label={tr("Maximize")} onClick={() => windowAction("maximize")}>
        <Square className="h-3.5 w-3.5" />
      </ChromeButton>
      <ChromeButton label={tr("Close")} onClick={() => windowAction("close")} danger>
        <X className="h-4 w-4" />
      </ChromeButton>
    </div>
  );
}

/**
 * The top of the main window, see-through over the art: on the right, what the game is doing (the reference's
 * "in-game" corner) and the window buttons as glass circles; on the left, the preview and saving notes. The bar drags
 * the window.
 */
export function TitleBar() {
  const saving = useApp((s) => s.saving);
  return (
    <header data-tauri-drag-region className="drag-region relative z-30 flex h-[80px] shrink-0 items-center justify-between gap-4 pl-[clamp(24px,2.8vw,56px)] pr-2.5">
      <div data-tauri-drag-region className="flex min-w-0 items-center gap-3">
        {!isTauri && (
          <span className="label-micro rounded-full px-2.5 py-1 !text-warn ring-1 ring-warn/30" style={{ background: "rgb(251 191 36 / 0.1)" }}>
            {DEMO ? tr("Interactive preview") : tr("Preview data")}
          </span>
        )}
        {saving && <span className="text-xs text-muted">{tr("Saving…")}</span>}
      </div>
      {/* the status and the window buttons share one row pinned into the top-right corner, so their centres sit on
          one line (the status used to follow the taller bar's middle and sat lower) */}
      <div className={cn(WINDOW_CORNER, "flex items-center gap-[26px]")}>
        <div style={noDrag} className="flex items-center gap-3">
          <ShaderActivity />
          <GameStatus />
        </div>
        <GlassWindowControls />
      </div>
    </header>
  );
}

/** where the window buttons sit: tucked into the window's top-right corner, like a normal window's */
export const WINDOW_CORNER = "absolute right-2.5 top-2.5 z-40";
/** the FurrVI mark (36px) in the top-left corner, its centre on one line with the window buttons' */
export const LOGO_CORNER = "absolute left-2.5 top-[15px] z-40";

/** The window buttons as glass circles in one glass pill (the main window, the splash, onboarding). */
export function GlassWindowControls({ className }: { className?: string }) {
  return (
    <div className={cn("glass flex items-center gap-1 rounded-full p-1", className)} style={noDrag}>
      <GlassButton label={tr("Minimize")} onClick={() => windowAction("minimize")}>
        <Minus className="h-4 w-4" />
      </GlassButton>
      <GlassButton label={tr("Maximize")} onClick={() => windowAction("maximize")}>
        <Square className="h-3.5 w-3.5" />
      </GlassButton>
      <GlassButton label={tr("Close")} onClick={() => windowAction("close")} danger>
        <X className="h-4 w-4" />
      </GlassButton>
    </div>
  );
}

/** "2 h 40 min" since an ISO time */
function since(iso: string, now = Date.now()) {
  const m = Math.max(0, Math.floor((now - new Date(iso).getTime()) / 60000));
  if (Number.isNaN(m)) return null;
  return m < 60 ? tr("{0} min", m) : tr("{0} h {1} min", Math.floor(m / 60), m % 60);
}

/** The game's state in two short lines and a dot: in game (and for how long), ready, or what the next launch needs. */
function GameStatus() {
  const tier = useApp((s) => s.config?.selectedTier ?? "mid");
  const runtime = useApp((s) => s.runtime);
  // read only: the Launch page keeps the plan fresh (useLaunchPlan), so this never asks the backend itself
  const plan = useApp((s) => s.plans[tier] ?? null);
  const running = runtime?.running ?? false;
  const runTier = runtime?.processes.find((p) => p.tier)?.tier ?? runtime?.launch?.tier ?? tier;
  const started = running && runtime?.launch?.running ? runtime.launch.startedAt : null;

  const state = running ? tr("In game") : !plan ? tr("Checking…") : plan.ready ? tr("Ready to play") : tr("Action needed");
  // a second line only while a game runs (which tier, for how long)
  const detail = running ? tr("Playing {0}{1}", tierLabel(runTier), started && since(started) ? ` · ${since(started)}` : "") : null;
  const dot = running ? "bg-ok animate-pulse-soft" : !plan ? "bg-white/30" : plan.ready ? "bg-ok" : "bg-bad";
  // checked once: FurrVI works without administrator rights, but a few actions are smoother with them
  const [elevated, setElevated] = useState<boolean | null>(null);
  useEffect(() => {
    api.isElevated().then(setElevated).catch(() => setElevated(null));
  }, []);

  const blockers = !running && plan && !plan.ready ? plan.blockers : [];
  const status = (
    <div
      className={cn("flex items-center gap-3", blockers.length > 0 && "cursor-help")}
      role="status"
      aria-live="polite"
      tabIndex={blockers.length > 0 ? 0 : undefined}
    >
      <div className="text-right leading-tight">
        <div className="text-[13px] font-semibold uppercase tracking-[0.12em] text-white">{tr(state)}</div>
        {detail && <div className="mt-0.5 text-xs font-medium uppercase tracking-[0.12em] text-muted">{tr(detail)}</div>}
        {elevated === false && (
          <div
            className="mt-1 flex cursor-help items-center justify-end gap-1.5 text-xs font-medium text-warn"
            title={
              tr("FurrVI isn't running as administrator. Most things work as usual, but a few actions, like applying graphics driver profiles, closing a game that was started as administrator or writing into protected folders, may ask for permission or not work as expected.\n\nTo avoid that, close FurrVI, right-click it and choose \"Run as administrator\".")
            }
          >
            <AlertTriangle className="h-3.5 w-3.5 shrink-0" aria-hidden />{tr("Limited mode · run as admin for everything to work")}</div>
        )}
      </div>
      <span className="glass grid h-11 w-11 place-items-center rounded-full" aria-hidden>
        <span className={cn("h-2.5 w-2.5 rounded-full", dot)} />
      </span>
    </div>
  );

  if (blockers.length === 0) return status;

  return (
    <Tip
      side="bottom"
      content={
        <ul className="list-disc space-y-1 break-words pl-4">
          {blockers.map((blocker, index) => <li key={index}>{tr(blocker)}</li>)}
        </ul>
      }
    >
      {status}
    </Tip>
  );
}

function GlassButton({ label, onClick, danger, children }: { label: string; onClick: () => void; danger?: boolean; children: React.ReactNode }) {
  return (
    <button
      type="button"
      aria-label={tr(label)}
      title={tr(label)}
      onClick={onClick}
      className={cn(
        "grid h-9 w-9 cursor-pointer place-items-center rounded-full text-soft transition-colors hover:text-white",
        danger ? "hover:bg-red-600/85" : "hover:bg-white/[0.1]",
      )}
    >
      {tr(children)}
    </button>
  );
}

function ChromeButton({ label, onClick, danger, children }: { label: string; onClick: () => void; danger?: boolean; children: React.ReactNode }) {
  return (
    <button
      aria-label={tr(label)}
      title={tr(label)}
      onClick={onClick}
      className={`flex h-full w-12 cursor-pointer items-center justify-center text-muted transition-colors hover:text-strong ${danger ? "hover:bg-red-600/80" : "hover:bg-white/[0.07]"}`}
    >
      {tr(children)}
    </button>
  );
}
