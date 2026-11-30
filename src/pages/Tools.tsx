import { useState, type ReactNode } from "react";
import { ChevronRight, ClipboardCopy, FileSearch, FolderOpen, Mouse, Power, RotateCcw, Save, ScrollText, Terminal, Undo2, Wrench } from "lucide-react";
import type { LaunchPlan, SettingApplication, Tier } from "@/types/api";
import { api, copyText } from "@/services/api";
import { useApp } from "@/stores/app";
import { useLaunchPlan, useMonitor } from "@/hooks";
import { Callout, PageHeader, PageTabs, Panel, PanelTitle, SectionLabel } from "@/components/ui/primitives";
import { SavesSection } from "@/pages/Saves";
import { TierSwitch } from "@/components/layout/TierSwitch";
import { Button } from "@/components/ui/button";
import { ConfirmDialog, Dialog } from "@/components/ui/dialog";
import { PreflightList, useCloseGame, useRestartGame } from "@/components/launcher/GameControls";
import { PerfReadout } from "@/components/launcher/PerfReadout";
import { ShaderPrecompile } from "@/components/tools/ShaderPrecompile";
import { SettingRow } from "@/components/settings/SettingRow";
import { Slider, Switch } from "@/components/ui/controls";
import { BANDING_NOTICE } from "@/lib/graphicsRules";
import { DEFAULT_GRAPHICS } from "@/lib/defaults";
import { tierLabel } from "@/lib/format";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
function ToolRow({ icon, title, subtitle, onClick, disabled, danger }: { icon: ReactNode; title: string; subtitle: string; onClick: () => void; disabled?: boolean; danger?: boolean }) {
  return (
    <button
      onClick={onClick}
      disabled={disabled}
      title={tr(subtitle)}
      className={cn(
        "glass group flex min-h-[clamp(112px,14vh,164px)] cursor-pointer flex-col rounded-[20px] p-[clamp(16px,2vh,22px)] text-left transition-colors hover:bg-white/[0.06] disabled:cursor-not-allowed disabled:opacity-40",
        danger ? "hover:border-bad/40" : "hover:border-white/20",
      )}
    >
      <div className="flex w-full items-center justify-between">
        <span className={cn("flex h-[clamp(36px,4vh,44px)] w-[clamp(36px,4vh,44px)] shrink-0 items-center justify-center rounded-full ring-1", danger ? "bg-bad/10 text-bad ring-bad/25" : "bg-white/[0.06] text-white ring-white/10")}>{tr(icon)}</span>
        <ChevronRight className="h-4 w-4 text-muted transition-transform group-hover:translate-x-0.5" />
      </div>
      <span className="mt-[clamp(12px,1.6vh,20px)] block text-[clamp(14px,1.55vh,17px)] font-semibold tracking-[-0.015em] text-strong">{tr(title)}</span>
      <span className="mt-1 line-clamp-2 block text-[clamp(12px,1.25vh,13.5px)] leading-snug text-muted [overflow-wrap:anywhere]">{tr(subtitle)}</span>
    </button>
  );
}

const TABS = [
  { id: "tools" as const, label: "Tools", icon: Wrench },
  { id: "saves" as const, label: "Saves", icon: Save },
];

/**
 * Tools and Saves, one page with two tabs. The tab is the screen itself (tools or saves), so the rail, "last screen"
 * and links keep working; App renders this page for both.
 */
/** For a control the tier's launcher has no parameter for: say so instead of looking switched on. */
function notPassed(tier: Tier): SettingApplication {
  return {
    key: "mouseLook",
    label: tr("Mouse look"),
    requested: "",
    effective: "(not passed)",
    status: "no-effect",
    via: null,
    matches: false,
    note: tr("The {0} launcher has no mouse-look parameter, so this switch does nothing there. HIGH takes it as -MouseLook; custom builds have their own mouse settings behind the gear.", tier === "mid" ? "MID" : "HIGH"),
  };
}

export function Tools() {
  const screen = useApp((s) => s.screen);
  const go = useApp((s) => s.go);
  const tab = screen === "saves" ? "saves" : "tools";
  const selected = useApp((s) => s.config!.selectedTier);
  const runningTier = useApp((s) => s.runtime?.processes.find((p) => p.tier)?.tier ?? undefined);
  const [tier, setTier] = useState<Tier>(runningTier ?? selected);

  return (
    <div>
      <PageHeader
        image="/assets/pages/tools.webp"
        eyebrow={tab === "saves" ? tr("Keep. Move. Continue.") : tr("Fix. Verify. Inspect.")}
        title={tab === "saves" ? tr("Saves") : tr("Tools")}
        description={tab === "saves" ? tr("Where each build loads its saves: import, copy slots between builds, back up and restore.") : tr("Utilities, maintenance and troubleshooting.")}
        right={
          <>
            <PageTabs label={tr("Tools and saves")} tabs={TABS} value={tab} onChange={go} />
            {/* which tier the actions, log and live readout are for, in the same row as the tabs */}
            {tab === "tools" && (
              <>
                <span aria-hidden className="mx-1 h-8 w-px bg-white/15" />
                <TierSwitch value={tier} onChange={setTier} />
              </>
            )}
          </>
        }
      />
      {tab === "saves" ? <SavesSection /> : <ToolsSection tier={tier} />}
    </div>
  );
}

function ToolsSection({ tier }: { tier: Tier }) {
  const runtime = useApp((s) => s.runtime);
  const boot = useApp((s) => s.boot);
  const toast = useApp((s) => s.toast);
  const update = useApp((s) => s.update);
  const graphics = useApp((s) => s.config!.graphics[tier]);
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
      <SectionLabel>{tr("Actions")}</SectionLabel>
      {/* the actions run across the window (four a row when wide); log and live performance sit side by side below */}
      <div className="grid grid-cols-2 gap-[clamp(12px,1.4vh,18px)] @min-[1000px]:grid-cols-4">
        <ToolRow icon={<RotateCcw className="h-4 w-4" />} title={tr("Restart game ({0})", tierLabel(tier))} subtitle={tr(BANDING_NOTICE)} onClick={restart.open} />
        <ToolRow
          icon={<Power className="h-4 w-4" />}
          title={tr("Close running game")}
          subtitle={running ? runtime!.processes.map((p) => `${p.name} · pid ${p.pid}`).join(", ") : tr("No game is running.")}
          onClick={close.open}
          disabled={!running}
          danger
        />
        <ToolRow icon={<FileSearch className="h-4 w-4" />} title={tr("Verify game files")} subtitle={tr("Package files, frozen MID hash, HIGH host and arguments, trainer markers. Read-only.")} onClick={runVerify} disabled={verifying} />
        <ToolRow icon={<FolderOpen className="h-4 w-4" />} title={tr("Open game folder")} subtitle={boot?.layout.packageDir ?? tr("Game package")} onClick={() => open(boot?.layout.packageDir, "the game folder")} />
        <ToolRow icon={<ScrollText className="h-4 w-4" />} title={tr("View logs")} subtitle={tr("Open the folder with runtime.log (MID) or the host's play logs (HIGH).")} onClick={async () => open(await api.logsFolder(tier).catch(() => undefined), "the logs folder")} />
        <ToolRow icon={<ClipboardCopy className="h-4 w-4" />} title={tr("Copy current log path")} subtitle={mon.path ?? tr("No runtime log found yet.")} onClick={copyLog} />
        <ToolRow
          icon={<Terminal className="h-4 w-4" />}
          title={tr("Show current launch command")}
          subtitle={tr("The exact script, arguments and environment FurrVI uses — useful for support.")}
          onClick={() => {
            refresh();
            setShowCmd(true);
          }}
        />
        <ToolRow icon={<Undo2 className="h-4 w-4" />} title={tr("Reset launcher settings")} subtitle={tr("Restore graphics, tuning and trainer options to defaults. Paths are kept.")} onClick={() => setConfirmReset(true)} />
      </div>

      <div className="mt-[clamp(24px,3.2vh,40px)]">
        <ShaderPrecompile />
      </div>

      <div className="mt-[clamp(24px,3.2vh,40px)] grid items-start @min-[760px]:grid-cols-[minmax(0,1fr)_clamp(340px,34vw,560px)] gap-[clamp(16px,1.8vh,24px)]">
        <div className="space-y-[clamp(16px,1.8vh,24px)]">
          <SectionLabel>{tr("Mouse look")}</SectionLabel>
          <Panel>
            <SettingRow
              icon={<Mouse />}
              title={tr("Mouse look")}
              tip="Captures the mouse for camera look. Off by default."
              app={plan?.settings.find((s) => s.key === "mouseLook") ?? notPassed(tier)}
              control={<Switch label={tr("Mouse look")} checked={graphics.mouseLook} onChange={(v) => update((c) => void (c.graphics[tier].mouseLook = v))} />}
            />
            {graphics.mouseLook && (
              <SettingRow
                title={tr("Sensitivity")}
                app={plan?.settings.find((s) => s.key === "mouseLook") ?? notPassed(tier)}
                control={
                  <div className="w-[230px]">
                    <Slider label={tr("Mouse sensitivity")} min={0.1} max={2} step={0.1} value={graphics.mouseSensitivity} onChange={(v) => update((c) => void (c.graphics[tier].mouseSensitivity = Math.round(v * 10) / 10))} format={(v) => v.toFixed(1)} />
                  </div>
                }
              />
            )}
          </Panel>

          <Panel>
            <PanelTitle icon={<ScrollText className="h-4 w-4" />} title={tr("Recent log lines")} hint={tr("ANSI colour codes removed")} />
            <pre className="selectable h-[clamp(224px,30vh,380px)] overflow-auto whitespace-pre-wrap break-all rounded-2xl bg-black/40 p-3.5 font-mono text-[11px] leading-relaxed text-soft ring-1 ring-inset ring-white/[0.06]">
              {mon.lines.length ? mon.lines.join("\n") : tr("Nothing yet.")}
            </pre>
            {runtime?.launch && (
              <div className="mt-3 text-[clamp(12px,1.25vh,13.5px)] text-muted">{tr("Launcher pid {0} ·", tr(runtime.launch.pid))}{" "}{runtime.launch.running ? "running" : tr("exited ({0})", runtime.launch.exitCode ?? "?")}{" "}{tr("· capture {0}", tr(runtime.launch.captureLog))}</div>
            )}
          </Panel>
        </div>

        <div>
          <SectionLabel>{tr("Live performance")}</SectionLabel>
          <Panel>
            <PerfReadout mon={mon} accent="brand" />
          </Panel>
        </div>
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
            c.graphics = structuredClone(DEFAULT_GRAPHICS);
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
      <Dialog open={showCmd} onOpenChange={setShowCmd} title={tr("{0} launch command", tierLabel(tier))} description={tr("Exactly what FurrVI runs (arguments are passed separately, never as one string).")} wide>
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
