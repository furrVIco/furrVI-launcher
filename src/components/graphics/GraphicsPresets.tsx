import { useState } from "react";
import { Cpu, Download, FileJson, Gauge, Rocket, Upload } from "lucide-react";
import type { Tier } from "@/types/api";
import { useApp } from "@/stores/app";
import { Dialog } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Callout } from "@/components/ui/primitives";
import { Segmented } from "@/components/ui/controls";
import { applyGraphicsPreset, exportGraphicsPreset, parsePreset, type ParsedPreset } from "@/lib/graphicsPresets";
import { api, pickPresetFile, pickPresetSavePath } from "@/services/api";
import { tierLabel } from "@/lib/format";
import LOW from "@/presets/low-end-pc.json?raw";
import MID from "@/presets/mid-tier-pc.json?raw";
import HIGH from "@/presets/high-end-pc.json?raw";

import { tr } from "@/lib/i18n";

/** The three built-in presets go through the same checks as an imported file. */
const BUILT_IN = [
  { icon: Gauge, text: LOW },
  { icon: Cpu, text: MID },
  { icon: Rocket, text: HIGH },
].map((b) => ({ ...b, parsed: parsePreset(b.text) }));

const errText = (e: unknown) => (e instanceof Error ? e.message : String(e));

/**
 * Graphics presets: the built-in low-end / mid-tier / high-end PC presets, importing a preset file (.json) and
 * exporting the current settings as one. A preset sets the basic graphics settings and the Game and host settings
 * of MID and/or HIGH.
 */
export function GraphicsPresets({ tier }: { tier: Tier }) {
  const [open, setOpen] = useState(false);
  const [imported, setImported] = useState<ParsedPreset | null>(null);
  const [scope, setScope] = useState<"both" | "this">("both");
  const [name, setName] = useState("My FurrVI preset");
  const update = useApp((s) => s.update);
  const toast = useApp((s) => s.toast);

  const apply = (p: ParsedPreset) => {
    update((c) => applyGraphicsPreset(c, p.preset, scope === "this" ? tier : undefined));
    const which = scope === "this" ? tierLabel(tier) : (["mid", "high"] as Tier[]).filter((t) => p.preset.tiers[t]).map(tierLabel).join(" + ");
    toast({
      kind: p.warnings.length ? "warn" : "ok",
      title: tr("{0} applied", p.preset.name),
      body: p.warnings.length ? tr("{0}. Left out: {1}", which, p.warnings.join("; ")) : which,
    });
    setOpen(false);
    setImported(null);
  };

  const importFile = async () => {
    try {
      const path = await pickPresetFile();
      if (!path) return;
      setImported(parsePreset(await api.presetRead(path)));
    } catch (e) {
      toast({ kind: "error", title: tr("Preset not imported"), body: errText(e) });
    }
  };

  const exportFile = async () => {
    try {
      const n = name.trim() || "My FurrVI preset";
      const file = `${n.replace(/[^A-Za-z0-9 _-]+/g, "").trim().replace(/\s+/g, "-").toLowerCase() || "furrvi-preset"}.json`;
      const path = await pickPresetSavePath(file);
      if (!path) return;
      const config = useApp.getState().config!;
      await api.presetWrite(path, exportGraphicsPreset(config, n, scope === "this" ? [tier] : ["mid", "high"]));
      toast({ kind: "ok", title: tr("Preset exported"), body: path });
    } catch (e) {
      toast({ kind: "error", title: tr("Preset not exported"), body: errText(e) });
    }
  };

  return (
    <>
      <Button onClick={() => setOpen(true)}>
        <FileJson className="h-4 w-4" /> {tr("Presets")}
      </Button>
      <Dialog
        open={open}
        onOpenChange={(o) => {
          setOpen(o);
          if (!o) setImported(null);
        }}
        wide
        title={tr("Graphics presets")}
        description={tr("A preset sets the graphics and the Game and host settings of MID and HIGH. Presets are JSON files you can share.")}
      >
        <div className="space-y-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span className="text-sm text-soft">{tr("Apply to")}</span>
            <Segmented<"both" | "this">
              label={tr("Apply to")}
              value={scope}
              onChange={setScope}
              options={[
                { value: "both", label: tr("MID and HIGH") },
                { value: "this", label: tr("{0} only", tierLabel(tier)) },
              ]}
            />
          </div>

          <div className="grid gap-3 sm:grid-cols-3">
            {BUILT_IN.map(({ icon: Icon, parsed }) => (
              <div key={parsed.preset.name} className="flex flex-col rounded-2xl bg-white/[0.04] p-4 ring-1 ring-inset ring-white/[0.08]">
                <div className="mb-1 flex items-center gap-2 font-semibold text-strong">
                  <Icon className="h-4 w-4 text-white/60" /> {tr(parsed.preset.name)}
                </div>
                <p className="mb-3 flex-1 text-xs leading-relaxed text-muted">{tr(parsed.preset.description ?? "")}</p>
                <Button size="sm" onClick={() => apply(parsed)}>{tr("Apply")}</Button>
              </div>
            ))}
          </div>

          <div className="rounded-2xl bg-white/[0.04] p-4 ring-1 ring-inset ring-white/[0.08]">
            <div className="mb-3 flex items-center justify-between gap-3">
              <div>
                <div className="font-semibold text-strong">{tr("Import a preset")}</div>
                <div className="text-xs text-muted">{tr("A .json file exported from FurrVI, or shared by someone.")}</div>
              </div>
              <Button size="sm" onClick={() => void importFile()}>
                <Upload className="h-4 w-4" /> {tr("Import JSON…")}
              </Button>
            </div>
            {imported && (
              <div className="space-y-3">
                <div className="text-sm text-strong">
                  {imported.preset.name}
                  <span className="ml-2 text-xs text-muted">
                    {(["mid", "high"] as Tier[]).filter((t) => imported.preset.tiers[t]).map(tierLabel).join(" + ")}
                  </span>
                </div>
                {imported.preset.description && <p className="text-xs text-muted">{imported.preset.description}</p>}
                {imported.warnings.length > 0 && (
                  <Callout>
                    <div className="mb-1">{tr("These entries are left out:")}</div>
                    <ul className="list-disc space-y-0.5 pl-5 text-xs">
                      {imported.warnings.map((w) => (
                        <li key={w}>{w}</li>
                      ))}
                    </ul>
                  </Callout>
                )}
                <div className="flex justify-end gap-2">
                  <Button size="sm" variant="ghost" onClick={() => setImported(null)}>{tr("Cancel")}</Button>
                  <Button size="sm" variant="primary" onClick={() => apply(imported)}>{tr("Apply")}</Button>
                </div>
              </div>
            )}
          </div>

          <div className="rounded-2xl bg-white/[0.04] p-4 ring-1 ring-inset ring-white/[0.08]">
            <div className="mb-3">
              <div className="font-semibold text-strong">{tr("Export your settings")}</div>
              <div className="text-xs text-muted">{tr("Saves the current settings as a preset file (the \"Apply to\" choice above picks the builds).")}</div>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <input
                value={name}
                onChange={(e) => setName(e.target.value.slice(0, 80))}
                aria-label={tr("Preset name")}
                className="h-9 min-w-0 flex-1 rounded-full bg-white/[0.06] px-4 text-sm text-strong ring-1 ring-inset ring-white/[0.12] outline-none focus:ring-white/40"
              />
              <Button size="sm" onClick={() => void exportFile()}>
                <Download className="h-4 w-4" /> {tr("Export JSON…")}
              </Button>
            </div>
          </div>
        </div>
      </Dialog>
    </>
  );
}
