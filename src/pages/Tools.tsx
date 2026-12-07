import { useState, type ReactNode } from "react";
import { Activity, ChevronRight, ClipboardCopy, FileSearch, FolderOpen, Power, RotateCcw, ScrollText, Terminal, Undo2 } from "lucide-react";
import type { LaunchPlan, Tier } from "@/types/api";
import { api, copyText } from "@/services/api";
import { useApp } from "@/stores/app";
import { useLaunchPlan, useMonitor } from "@/hooks";
import { Callout, PageHeader, Panel, PanelTitle } from "@/components/ui/primitives";
import { SavesSection } from "@/pages/Saves";
import { Button } from "@/components/ui/button";
import { ConfirmDialog, Dialog } from "@/components/ui/dialog";
import { PreflightList, useCloseGame, useRestartGame } from "@/components/launcher/GameControls";
import { PerfReadout } from "@/components/launcher/PerfReadout";
import { ShaderPrecompile } from "@/components/tools/ShaderPrecompile";
import { BANDING_NOTICE } from "@/lib/graphicsRules";
import { DEFAULT_GRAPHICS } from "@/lib/defaults";
import { tierLabel } from "@/lib/format";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
/** One action: icon and name on a slim tile; what it does is its tooltip. */
function ToolTile({ icon, title, hint, onClick, disabled, danger }: { icon: ReactNode; title: string; hint?: string; onClick: () => void; disabled?: boolean; danger?: boolean }) {
  return (
    <button
      onClick={onClick}
      disabled={disabled}
      title={hint ? tr(hint) : undefined}
      className={cn(
        "glass group flex h-[clamp(52px,6vh,62px)] cursor-pointer items-center gap-3 rounded-2xl px-4 text-left transition-colors hover:bg-white/[0.06] disabled:cursor-not-allowed disabled:opacity-40",
        danger ? "hover:border-bad/40" : "hover:border-white/20",
      )}
    >
      <span className={cn("flex h-8 w-8 shrink-0 items-center justify-center rounded-full ring-1", danger ? "bg-bad/10 text-bad ring-bad/25" : "bg-white/[0.06] text-white ring-white/10")}>{icon}</span>
      <span className="min-w-0 flex-1 truncate text-[clamp(13.5px,1.45vh,15px)] font-medium text-strong">{tr(title)}</span>
      <ChevronRight className="h-4 w-4 shrink-0 text-muted transition-transform group-hover:translate-x-0.5" />
    </button>
  );
}

/**
 * Tools, and Saves on its own rail button (the same page file: App renders this for both screens). Tools work for
 * every build: the log and live readout follow the game that is running, or the one played last.
 */
export function Tools() {
  const screen = useApp((s) => s.screen);
  const selected = useApp((s) => s.config!.selectedTier);
  const runningTier = useApp((s) => s.runtime?.processes.find((p) => p.tier)?.tier ?? undefined);
  const saves = screen === "saves";

  return (
    <div>
      <PageHeader
        image="/assets/pages/tools.webp"
        eyebrow={saves ? tr("Keep. Move. Continue.") : tr("Fix. Verify. Inspect.")}
        title={saves ? tr("Saves") : tr("Tools")}
        description={saves ? tr("Import, copy slots between builds, back up and restore.") : tr("Fix, check and look into your game.")}
      />
      {saves ? <SavesSection /> : <ToolsSection tier={runningTier ?? selected} />}
    </div>
  );
}
function ToolsSection({ tier }: { tier: Tier }) {
  const runtime = useApp((s) => s.runtime);
  const boot = useApp((s) => s.boot);
  const toast = useApp((s) => s.toast);
  const update = useApp((s) => s.update);
  const mon = useMonitor(tier, true, 120);
  const { plan, refresh } = useLaunchPlan(tier);
  const close = useCloseGame();
  const restart = useRestartGame(tier);
  const [showCmd, setShowCmd] = useState(false);
  const [verify, setVerify] = useState<LaunchPlan[] | null>(null);
  const [verifying, setVerifying] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const running = runtime?.running ?? false;
  const err = (e: unknown) => String(e instanceof Error ? e.message : e);

  const open = async (path: string | undefined, what: string) => {
    if (!path) return;
    try {
      await api.openPath(path);
    } catch (e) {
      toast({ kind: "error", title: tr("Could not open {0}", what), body: err(e) });
    }
  };
  const copyLog = async () => {
    const ref = await api.currentLogPath(tier).catch(() => null);
    if (!ref) {
      toast({ kind: "warn", title: tr("No runtime log yet"), body: tr("No {0} run has written a log.", tierLabel(tier)) });
      return;
    }
    const ok = await copyText(ref.path);
    toast({ kind: ok ? "ok" : "error", title: ok ? tr("Log path copied") : tr("Copy failed"), body: ref.path });
  };
  const runVerify = async () => {
    setVerifying(true);
    try {
      setVerify([await api.launchPlan("mid"), await api.launchPlan("high")]);
    } catch (e) {
      toast({ kind: "error", title: tr("Verification failed"), body: err(e) });
    } finally {
      setVerifying(false);
    }
  };

  return (
    <div className="@container">
      <div className="grid grid-cols-2 gap-[clamp(10px,1.2vh,14px)] @min-[860px]:grid-cols-4">
        <ToolTile icon={<RotateCcw className="h-4 w-4" />} title={tr("Restart game")} hint={BANDING_NOTICE} onClick={restart.open} />
        <ToolTile
          icon={<Power className="h-4 w-4" />}
          title={tr("Close game")}
          hint={running ? runtime!.processes.map((p) => `${p.name} · pid ${p.pid}`).join(", ") : tr("No game is running.")}
          onClick={close.open}
          disabled={!running}
          danger
        />
        <ToolTile icon={<FileSearch className="h-4 w-4" />} title={tr("Verify game files")} hint={tr("Read-only checks of the game package, hosts and trainer.")} onClick={runVerify} disabled={verifying} />
        <ToolTile icon={<FolderOpen className="h-4 w-4" />} title={tr("Open game folder")} hint={boot?.layout.packageDir} onClick={() => open(boot?.layout.packageDir, "the game folder")} />
        <ToolTile icon={<ScrollText className="h-4 w-4" />} title={tr("Open logs folder")} hint={tr("The folder of the last game's log.")} onClick={async () => open(await api.logsFolder(tier).catch(() => undefined), "the logs folder")} />
        <ToolTile icon={<ClipboardCopy className="h-4 w-4" />} title={tr("Copy log path")} hint={mon.path ?? tr("No log yet.")} onClick={copyLog} />
        <ToolTile
          icon={<Terminal className="h-4 w-4" />}
          title={tr("Launch command")}
          hint={tr("The exact command and environment FurrVI runs, for support.")}
          onClick={() => {
            refresh();
            setShowCmd(true);
          }}
        />
        <ToolTile icon={<Undo2 className="h-4 w-4" />} title={tr("Reset settings")} hint={tr("Graphics, hardware and trainer options back to defaults. Paths are kept.")} onClick={() => setConfirmReset(true)} danger />
      </div>
      <div className="mt-[clamp(24px,3.2vh,40px)]">
        <ShaderPrecompile />
      </div>

      <div className="mt-[clamp(24px,3.2vh,40px)] grid items-start @min-[760px]:grid-cols-[minmax(0,1fr)_clamp(340px,34vw,560px)] gap-[clamp(16px,1.8vh,24px)]">
        <div className="space-y-[clamp(16px,1.8vh,24px)]">
          <Panel>
            <PanelTitle icon={<ScrollText className="h-4 w-4" />} title={tr("Recent log lines")} />
            <pre className="selectable h-[clamp(224px,30vh,380px)] overflow-auto whitespace-pre-wrap break-all rounded-2xl bg-black/40 p-3.5 font-mono text-[11px] leading-relaxed text-soft ring-1 ring-inset ring-white/[0.06]">
              {mon.lines.length ? mon.lines.join("\n") : tr("Nothing yet.")}
            </pre>
            {runtime?.launch && (
              <div className="mt-3 text-[clamp(12px,1.25vh,13.5px)] text-muted">{tr("Launcher pid {0} ·", tr(runtime.launch.pid))}{" "}{runtime.launch.running ? "running" : tr("exited ({0})", runtime.launch.exitCode ?? "?")}{" "}{tr("· capture {0}", tr(runtime.launch.captureLog))}</div>
            )}
          </Panel>
        </div>

        <Panel>
          <PanelTitle icon={<Activity className="h-4 w-4" />} title={tr("Live performance")} />
          <PerfReadout mon={mon} accent="brand" />
        </Panel>
      </div>

      {tr(close.dialog)}
      {tr(restart.dialog)}
      <ConfirmDialog
        open={confirmReset}
        onOpenChange={setConfirmReset}
        title={tr("Reset launcher settings?")}
        body={tr("Graphics for both tiers, hardware overrides and trainer options go back to their defaults. Installation paths, the selected tier and setup stay as they are. Game files are not touched.")}
        confirmLabel={tr("Reset")}
        onConfirm={() => {
          update((c) => {
            c.graphics = { ...structuredClone(DEFAULT_GRAPHICS), custom: structuredClone(DEFAULT_GRAPHICS.mid) };
            c.hardwareOverrides = { mode: "auto", textureRoomPercentMid: null, textureRoomPercentHigh: null, ccd: null, laneCore: null, rebarWindows: null, cardStepsMb: null, assumeRtx: null };
            c.trainer = { fpsCounter: true, enabled: true, onStart: { enabled: false, delaySecs: 60, god: false, neverWanted: false, clearWeather: false, hour: null } };
          });
          setConfirmReset(false);
          toast({ kind: "ok", title: tr("Launcher settings reset") });
        }}
      />
      <Dialog open={!!verify} onOpenChange={(o) => !o && setVerify(null)} title={tr("Game files")} description={tr("Read-only checks that run before every launch.")} wide>
        <div className="grid max-h-[60vh] grid-cols-2 gap-6 overflow-auto pr-2">
          {tr(verify?.map((p) => (
            <section key={p.tier}>
              <div className={cn("mb-2 text-lg font-semibold tracking-[-0.02em]", p.tier === "high" ? "text-cyan-300" : "text-white")}>{tierLabel(p.tier)}</div>
              <PreflightList plan={p} />
            </section>
          )))}
        </div>
        {verify && verify.some((p) => p.checks.some((c) => c.id === "single-instance" && !c.ok)) && <Callout className="mt-4">{tr("A game is running, so a new launch is refused until it closes.")}</Callout>}
      </Dialog>
      <Dialog open={showCmd} onOpenChange={setShowCmd} title={tr("Launch command")} description={tr("Exactly what FurrVI runs (arguments are passed separately, never as one string).")} wide>
        {plan ? (
          <div className="max-h-[60vh] space-y-4 overflow-auto pr-2">
            <section>
              <div className="label-micro mb-1.5">{tr("Launcher")}</div>
              <pre className="selectable whitespace-pre-wrap break-all rounded-2xl bg-black/40 p-3.5 font-mono text-xs text-soft ring-1 ring-inset ring-white/[0.06]">{tr(plan.launcherCommand)}</pre>
              <div className="mt-1 text-2xs text-muted">{tr("Working folder: {0}", tr(plan.cwd))}</div>
            </section>
            {plan.gameCommand && (
              <section>
                <div className="label-micro mb-1.5">{tr("Game command (run by the script)")}</div>
                <pre className="selectable whitespace-pre-wrap break-all rounded-2xl bg-black/40 p-3.5 font-mono text-xs text-soft ring-1 ring-inset ring-white/[0.06]">{tr(plan.gameCommand)}</pre>
              </section>
            )}
            <section>
              <div className="label-micro mb-1.5">{tr("Environment added by FurrVI")}</div>
              <pre className="selectable rounded-2xl bg-black/40 p-3.5 font-mono text-xs text-soft ring-1 ring-inset ring-white/[0.06]">{plan.env.length ? plan.env.map((e) => `${e.name}=${e.value}`).join("\n") : tr("(none — the script sets its own environment)")}</pre>
            </section>
            <section>
              <div className="label-micro mb-2">{tr("Pre-launch checks")}</div>
              <PreflightList plan={plan} />
            </section>
            <Button
              size="sm"
              onClick={async () => {
                const text = [plan.launcherCommand, plan.gameCommand ?? "", ...plan.env.map((e) => `${e.name}=${e.value}`)].filter(Boolean).join("\n");
                const ok = await copyText(text);
                toast({ kind: ok ? "ok" : "error", title: ok ? tr("Command copied") : tr("Copy failed") });
              }}
            >
              <ClipboardCopy className="h-3.5 w-3.5" />{" "}{tr("Copy")}</Button>
          </div>
        ) : (
          tr("Checking…")
        )}
      </Dialog>
    </div>
  );
}
