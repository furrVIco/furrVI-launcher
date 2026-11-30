import { useEffect, useState } from "react";
import { ChevronDown, ExternalLink, FolderSearch, Play } from "lucide-react";
import { cn } from "@/lib/cn";
import type { LosslessPrefs, LosslessStatus } from "@/types/api";
import { api, isTauri, openExternalUrl } from "@/services/api";
import { useApp } from "@/stores/app";
import { Badge } from "@/components/ui/primitives";
import { Select, Slider, Switch } from "@/components/ui/controls";
import { Button } from "@/components/ui/button";

import { tr } from "@/lib/i18n";
const STEAM_URL = "https://store.steampowered.com/app/993090/Lossless_Scaling/";

async function pickExe(): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ title: tr("Locate LosslessScaling.exe"), multiple: false, directory: false, filters: [{ name: tr("Lossless Scaling"), extensions: ["exe"] }] });
  return typeof r === "string" ? r : null;
}

/** View on Steam + Locate, for the Lossless Scaling row (until it is located; then inside Options). */
export function LosslessButtons({ inside = false }: { inside?: boolean }) {
  const toast = useApp((s) => s.toast);
  const update = useApp((s) => s.update);
  const exe = useApp((s) => s.config?.lossless.exe ?? null);
  const locate = async () => {
    const path = await pickExe();
    if (!path) return;
    try {
      await api.losslessValidate(path);
      update((c) => void (c.lossless.exe = path));
      toast({ kind: "ok", title: tr("Lossless Scaling located"), body: path });
    } catch (e) {
      toast({ kind: "error", title: tr("Not a usable Lossless Scaling"), body: String(e instanceof Error ? e.message : e) });
    }
  };
  if (exe && !inside) return null;
  return (
    <div className="flex items-center gap-3">
      <button type="button" onClick={() => void openExternalUrl(STEAM_URL)} className="inline-flex cursor-pointer items-center gap-1.5 text-[clamp(12px,1.25vh,13.5px)] font-medium text-white/70 transition-colors hover:text-white">{tr("View on Steam")}{" "}<ExternalLink className="h-3.5 w-3.5" />
      </button>
      <Button size="sm" onClick={() => void locate()}>
        <FolderSearch className="h-3.5 w-3.5" /> {exe ? tr("Relocate") : tr("Locate")}
      </Button>
    </div>
  );
}

/** Options for the FurrVI profiles Lossless Scaling gets when FurrVI starts it with the game. */
export function LosslessOptions() {
  const toast = useApp((s) => s.toast);
  const update = useApp((s) => s.update);
  const p = useApp((s) => s.config?.lossless ?? null);
  const [st, setSt] = useState<LosslessStatus | null>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    api.losslessStatus().then(setSt).catch(() => setSt(null));
  }, [p?.exe]);
  if (!p?.exe) return null;
  const set = <K extends keyof LosslessPrefs>(k: K, v: LosslessPrefs[K]) => update((c) => void (c.lossless[k] = v));
  const lsfg3 = p.frameGeneration === "LSFG3";

  return (
    <div className="glass-tile mt-3 space-y-3 rounded-2xl px-4 py-3">
      <div className="flex min-h-[32px] items-center justify-between gap-3">
        <div className="min-w-0 text-[clamp(13px,1.4vh,15px)]">
          {st ? (
            <span className={st.valid ? "font-medium text-ok" : "text-bad"}>{st.valid ? (st.running ? tr("Ready · open") : tr("Ready")) : st.message}</span>
          ) : (
            <span className="text-muted">{tr("Checking…")}</span>
          )}
        </div>
        <div className="flex items-center gap-2">
        <Button
          size="sm"
          disabled={!st?.valid}
          onClick={async () => {
            try {
              toast({ kind: "ok", title: tr("Lossless Scaling"), body: await api.losslessStart() });
              setSt(await api.losslessStatus());
            } catch (e) {
              toast({ kind: "error", title: tr("Could not start Lossless Scaling"), body: String(e instanceof Error ? e.message : e) });
            }
          }}
        >
          <Play className="h-3.5 w-3.5" />{" "}{tr("Launch now")}</Button>
        <Button variant="ghost" size="sm" className="!px-2" aria-expanded={open} title={open ? tr("Hide options") : tr("Options")} onClick={() => setOpen((o) => !o)}>
          <ChevronDown className={cn("h-4 w-4 transition-transform", open && "rotate-180")} />
        </Button>
        </div>
      </div>

      {open && (
      <>
      <div className="flex items-center justify-between gap-3">
        <div className="selectable min-w-0 truncate font-mono text-2xs text-muted" title={tr(p.exe)}>{tr(p.exe)}</div>
        <LosslessButtons inside />
      </div>
      <Row label={tr("Start with the game")} hint={tr("FurrVI opens Lossless Scaling when MID, HIGH or a custom build launches.")}>
        <Switch label={tr("Start with the game")} checked={p.startWithGame} onChange={(v) => set("startWithGame", v)} />
      </Row>
      <Row label={tr("Auto scale in game")} hint={tr("Lossless Scaling starts scaling the game window by itself after the delay.")}>
        <div className="flex items-center gap-3">
          {p.autoScale && (
            <div className="w-[170px]">
              <Slider label={tr("Auto scale delay")} min={0} max={60} step={1} value={p.autoScaleDelay} onChange={(v) => set("autoScaleDelay", v)} format={(v) => `${v} s`} />
            </div>
          )}
          <Switch label={tr("Auto scale")} checked={p.autoScale} onChange={(v) => set("autoScale", v)} />
        </div>
      </Row>
      <Row label={tr("Frame generation")}>
        <Select
          label={tr("Frame generation")}
          className="min-w-[150px]"
          value={p.frameGeneration}
          onChange={(v) => set("frameGeneration", v)}
          options={[
            { value: "LSFG3", label: tr("LSFG 3") },
            { value: "LSFG2", label: tr("LSFG 2") },
            { value: "LSFG1", label: tr("LSFG 1") },
            { value: "Off", label: tr("Off") },
          ]}
        />
      </Row>
      {lsfg3 && (
        <>
          <Row label={tr("Mode")} hint={tr("Fixed multiplies frames; Adaptive aims at a target frame rate.")}>
            <Select label={tr("LSFG mode")} className="min-w-[150px]" value={p.lsfgMode} onChange={(v) => set("lsfgMode", v)} options={[{ value: "FIXED", label: tr("Fixed") }, { value: "ADAPTIVE", label: tr("Adaptive") }]} />
          </Row>
          {p.lsfgMode === "FIXED" ? (
            <Row label={tr("Multiplier")}>
              <div className="w-[200px]">
                <Slider label={tr("Multiplier")} min={2} max={8} step={1} value={p.lsfgMultiplier} onChange={(v) => set("lsfgMultiplier", v)} format={(v) => `×${v}`} />
              </div>
            </Row>
          ) : (
            <Row label={tr("Target frame rate")}>
              <div className="w-[200px]">
                <Slider label={tr("Target")} min={30} max={240} step={5} value={p.lsfgTarget} onChange={(v) => set("lsfgTarget", v)} format={(v) => `${v}`} />
              </div>
            </Row>
          )}
          <Row label={tr("Flow scale")} hint={tr("Lower is faster; 100 is best quality at 1080p.")}>
            <div className="w-[200px]">
              <Slider label={tr("Flow scale")} min={25} max={100} step={5} value={p.flowScale} onChange={(v) => set("flowScale", v)} format={(v) => `${v}%`} />
            </div>
          </Row>
          <Row label={tr("Performance mode")}>
            <Switch label={tr("Performance mode")} checked={p.lsfgSize === "PERFORMANCE"} onChange={(v) => set("lsfgSize", v ? "PERFORMANCE" : "BALANCED")} />
          </Row>
        </>
      )}
      <Row label={tr("Scaling")} hint={tr("Off keeps the game's resolution and only generates frames.")}>
        <Select
          label={tr("Scaling type")}
          className="min-w-[150px]"
          value={p.scalingType}
          onChange={(v) => set("scalingType", v)}
          options={["Off", "LS1", "FSR", "NIS", "SGSR", "BicubicCAS", "Anime4K", "XBR", "SharpBilinear", "Integer", "Nearest"].map((v) => ({ value: v, label: v }))}
        />
      </Row>
      {p.scalingType !== "Off" && (
        <Row label={tr("Sharpness")}>
          <div className="w-[200px]">
            <Slider label={tr("Sharpness")} min={0} max={10} step={1} value={p.sharpness} onChange={(v) => set("sharpness", v)} />
          </div>
        </Row>
      )}
      <Row label={tr("Show its FPS counter")}>
        <Switch label={tr("Lossless Scaling FPS counter")} checked={p.drawFps} onChange={(v) => set("drawFps", v)} />
      </Row>
      <p className="text-[clamp(11px,1.15vh,12.5px)] text-muted">{tr("These go into")}{" "}<Badge tone="muted">{tr("FurrVI MID / HIGH / CUSTOM")}</Badge>{" "}{tr("profiles in Lossless Scaling, written when FurrVI starts it (it must be closed then; it overwrites its settings file while open). Your other profiles are left alone and the original settings are backed up.")}</p>
      </>
      )}
    </div>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: React.ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4">
      <div className="min-w-0">
        <div className="text-sm text-strong">{tr(label)}</div>
        {hint && <div className="text-2xs text-muted">{tr(hint)}</div>}
      </div>
      <div className="shrink-0">{tr(children)}</div>
    </div>
  );
}
