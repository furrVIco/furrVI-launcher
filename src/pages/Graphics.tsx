import { useEffect, useState } from "react";
import { Group, Row, Toggle } from "@/components/launcher/SettingsForm";
import { cn } from "@/lib/cn";
import { ChevronDown, Cpu, ExternalLink, FolderOpen, Keyboard, MonitorCog, RotateCcw } from "lucide-react";
import type { ConsoleProfile, GraphicsSettings, Resolution, Tier, Upscaler, WindowMode } from "@/types/api";
import { useApp } from "@/stores/app";
import { Badge, Callout, PageHeader, PageTabs, Panel } from "@/components/ui/primitives";
import { Select, Slider } from "@/components/ui/controls";
import { Button } from "@/components/ui/button";
import { AdvancedTuning } from "@/components/graphics/AdvancedTuning";
import { BuildSettings } from "@/components/graphics/BuildSettings";
import { GraphicsPresets } from "@/components/graphics/GraphicsPresets";
import { SmoothMotionOneClick, SmoothMotionPreset } from "@/components/launcher/SmoothMotionPreset";
import { LosslessButtons, LosslessOptions } from "@/components/launcher/LosslessScaling";
import { TierSwitch, type BuildPick } from "@/components/layout/TierSwitch";
import { DarnerGraphicsPanel } from "@/components/launcher/Darner";
import { AstraGraphicsPanel, useAstraInfo } from "@/components/launcher/Astra";
import { VodkaGraphicsPanel, useVodkaInfo } from "@/components/launcher/Vodka";
import { KelvarokGraphicsPanel, useKelvarokInfo } from "@/components/launcher/Kelvarok";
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
  const astra = useAstraInfo();
  const vodka = useVodkaInfo();
  const kelvarok = useKelvarokInfo();
  // the build chosen on Launch: MAX unless ASTRA, VODKA or KELVAROK is (HIGH and MID are no longer offered)
  const selected: BuildPick = kelvarok?.prefs.selected ? "kelvarok" : vodka?.prefs.selected ? "vodka" : astra?.prefs.selected ? "astra" : "max";
  // Custom builds have their own graphics settings (keybinds stay per tier); MAX, ASTRA, VODKA and KELVAROK have their builds' own
  const [pick, setSel] = useState<BuildPick | null>(null);
  const sel = pick ?? selected;
  const build = sel === "max" || sel === "astra" || sel === "vodka" || sel === "kelvarok" ? sel : null;
  const tier: Tier = sel === "mid" || sel === "high" ? sel : sel === "custom" ? "mid" : "high";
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
            : tr("Used from the next start.")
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
          {build === "max" && <SmoothMotionOneClick build="max" />}
          <Panel>{build === "max" ? <DarnerGraphicsPanel /> : build === "astra" ? <AstraGraphicsPanel edition="astra" /> : build === "vodka" ? <VodkaGraphicsPanel /> : <KelvarokGraphicsPanel />}</Panel>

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
  const g = config.graphics[which] ?? DEFAULT_GRAPHICS.mid;
  const set = <K extends keyof GraphicsSettings>(k: K, v: GraphicsSettings[K]) => update((c) => void ((c.graphics[which] ??= structuredClone(DEFAULT_GRAPHICS.mid))[k] = v));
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

  const [advanced, setAdvanced] = useState(false);
  const picked = (k: string, v: string, opts: { value: string; label: string }[], onChange: (v: string) => void) => (
    <Select label={tr(k)} className="!w-full" value={v} onChange={onChange} options={opts} />
  );
  const link = "inline-flex cursor-pointer items-center gap-1.5 text-[13px] font-medium text-white/70 transition-colors hover:text-white";

  // the same layout as ASTRA's options: cards of short rows, the explanations in the tooltips, the rest under Advanced
  return (
    <div className="space-y-[clamp(16px,1.8vh,24px)]">
      {!custom && highLocked && <Callout tone="bad">{tr("HIGH needs a supported NVIDIA RTX GPU. You can edit these settings, but HIGH will not launch on this PC.")}</Callout>}
      <Panel>
        <div className="space-y-4 text-sm">
          <Group title="Picture">
            <Row label="Resolution" hint="Output resolution, written into the game's settings.xml for each run.">
              {picked("Resolution", g.resolution, [
                { value: "720p", label: tr("720p (1280 × 720)") },
                { value: "1080p", label: tr("1080p (1920 × 1080)") },
                { value: "1440p", label: tr("1440p (2560 × 1440)") },
                { value: "custom", label: tr("Custom…") },
              ], (v) => set("resolution", v as Resolution))}
            </Row>
            {g.resolution === "custom" && (
              <Row label="Custom size" hint="Width × height in pixels, e.g. 2560x1080 for an ultrawide. 320–7680 wide, 240–4320 tall.">
                <CustomSize value={g.customResolution} onChange={(v) => set("customResolution", v)} />
              </Row>
            )}
            <Row label="Window" hint="Borderless: a frameless window over the whole screen. Fullscreen: the screen switches to the game's resolution while it is in front.">
              {picked("Window", g.windowMode ?? "windowed", [
                { value: "windowed", label: tr("Windowed") },
                { value: "borderless", label: tr("Borderless") },
                { value: "fullscreen", label: tr("Fullscreen") },
              ], (v) => set("windowMode", v as WindowMode))}
            </Row>
            {custom ? (
              <>
                <Row label="FSR quality" hint="The game's own FSR upscaler level (0–4). 2 is the default.">
                  {picked("FSR quality", String(g.fsrQuality), FSR_LEVELS, (v) => set("fsrQuality", Number(v)))}
                </Row>
                <Row label="FSR sharpening" hint="The game's fsrSharpen value. Default 0.45.">
                  <Slider label={tr("FSR sharpening")} min={0} max={1} step={0.05} value={g.fsrSharpen} onChange={(v) => set("fsrSharpen", Math.round(v * 100) / 100)} format={(v) => v.toFixed(2)} />
                </Row>
              </>
            ) : (
              <>
                <Row label="DLSS" hint="Quality looks best; Performance is fastest. Off renders the game's own picture: sharper motion, lower frame rate.">
                  <Select
                    label={tr("DLSS")}
                    className="!w-full"
                    value={g.upscaler}
                    onChange={(v) => {
                      if (v !== "dlss-off") localStorage.setItem("furrvi.lastDlssMode", v);
                      set("upscaler", v as Upscaler);
                    }}
                    options={[...dlssOptions(caps), { value: "dlss-off", label: tr("Off") }]}
                  />
                </Row>
                <Toggle label="Ray tracing (experimental)" hint="The game's own ray-traced indirect light. Past runs measured about +40 ms per frame, roughly half the frame rate." checked={g.rayTracing} onChange={(v) => set("rayTracing", v)} />
              </>
            )}
            <Row label="Console profile" hint={SERIES_X_WARNING}>
              {picked("Console profile", g.console, [
                { value: "series-s", label: tr("Series S") },
                { value: "series-x", label: tr("Series X (experimental)") },
              ], (v) => set("console", v as ConsoleProfile))}
            </Row>
            {g.console === "series-x" && <Callout className="my-2">{tr(SERIES_X_WARNING)}</Callout>}
          </Group>

          <Group title="Frames">
            {!custom && <Toggle label="Frame generation (experimental)" hint={FG_NOTE} checked={g.frameGeneration} onChange={(v) => set("frameGeneration", v)} />}
            <Row label="Smooth Motion (NVIDIA)" hint="Driver-level frame doubling, set per executable in NVIDIA Profile Inspector.">
              <div className="flex items-center justify-end gap-3">
                {!sm.available && <Badge tone="muted">{tr("Not available")}</Badge>}
                {!nvpiPath && (
                  <button type="button" onClick={() => void locateNvpi()} className={link}>
                    {tr("Locate")} <FolderOpen className="h-3.5 w-3.5" />
                  </button>
                )}
                <button type="button" onClick={() => void configureNvpi()} className={link} title={nvpiPath ?? undefined}>
                  {nvpiPath ? tr("Configure") : tr("Open NVPI")} <ExternalLink className="h-3.5 w-3.5" />
                </button>
              </div>
            </Row>
            {!custom && (
              <Row label="Lossless Scaling (Steam)" hint="Optional scaling and frame generation. Use the game in windowed or borderless mode.">
                <div className="flex justify-end">
                  <LosslessButtons />
                </div>
              </Row>
            )}
          </Group>
        </div>
      </Panel>

      <div>
        <button type="button" onClick={() => setAdvanced((a) => !a)} className="flex cursor-pointer items-center gap-1.5 text-[13px] text-muted hover:text-white">
          <ChevronDown className={cn("h-4 w-4 transition-transform", advanced && "rotate-180")} /> {tr("Advanced")}
        </button>
        {advanced && (
          <div className="mt-3 space-y-[clamp(16px,1.8vh,24px)]">
            <Panel>
              <Group title="Smooth Motion">
                <div className="py-2">
                  <SmoothMotionPreset nvpiFound={!!nvpiPath} />
                </div>
              </Group>
              {!custom && (
                <div className="mt-4">
                  <Group title="Lossless Scaling">
                    <div className="py-2">
                      <LosslessOptions />
                    </div>
                  </Group>
                </div>
              )}
            </Panel>
            {!custom && <AdvancedTuning tier={tier} />}
            <BuildSettings tier={which} />
          </div>
        )}
      </div>
    </div>
  );
}

/** The Resolution row's custom size: "WIDTHxHEIGHT", checked when the field is left (320–7680 × 240–4320). */
function CustomSize({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const commit = () => {
    const m = draft.trim().toLowerCase().match(/^(\d{2,5})\s*[x×*]\s*(\d{2,5})$/);
    if (!m) return setDraft(value);
    const w = Math.min(7680, Math.max(320, Number(m[1])));
    const h = Math.min(4320, Math.max(240, Number(m[2])));
    onChange(`${w}x${h}`);
  };
  return (
    <input
      className="h-9 w-[200px] rounded-lg bg-white/[0.06] px-3 text-[13px] text-strong ring-1 ring-inset ring-white/[0.12] outline-none placeholder:text-white/30 focus:ring-white/40"
      value={draft}
      inputMode="numeric"
      placeholder="1920x1080"
      aria-label={tr("Custom resolution")}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}
