import { useLaunchPlan } from "@/hooks";
import { useApp } from "@/stores/app";
import type { CcdPlacement, HardwareOverrides, Tier } from "@/types/api";
import { Cpu, Grid2x2, Layers3, SlidersHorizontal, Split, SquareStack } from "lucide-react";
import { Badge, Callout, Panel, PanelTitle } from "@/components/ui/primitives";
import { Segmented, Slider, Switch } from "@/components/ui/controls";
import { Button } from "@/components/ui/button";
import { SettingRow } from "@/components/settings/SettingRow";

import { tr } from "@/lib/i18n";
function Differs({ show }: { show: boolean }) {
  return show ? <Badge tone="warn">{tr("Override · differs from auto")}</Badge> : null;
}

export function AdvancedTuning({ tier }: { tier: Tier }) {
  const hw = useApp((s) => s.hardware);
  const config = useApp((s) => s.config)!;
  const update = useApp((s) => s.update);
  const { plan } = useLaunchPlan(tier);
  const ov = config.hardwareOverrides;
  const manual = ov.mode === "manual";
  const setOv = (fn: (o: HardwareOverrides) => void) => update((c) => fn(c.hardwareOverrides));
  const app = (key: string) => plan?.settings.find((s) => s.key === key);

  if (!hw) return null;
  const a = hw.auto;
  const g = hw.report.gpu;
  const c = hw.report.cpu;
  const tex = manual ? (ov.textureRoomPercentMid ?? a.textureRoomPercentMid) : a.textureRoomPercentMid;
  const texHigh = manual ? (ov.textureRoomPercentHigh ?? a.textureRoomPercentHigh) : a.textureRoomPercentHigh;
  const ccd = manual ? (ov.ccd ?? a.ccd) : a.ccd;
  const lane = manual ? (ov.laneCore ?? a.laneCore) : a.laneCore;
  const rebar = manual ? (ov.rebarWindows ?? a.rebarWindows) : a.rebarWindows;
  const steps = manual ? (ov.cardStepsMb ?? a.cardStepsMb) : a.cardStepsMb;

  return (
    <div className="mt-8">
      <Panel>
        <PanelTitle
          icon={<SlidersHorizontal className="h-4 w-4" />}
          title={tr("Advanced tuning")}
          hint={tr("Values the tier launcher uses for memory, CPU placement and card submissions.")}
          right={
            <Segmented
              label={tr("Tuning mode")}
              value={ov.mode}
              onChange={(v) => setOv((o) => void (o.mode = v))}
              options={[
                { value: "auto", label: tr("Auto") },
                { value: "manual", label: tr("Manual") },
              ]}
            />
          }
        />
        {tier === "mid" && (
          <Callout tone="info" className="mb-2">{tr("Passed to the MID launcher on each launch as -TextureRoomPercent, -Ccd, -LaneCore, -WindowsBarMB/-Pct and -CardStepsMB. Auto picks values from your hardware; Manual lets you set them.")}</Callout>
        )}

        <SettingRow
          icon={<SquareStack />}
          title={tr("Texture memory")}
          tip="VICTORY_TEXTURE_ROOM_PERCENT: the share of VRAM the host may fill with textures. Rule: 24 GB → MID 88 / HIGH 94 · 16 GB → 80 · 12 GB → 70 · 8 GB → 60."
          description={tr("Auto: {0}% — {1}", tier === "high" ? a.textureRoomPercentHigh : a.textureRoomPercentMid, a.textureReason)}
          tags={<Differs show={manual && (tier === "high" ? texHigh !== a.textureRoomPercentHigh : tex !== a.textureRoomPercentMid)} />}
          app={app("textureRoom")}
          control={
            <div className="w-72">
              {tier === "high" ? (
                <Slider label={tr("HIGH texture memory")} min={40} max={95} step={1} value={texHigh} disabled={!manual} onChange={(v) => setOv((o) => void (o.textureRoomPercentHigh = v))} format={(v) => `${v}%`} />
              ) : (
                <Slider label={tr("MID texture memory")} min={40} max={95} step={1} value={tex} disabled={!manual} onChange={(v) => setOv((o) => void (o.textureRoomPercentMid = v))} format={(v) => `${v}%`} />
              )}
            </div>
          }
        />
        {tier === "high" && (
          <Callout tone="info" className="mt-2">{tr("The HIGH launcher takes texture memory (-TextureRoomPercent) only; it fixes the rest of its tuning itself. Auto picks the value from your hardware; Manual lets you set it.")}</Callout>
        )}
        {tier === "mid" && (
          <>
            <SettingRow
              icon={<Split />}
              title={tr("CCD placement")}
              tip="VICTORY_CCD (MID): keeps the game's busy threads on the far CCD of two-CCD Ryzens (5900X/5950X, 7900X/7950X, 9900X/9950X). Off elsewhere."
              description={tr("Auto: {0} — {1}", a.ccd, a.ccdReason)}
              tags={<Differs show={manual && ccd !== a.ccd} />}
              app={app("ccd")}
              control={
                <Segmented<CcdPlacement>
                  label={tr("CCD placement")}
                  value={ccd}
                  disabled={!manual}
                  onChange={(v) => setOv((o) => void (o.ccd = v))}
                  options={[
                    { value: "far", label: tr("Far"), disabled: !c.dualCcdRyzen, title: c.dualCcdRyzen ? undefined : tr("Only for two-CCD Ryzen CPUs") },
                    { value: "off", label: tr("Off") },
                  ]}
                />
              }
            />
            <SettingRow
              icon={<Cpu />}
              title={tr("Lane core")}
              tip="VICTORY_LANE_CORE (MID): reserves a core for the submit lane. On for 8+ cores, off for 6 or fewer."
              description={tr("Auto: {0} — {1}", a.laneCore ? "on" : "off", a.laneCoreReason)}
              tags={<Differs show={manual && lane !== a.laneCore} />}
              app={app("laneCore")}
              control={<Switch label={tr("Lane core")} checked={lane} disabled={!manual} onChange={(v) => setOv((o) => void (o.laneCore = v))} />}
            />
            <SettingRow
              icon={<Grid2x2 />}
              title={tr("ReBAR windows")}
              tip="VICTORY_WINDOWS_BAR_MB / _PCT (MID): CPU-visible card memory windows. Only with Resizable BAR on and 16 GB+ VRAM; default 1024 MB / 95%."
              description={tr("Auto: {0} — {1}", a.rebarWindows.mb ? `${a.rebarWindows.mb} MB / ${a.rebarWindows.pct}%` : "off", a.rebarReason)}
              tags={<Differs show={manual && (rebar.mb !== a.rebarWindows.mb || rebar.pct !== a.rebarWindows.pct)} />}
              app={app("rebarMb")}
              control={
                <div className="flex items-center gap-3">
                  <Switch
                    label={tr("ReBAR windows")}
                    checked={rebar.mb > 0}
                    disabled={!manual || g?.resizableBar !== "enabled"}
                    onChange={(v) => setOv((o) => void (o.rebarWindows = v ? { mb: 1024, pct: 95 } : { mb: 0, pct: 0 }))}
                  />
                  <span className="w-28 text-right font-mono text-xs text-soft">{rebar.mb ? tr("{0} MB / {1}%", rebar.mb, rebar.pct) : "off"}</span>
                </div>
              }
            />
            <SettingRow
              icon={<Layers3 />}
              title={tr("Card-step buffer")}
              tip="VICTORY_CARD_STEPS_MB (MID): buffer per submission for card steps. 4 MB refused heavy scenes and waited 80–140 ms; 16 MB is the fix. 8 MB on 8 GB cards."
              description={tr("Auto: {0} MB — {1}", a.cardStepsMb, a.cardStepsReason)}
              tags={<Differs show={manual && steps !== a.cardStepsMb} />}
              app={app("cardStepsMb")}
              control={
                <Segmented<"8" | "16" | "32">
                  label={tr("Card-step buffer")}
                  value={String(steps) as "8" | "16" | "32"}
                  disabled={!manual}
                  onChange={(v) => setOv((o) => void (o.cardStepsMb = Number(v)))}
                  options={[
                    { value: "8", label: tr("8 MB") },
                    { value: "16", label: tr("16 MB") },
                    { value: "32", label: tr("32 MB") },
                  ]}
                />
              }
            />
          </>
        )}
        {manual && (
          <div className="flex justify-end">
            <Button
              variant="ghost"
              size="sm"
              onClick={() =>
                setOv((o) => {
                  o.textureRoomPercentMid = null;
                  o.textureRoomPercentHigh = null;
                  o.ccd = null;
                  o.laneCore = null;
                  o.rebarWindows = null;
                  o.cardStepsMb = null;
                })
              }
            >{tr("Reset overrides to auto")}</Button>
          </div>
        )}
      </Panel>
    </div>
  );
}
