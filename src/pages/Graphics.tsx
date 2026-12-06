import { useEffect, useState } from "react";
import { Cpu, ExternalLink, FolderOpen, Gauge, Keyboard, Lamp, Layers, Monitor, MonitorCog, RotateCcw, ScanSearch, Sparkles, Sun, SunDim, Timer, Zap } from "lucide-react";
import type { AmbientMode, ConsoleProfile, GraphicsSettings, Resolution, Tier, Upscaler, WindowMode } from "@/types/api";
import { useApp } from "@/stores/app";
import { useLaunchPlan } from "@/hooks";
import { Badge, Callout, PageHeader, PageTabs, Panel } from "@/components/ui/primitives";
import { Select, Slider, Switch } from "@/components/ui/controls";
import { Button } from "@/components/ui/button";
import { SettingRow } from "@/components/settings/SettingRow";
import { AdvancedTuning } from "@/components/graphics/AdvancedTuning";
import { BuildSettings } from "@/components/graphics/BuildSettings";
import { GraphicsPresets } from "@/components/graphics/GraphicsPresets";
import { SmoothMotionOneClick, SmoothMotionPreset } from "@/components/launcher/SmoothMotionPreset";
import { LosslessButtons, LosslessOptions } from "@/components/launcher/LosslessScaling";
import { TierSwitch, type BuildPick } from "@/components/layout/TierSwitch";
import { DarnerGraphicsPanel, useDarnerInfo } from "@/components/launcher/Darner";
import { AstraGraphicsPanel, useAstraInfo } from "@/components/launcher/Astra";
import { dlssOptions, FG_NOTE, FSR_LEVELS, SERIES_X_WARNING, smoothMotionAvailable } from "@/lib/graphicsRules";
import { DEFAULT_GRAPHICS } from "@/lib/defaults";
import { tierLabel, timeAgo } from "@/lib/format";
import { api, openExternalUrl, pickNvpiExecutable } from "@/services/api";
import { HardwareSection } from "@/pages/Hardware";
import { KeybindsSection, resetKeybinds } from "@/pages/Keybinds";

import { tr } from "@/lib/i18n";
const NVPI_URL = "https://github.com/Orbmu2k/nvidiaProfileInspector";

const TABS = [
  { id: "graphics" as const, label: "Graphics", icon: MonitorCog },
  { id: "hardware" as const, label: "Hardware", icon: Cpu },
  { id: "keybinds" as const, label: "Keybinds", icon: Keyboard },
];

/**
 * Graphics and Hardware, one page with two tabs. The tab is the screen itself (graphics or hardware), so the rail,
 * "last screen" and links keep working; App renders this page for both.
 */
export function Graphics() {
  const screen = useApp((s) => s.screen);
  const go = useApp((s) => s.go);
  const detectedAt = useApp((s) => s.hardware?.report.detectedAt ?? null);
  const selectedTier = useApp((s) => s.config!.selectedTier);
  const darner = useDarnerInfo();
  const astra = useAstraInfo();
  const potato = useAstraInfo("potato");
  // the build chosen on Launch (MID is no longer offered there: HIGH)
  const selected: BuildPick = potato?.prefs.selected ? "potato" : astra?.prefs.selected ? "astra" : darner?.prefs.selected ? "max" : selectedTier === "mid" ? "high" : selectedTier;
  // Custom builds have their own graphics settings (keybinds stay per tier); MAX and ASTRA have their builds' own
  const [pick, setSel] = useState<BuildPick | null>(null);
  const sel = pick ?? selected;
  const build = sel === "max" || sel === "astra" || sel === "potato" ? sel : null;
  const tier: Tier = sel === "custom" ? "mid" : sel === "max" || sel === "astra" || sel === "potato" ? "high" : sel;
  const tab = screen === "hardware" || screen === "keybinds" ? screen : "graphics";
  const update = useApp((s) => s.update);
  const caps = useApp((s) => s.hardware?.capabilities ?? null);
  const highLocked = !!caps && !caps.highAllowed;

  return (
    <div>
      <PageHeader
        image="/assets/pages/graphics.webp"
        eyebrow={tab === "hardware" ? tr("Detect. Tune. Optimize.") : tab === "keybinds" ? tr("Bind. Play. Repeat.") : tr("Look. Light. Perform.")}
        title={tab === "hardware" ? tr("Hardware") : tab === "keybinds" ? tr("Keybinds") : tr("Graphics")}
        description={
          tab === "keybinds"
            ? tr("Your keyboard controls for {0}. Each tier keeps its own.", tierLabel(tier))
            : tab === "hardware"
            ? detectedAt
              ? tr("Your PC, detected {0} from Windows.", timeAgo(detectedAt))
              : tr("Your PC, as Windows reports it.")
            : sel === "max"
            ? tr("MAX (Darner): the same options as its card's ⋯ → Options, written into Darner's settings file.")
            : sel === "astra"
            ? tr("ASTRA (larp): ray tracing, resolution, upscaler, frame generation and the rest, passed to larp at every start.")
            : sel === "potato"
            ? tr("POTATO (larp for RTX 30 cards): the same options as ASTRA's, with its own values, passed to larp at every start (they win over F10).")
            : sel === "custom"
            ? tr("What every custom build takes: resolution, window, FSR, console, Smooth Motion and the game's own graphics options.")
            : tr("What the {0} launcher takes. Each tier keeps its own settings.", tierLabel(tier))
        }
        right={
          <>
            <PageTabs label={tr("Graphics and hardware")} tabs={TABS} value={tab} onChange={go} />
            {/* which tier's settings, and back to its defaults, in the same row as the tabs */}
            {tab !== "hardware" && (
              <>
                <span aria-hidden className="mx-1 h-8 w-px bg-white/15" />
                <TierSwitch<BuildPick>
                  value={tab === "keybinds" ? tier : sel}
                  onChange={setSel}
                  highLocked={highLocked}
                  withCustom={tab === "graphics"}
                  withBuilds={tab === "graphics"}
                  noMid
                />
                {tab === "graphics" && !build && sel !== "custom" && <GraphicsPresets tier={tier} />}
                {(tab === "keybinds" || !build) && (
                  <Button onClick={() => (tab === "keybinds" ? resetKeybinds(tier) : update((c) => void (c.graphics[sel as Tier | "custom"] = structuredClone(DEFAULT_GRAPHICS[tier]))))}>
                    <RotateCcw className="h-4 w-4" />{" "}{tr("Defaults")}</Button>
                )}
              </>
            )}
          </>
        }
      />
      {tab === "hardware" ? (
        <HardwareSection />
      ) : tab === "keybinds" ? (
        <KeybindsSection tier={tier} />
      ) : build ? (
        <div className="space-y-[clamp(12px,1.5vh,18px)]">
          <SmoothMotionOneClick build={build === "potato" ? "astra" : build} />
          <Panel>{build === "max" ? <DarnerGraphicsPanel /> : <AstraGraphicsPanel edition={build === "potato" ? "potato" : "astra"} />}</Panel>

        </div>
      ) : (
        <GraphicsSection tier={sel as Tier | "custom"} />
      )}
    </div>
  );
}

function GraphicsSection({ tier: which }: { tier: Tier | "custom" }) {
  const custom = which === "custom";
  const tier: Tier = custom ? "mid" : which;
  const [nvpiPath, setNvpiPath] = useState<string | null>(null);
  const config = useApp((s) => s.config)!;
  const caps = useApp((s) => s.hardware?.capabilities ?? null);
  const update = useApp((s) => s.update);
  const toast = useApp((s) => s.toast);
  const { plan } = useLaunchPlan(tier);
  const g = config.graphics[which] ?? DEFAULT_GRAPHICS.mid;
  const set = <K extends keyof GraphicsSettings>(k: K, v: GraphicsSettings[K]) => update((c) => void ((c.graphics[which] ??= structuredClone(DEFAULT_GRAPHICS.mid))[k] = v));
  const app = (key: string) => (custom ? undefined : plan?.settings.find((s) => s.key === key));
  const highLocked = !!caps && !caps.highAllowed;
  const sm = smoothMotionAvailable(caps);
  useEffect(() => {
    void api.nvpiPath().then(setNvpiPath).catch(() => setNvpiPath(null));
  }, []);
  const configureNvpi = async () => {
    try {
      const path = nvpiPath ?? await api.nvpiPath();
      setNvpiPath(path);
      if (path) await api.openNvpi(path);
      else await openExternalUrl(NVPI_URL);
    } catch (error) {
      toast({ kind: "error", title: tr("Could not open NVIDIA Profile Inspector"), body: String(error) });
    }
  };
  const locateNvpi = async () => {
    try {
      const path = await pickNvpiExecutable();
      if (!path) return;
      await api.setNvpiPath(path);
      setNvpiPath(path);
      toast({ kind: "ok", title: tr("NVPI found"), body: path });
    } catch (error) {
      toast({ kind: "error", title: tr("Could not save NVPI location"), body: String(error) });
    }
  };

  const windowRow = (hint: string) => (
    <SettingRow
      icon={<MonitorCog />}
      title={tr("Window")}
      tip={hint}
      app={app("windowMode")}
      control={
        <Select
          label={tr("Window")}
          value={g.windowMode ?? "windowed"}
          onChange={(v) => set("windowMode", v as WindowMode)}
          options={[
            { value: "windowed", label: tr("Windowed") },
            { value: "borderless", label: tr("Borderless (whole screen)") },
            { value: "fullscreen", label: tr("Fullscreen") },
          ]}
        />
      }
    />
  );

  const resolutionRow = (hint: string) => (
    <SettingRow
      icon={<Monitor />}
      title={tr("Resolution")}
      tip={hint}
      app={app("resolution")}
      control={
        <Select
          label={tr("Resolution")}
          value={g.resolution}
          onChange={(v) => set("resolution", v as Resolution)}
          options={[
            { value: "720p", label: tr("720p (1280 × 720)") },
            { value: "1080p", label: tr("1080p (1920 × 1080)") },
            { value: "1440p", label: tr("1440p (2560 × 1440)") },
          ]}
        />
      }
    />
  );
  const consoleRow = (
    <SettingRow
      icon={<Layers />}
      title={tr("Console profile")}
      tags={
        <>
          {g.console === "series-x" && <Badge tone="brand" className="normal-case tracking-normal">{tr("Experimental")}</Badge>}
        </>
      }
      tip={SERIES_X_WARNING}
      app={app("console")}
      control={
        <Select
          label={tr("Console profile")}
          value={g.console}
          onChange={(v) => set("console", v as ConsoleProfile)}
          options={[
            { value: "series-s", label: tr("Series S (Recommended)") },
            { value: "series-x", label: tr("Series X (Experimental)"), hint: tr("Severe stalls in current builds") },
          ]}
        />
      }
    >
      {g.console === "series-x" && <Callout className="mt-3">{tr(SERIES_X_WARNING)}</Callout>}
    </SettingRow>
  );
  const smoothMotionRow = (
    <SettingRow
      icon={<Gauge />}
      title={tr("Smooth Motion (NVIDIA)")}
      tip="Driver-level frame doubling: shown frames double and input lag rises slightly; real FPS is unchanged."
      app={app("smoothMotion")}
      description={tr("Configure Smooth Motion for each executable in NVIDIA Profile Inspector.")}
      control={
        <div className="flex items-center gap-3">
          {!sm.available && <Badge tone="muted">{tr("Not available")}</Badge>}
          {nvpiPath ? (
            <button type="button" onClick={() => void configureNvpi()} className="inline-flex cursor-pointer items-center gap-1.5 text-[clamp(12px,1.25vh,13.5px)] font-medium text-white/70 transition-colors hover:text-white" title={tr(nvpiPath)}>{tr("Configure")}{" "}<ExternalLink className="h-3.5 w-3.5" />
            </button>
          ) : (
            <>
              <button type="button" onClick={() => void locateNvpi()} className="inline-flex cursor-pointer items-center gap-1.5 text-[clamp(12px,1.25vh,13.5px)] font-medium text-white/70 transition-colors hover:text-white">{tr("Locate")}{" "}<FolderOpen className="h-3.5 w-3.5" />
              </button>
              <button type="button" onClick={() => void configureNvpi()} className="inline-flex cursor-pointer items-center gap-1.5 text-[clamp(12px,1.25vh,13.5px)] font-medium text-white/70 transition-colors hover:text-white">{tr("Open NVPI")}{" "}<ExternalLink className="h-3.5 w-3.5" />
              </button>
            </>
          )}
        </div>
      }
    >
      <SmoothMotionPreset nvpiFound={!!nvpiPath} />
    </SettingRow>
  );

  const fsrRows = (
    <>
      <SettingRow
        icon={<Zap />}
        title={tr("FSR quality")}
        tip="The game's own FSR upscaler level (fsrQuality 0–4), written into settings.xml. 2 is the value MID has always used."
        app={app("fsrQuality")}
        control={<Select label={tr("FSR quality")} value={String(g.fsrQuality)} onChange={(v) => set("fsrQuality", Number(v))} options={FSR_LEVELS} />}
      />
      <SettingRow
        icon={<ScanSearch />}
        title={tr("FSR sharpening")}
        tip="The game's fsrSharpen value. Default 0.45."
        app={app("fsrSharpen")}
        control={
          <div className="w-[230px]">
            <Slider label={tr("FSR sharpening")} min={0} max={1} step={0.05} value={g.fsrSharpen} onChange={(v) => set("fsrSharpen", Math.round(v * 100) / 100)} format={(v) => v.toFixed(2)} />
          </div>
        }
      />
    </>
  );

  // Custom builds (VIctory forks built on this PC): what their launch script takes, Smooth Motion for
  // furrvi-custom.exe, and the game's own graphics options.
  if (custom) {
    return (
      <div className="@container">
        <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-2">
          <Panel>
            {resolutionRow("Output resolution, written into each custom build's settings.xml for each run.")}
            {windowRow("Windowed, Borderless (a frameless window over the whole screen) or Fullscreen (the screen switches to the game's resolution while it is in front). Needs a build FurrVI built (its window fix).")}
            {fsrRows}
            {consoleRow}
          </Panel>
          <Panel>{smoothMotionRow}</Panel>
        </div>
        <BuildSettings tier="custom" />
      </div>
    );
  }

  return (
    <div className="@container">
      {tier === "high" && highLocked && <Callout tone="bad" className="mb-4">{tr("HIGH needs a supported NVIDIA RTX GPU. You can edit these settings, but HIGH will not launch on this PC.")}</Callout>}

      {/* one column on small windows; on wide ones the main settings sit left and the rest stack on the right */}
      <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-2">
        <div className="space-y-[clamp(16px,1.8vh,24px)]">
          {tier === "mid" ? (
            <Panel>
              {resolutionRow("Output resolution, written into the game's settings.xml for each run.")}
              <SettingRow
                icon={<Zap />}
                title={tr("FSR quality")}
                tip="The game's own FSR upscaler level (fsrQuality 0–4), written into settings.xml. 2 is the value MID has always used."
                app={app("fsrQuality")}
                control={<Select label={tr("FSR quality")} value={String(g.fsrQuality)} onChange={(v) => set("fsrQuality", Number(v))} options={FSR_LEVELS} />}
              />
              <SettingRow
                icon={<ScanSearch />}
                title={tr("FSR sharpening")}
                tip="The game's fsrSharpen value. Default 0.45."
                app={app("fsrSharpen")}
                control={
                  <div className="w-[230px]">
                    <Slider label={tr("FSR sharpening")} min={0} max={1} step={0.05} value={g.fsrSharpen} onChange={(v) => set("fsrSharpen", Math.round(v * 100) / 100)} format={(v) => v.toFixed(2)} />
                  </div>
                }
              />
              {tr(consoleRow)}
              {tr(smoothMotionRow)}
              <SettingRow
                icon={<Sparkles />}
                title={tr("Lossless Scaling (Steam)")}
                tip="Optional third-party scaling and frame-generation utility. Steam lists windowed and borderless modes as supported; exclusive fullscreen is not supported on a single display."
                description={tr("Optional scaling and frame generation. Use the game in windowed or borderless mode.")}
                control={<LosslessButtons />}
              >
                <LosslessOptions />
              </SettingRow>
            </Panel>
          ) : (
            <Panel>
              {resolutionRow("Higher resolution costs GPU time; the CPU is usually the limit.")}
              {windowRow("Windowed, Borderless (a frameless window over the whole screen) or Fullscreen (the screen switches to the game's resolution while it is in front; Alt+Tab puts the desktop back).")}
              <SettingRow
                icon={<Sparkles />}
                title={tr("DLSS")}
                tip="Off renders without DLSS (the game's own picture at the chosen resolution): sharper motion, lower frame rate. Useful to tell a DLSS artifact from a game one."
                control={
                  <Switch
                    label={tr("DLSS")}
                    checked={g.upscaler !== "dlss-off"}
                    onChange={(on) => set("upscaler", on ? ((localStorage.getItem("furrvi.lastDlssMode") as Upscaler | null) ?? "dlss-quality") : "dlss-off")}
                  />
                }
              />
              <SettingRow
                icon={<Zap />}
                title={tr("DLSS mode")}
                tip="HIGH upscales with DLSS through Streamline. Quality looks best; Performance is fastest."
                app={app("upscaler")}
                control={
                  <Select
                    label={tr("DLSS mode")}
                    value={g.upscaler === "dlss-off" ? (localStorage.getItem("furrvi.lastDlssMode") ?? "dlss-quality") : g.upscaler}
                    disabled={g.upscaler === "dlss-off"}
                    onChange={(v) => {
                      localStorage.setItem("furrvi.lastDlssMode", v);
                      set("upscaler", v as Upscaler);
                    }}
                    options={dlssOptions(caps)}
                  />
                }
              />
              <SettingRow
                icon={<Sparkles />}
                title={tr("Frame generation")}
                tags={<Badge tone="brand" className="normal-case tracking-normal">{tr("Experimental")}</Badge>}
                tip={FG_NOTE}
                app={app("frameGeneration")}
                control={<Switch label={tr("Frame generation")} checked={g.frameGeneration} onChange={(v) => set("frameGeneration", v)} />}
              />
              <SettingRow
                icon={<Sun />}
                title={tr("Ray tracing")}
                tags={<Badge tone="brand" className="normal-case tracking-normal">{tr("Experimental")}</Badge>}
                tip="Turns on the game's own ray-traced indirect light (its BVH builder). Past runs measured about +40 ms per frame, roughly half the frame rate. HIGH only: MID stays without it."
                description={tr("Real indirect light from the game's ray tracing. Off keeps the soft-fill lighting HIGH uses now.")}
                app={app("rayTracing")}
                control={<Switch label={tr("Ray tracing")} checked={g.rayTracing} onChange={(v) => set("rayTracing", v)} />}
              />
              {tr(consoleRow)}
              {tr(smoothMotionRow)}
              <SettingRow
                icon={<Sparkles />}
                title={tr("Lossless Scaling (Steam)")}
                tip="Optional third-party scaling and frame-generation utility. Steam lists windowed and borderless modes as supported; exclusive fullscreen is not supported on a single display."
                description={tr("Optional scaling and frame generation. Use the game in windowed or borderless mode.")}
                control={<LosslessButtons />}
              >
                <LosslessOptions />
              </SettingRow>
            </Panel>
          )}
        </div>
        <div className="space-y-[clamp(16px,1.8vh,24px)]">
          {tier === "mid" ? (
            <>
              <Panel>
                <SettingRow
                  icon={<Lamp />}
                  title={tr("Ambient light")}
                  tip="Constant: flat fill (default). Estimate: scene-following light, so nights stay dark and lamps light. Off: no ambient fill."
                  app={app("ambientMode")}
                  control={
                    <Select
                      label={tr("Ambient light")}
                      value={g.ambientMode}
                      onChange={(v) => set("ambientMode", v as AmbientMode)}
                      options={[
                        { value: "Constant", label: tr("Constant") },
                        { value: "Estimate", label: tr("Estimate") },
                        { value: "Off", label: tr("Off") },
                      ]}
                    />
                  }
                />
                <SettingRow
                  icon={<SunDim />}
                  title={tr("Ambient floor")}
                  tip="Minimum fill. Lower = darker nights; higher = brighter faces in shade."
                  app={app("ambientFloor")}
                  control={
                    <div className="w-[230px]">
                      <Slider label={tr("Ambient floor")} min={0} max={1} step={0.01} value={g.ambientFloor} onChange={(v) => set("ambientFloor", Math.round(v * 100) / 100)} format={(v) => v.toFixed(2)} />
                    </div>
                  }
                />
              </Panel>
              <Panel>
                <SettingRow
                  icon={<Timer />}
                  title={tr("Frames in flight")}
                  tip="2 = smoother; 1 = lower input lag."
                  app={app("framesInFlight")}
                  control={
                    <Select
                      label={tr("Frames in flight")}
                      value={String(g.framesInFlight)}
                      onChange={(v) => set("framesInFlight", Number(v))}
                      options={[
                        { value: "2", label: tr("2 (smoother)") },
                        { value: "1", label: tr("1 (lower input lag)") },
                      ]}
                    />
                  }
                />
              </Panel>
            </>
          ) : null}
          <AdvancedTuning tier={tier} />
        </div>
      </div>
      <BuildSettings tier={tier} />
    </div>
  );
}
