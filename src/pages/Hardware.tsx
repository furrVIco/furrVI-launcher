import { useState } from "react";
import { Cpu, MemoryStick, MonitorCog, RefreshCw } from "lucide-react";
import type { HardwareOverrides } from "@/types/api";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import { KV, Panel, SectionLabel, Spinner, StatusIcon } from "@/components/ui/primitives";
import { Switch } from "@/components/ui/controls";
import { Button } from "@/components/ui/button";
import { gbFromMb, yesNo } from "@/lib/format";

import { tr } from "@/lib/i18n";
/** The Hardware tab of the Graphics page (its hero lives in Graphics.tsx). */
export function HardwareSection() {
  const hw = useApp((s) => s.hardware);
  const config = useApp((s) => s.config)!;
  const update = useApp((s) => s.update);
  const toast = useApp((s) => s.toast);
  const [scanning, setScanning] = useState(false);
  const ov = config.hardwareOverrides;
  const setOv = (fn: (o: HardwareOverrides) => void) => update((c) => fn(c.hardwareOverrides));

  const rescan = async () => {
    setScanning(true);
    try {
      useApp.getState().setHardware(await api.detectHardware(true));
      toast({ kind: "ok", title: tr("Hardware detected again") });
    } catch (e) {
      toast({ kind: "error", title: tr("Detection failed"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setScanning(false);
    }
  };

  if (!hw) return <Spinner label={tr("Detecting hardware…")} />;
  const g = hw.report.gpu;
  const c = hw.report.cpu;
  const m = hw.report.memory;

  return (
    <div className="@container">
      <SectionLabel
        right={
          <Button size="sm" onClick={rescan} loading={scanning}>
            <RefreshCw className="h-3.5 w-3.5" />{" "}{tr("Detect again")}</Button>
        }
      >{tr("Detected hardware")}</SectionLabel>
      <div className="grid grid-cols-2 gap-[clamp(16px,1.8vh,24px)] @min-[760px]:grid-cols-3">
        <Panel>
          <HwHead icon={<MonitorCog className="h-4 w-4" />} kind="GPU" name={g?.name ?? "Not detected"} sub={g ? tr("{0} · driver {1}", g.vendor.toUpperCase(), g.driverVersion ?? "unknown") : undefined} />
          <KV k="Dedicated VRAM" v={gbFromMb(g?.dedicatedVramMb, 1)} />
          <KV k="RTX" v={g ? (g.isRtx ? `Yes${g.rtxGeneration ? ` · ${g.rtxGeneration} series` : ""}` : "No") : "Unknown"} tone={g?.isRtx ? "ok" : undefined} />
          <KV k="Direct3D 12" v={yesNo(g?.d3d12)} />
          <KV k="Shader model" v={g?.highestShaderModel ?? "Unknown"} tone={g?.shaderModel66 ? "ok" : g?.shaderModel66 === false ? "bad" : "muted"} />
          <KV k="Mesh shaders" v={yesNo(g?.meshShaders)} tone={g?.meshShaders ? "ok" : g?.meshShaders === false ? "bad" : "muted"} />
          <KV k="Resizable BAR" v={g?.resizableBar === "enabled" ? "On" : g?.resizableBar === "not-reported" ? "Not reported" : "Unknown"} tone={g?.resizableBar === "enabled" ? "ok" : "muted"} />
          {hw.report.gpus.length > 1 && <div className="mt-2 text-[clamp(11px,1.15vh,12.5px)] text-muted">{tr("Also present: {0}", hw.report.gpus.filter((x) => x.name !== g?.name).map((x) => x.name).join(", "))}</div>}
        </Panel>
        <Panel>
          <HwHead icon={<Cpu className="h-4 w-4" />} kind="CPU" name={c.name.replace(/\(TM\)|\(R\)/g, "")} sub={tr(c.vendor)} />
          <KV k="Physical cores" v={c.physicalCores ?? "Unknown"} />
          <KV k="Logical processors" v={c.logicalCores ?? "Unknown"} />
          <KV k="AVX2" v={yesNo(c.avx2)} tone={c.avx2 ? "ok" : c.avx2 === false ? "bad" : "muted"} />
          <KV k="CCDs" v={c.ccdCount ?? "Unknown"} />
          <KV k="Dual-CCD Ryzen" v={c.dualCcdRyzen ? "Yes" : "No"} />
          {c.ccdSource && <div className="mt-1 text-[clamp(11px,1.15vh,12.5px)] text-muted">{tr("CCDs from {0}", tr(c.ccdSource))}</div>}
        </Panel>
        <Panel>
          <HwHead icon={<MemoryStick className="h-4 w-4" />} kind="Memory" name={`${gbFromMb(m.installedMb)} RAM`} sub={tr(hw.report.os.name)} />
          <KV k="Usable by Windows" v={gbFromMb(m.visibleMb, 1)} />
          <KV k="Available now" v={gbFromMb(m.availableMb, 1)} />
          {m.speedMts != null && (
            <KV
              k="Speed"
              v={m.ratedMts != null && m.ratedMts > m.speedMts ? `${m.speedMts} MT/s ${tr("of {0} rated: XMP / DOCP / EXPO is off in the BIOS", m.ratedMts)}` : `${m.speedMts} MT/s`}
              tone={m.ratedMts != null && m.ratedMts - m.speedMts > 100 ? "bad" : "ok"}
            />
          )}
          <KV k="OS build" v={hw.report.os.build ?? "Unknown"} />
          <div className="mt-[clamp(12px,1.5vh,18px)] space-y-[clamp(6px,0.9vh,10px)] border-t border-white/[0.08] pt-[clamp(12px,1.5vh,18px)]">
            {hw.requirements.map((r) => (
              <div key={r.id} className="flex items-center gap-2 text-[clamp(13px,1.35vh,14.5px)]">
                <StatusIcon status={r.status} className="h-[clamp(14px,1.5vh,16px)] w-[clamp(14px,1.5vh,16px)]" />
                <span className="text-soft">{tr(r.label)}</span>
              </div>
            ))}
          </div>
        </Panel>
      </div>

      {hw.capabilities.rtxSource !== "detected" && (
        <Panel className="mt-[clamp(16px,1.8vh,24px)] flex items-center justify-between">
          <div>
            <div className="text-[clamp(14px,1.5vh,16px)] font-medium text-strong">{tr("GPU type could not be detected")}</div>
            <div className="text-[clamp(12px,1.25vh,13.5px)] text-muted">{tr("Confirm only if this PC has an NVIDIA RTX card. A detected non-RTX GPU cannot be overridden.")}</div>
          </div>
          <Switch label={tr("My GPU is an NVIDIA RTX card")} checked={!!ov.assumeRtx} onChange={(v) => setOv((o) => void (o.assumeRtx = v))} />
        </Panel>
      )}

    </div>
  );
}

function HwHead({ icon, kind, name, sub }: { icon: React.ReactNode; kind: string; name: string; sub?: string }) {
  return (
    <div className="mb-[clamp(12px,1.5vh,18px)] border-b border-white/[0.08] pb-[clamp(12px,1.6vh,20px)]">
      <div className="mb-[clamp(8px,1.1vh,14px)] flex items-center gap-2.5">
        <div className="flex h-[clamp(28px,3.4vh,38px)] w-[clamp(28px,3.4vh,38px)] items-center justify-center rounded-full bg-white/[0.06] text-white ring-1 ring-white/10">{tr(icon)}</div>
        <span className="text-[12px] font-semibold uppercase leading-4 tracking-[0.14em] text-muted">{tr(kind)}</span>
      </div>
      <div className="truncate text-[clamp(20px,2.5vh,28px)] font-semibold leading-tight tracking-[-0.025em] text-white" title={tr(name)}>{tr(name)}</div>
      {sub && <div className="mt-1 truncate text-[clamp(12px,1.25vh,13.5px)] text-muted">{tr(sub)}</div>}
    </div>
  );
}

// The hardware screen is now a tab of the Graphics page (App renders Graphics for it).
export { Graphics as Hardware } from "@/pages/Graphics";
