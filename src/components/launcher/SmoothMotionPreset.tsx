import { useEffect, useState } from "react";
import { FileUp, ShieldCheck } from "lucide-react";
import type { NipPreview, SmoothMotionProfile } from "@/types/api";
import { api, isTauri, pickNipFile } from "@/services/api";
import { useApp } from "@/stores/app";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
const TIERS: [string, string][] = [
  ["furrvi-mid.exe", "MID"],
  ["furrvi-high.exe", "HIGH"],
  ["furrvi-custom.exe", "Custom builds"],
];

const err = (e: unknown) => String(e instanceof Error ? e.message : e);
const shortName = (path: string) => path.split(/[\\/]/).pop() ?? path;

/** Ready when the build's driver profile has Smooth Motion on, allows all APIs and has the debug bars off. */
export function SmoothMotionPreset({ nvpiFound }: { nvpiFound: boolean }) {
  const toast = useApp((s) => s.toast);
  const [profiles, setProfiles] = useState<SmoothMotionProfile[] | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api.smoothMotionStatus().then(setProfiles).catch(() => setProfiles(null));
  }, []);

  const ready = (exe: string) => {
    const p = profiles?.find((x) => x.executable.toLowerCase() === exe);
    return p?.smoothMotionEnabled === true && !!p?.dx12Allowed && !!p?.debugBarsDisabled;
  };
  const allReady = TIERS.every(([exe]) => ready(exe));

  const apply = async () => {
    setBusy(true);
    try {
      // without NVIDIA Profile Inspector the launcher writes the profiles into the driver itself
      setProfiles(nvpiFound ? await api.nvpiApplyPreset(true) : await api.smoothMotionSetUpDirect());
      toast({ kind: "ok", title: tr("Smooth Motion preset applied") });
    } catch (e) {
      toast({ kind: "error", title: tr("Preset not applied"), body: err(e) });
    } finally {
      setBusy(false);
    }
  };

  // ---- a player's own profile (.nip) -------------------------------------------------------
  const [file, setFile] = useState<string | null>(null);
  const [preview, setPreview] = useState<NipPreview | null>(null);
  // the FurrVI builds a profile made for another program goes to (empty: the file's own FurrVI profiles)
  const [targets, setTargets] = useState<string[]>([]);
  const [importing, setImporting] = useState(false);

  const read = async (path: string, to: string[]) => {
    try {
      setPreview(await api.nvpiPreviewImport(path, to.length ? to : undefined));
    } catch (e) {
      setFile(null);
      setPreview(null);
      toast({ kind: "error", title: tr("Can't use that profile"), body: err(e) });
    }
  };
  const pick = async () => {
    const path = await pickNipFile();
    if (!path) return;
    setFile(path);
    setTargets([]);
    await read(path, []);
  };
  const aim = async (exe: string) => {
    if (!file) return;
    const next = targets.includes(exe) ? targets.filter((t) => t !== exe) : [...targets, exe];
    setTargets(next);
    if (next.length) await read(file, next);
    else await read(file, []);
  };
  const close = () => {
    setFile(null);
    setPreview(null);
    setTargets([]);
  };
  const doImport = async () => {
    if (!file) return;
    setImporting(true);
    try {
      setProfiles(await api.nvpiImportProfile(file, targets.length ? targets : undefined));
      toast({ kind: "ok", title: tr("Profile applied"), body: tr("{0} is now in the driver.", shortName(file)) });
      close();
    } catch (e) {
      toast({ kind: "error", title: tr("Profile not applied"), body: err(e) });
    } finally {
      setImporting(false);
    }
  };

  // the file was made for another program and no FurrVI build is picked yet
  const needsTarget = !!preview && preview.foreign.length > 0 && targets.length === 0 && preview.profiles.length === 0;

  return (
    <>
      <div className="glass-tile mt-3 flex min-h-[56px] flex-wrap items-center gap-x-6 gap-y-2 rounded-2xl px-4 py-3">
        {TIERS.map(([exe, tier]) => (
          <div key={exe} className="flex items-center gap-2 text-[clamp(13px,1.4vh,15px)]">
            <span className="font-medium text-strong">{tr(tier)}</span>
            <span className={ready(exe) ? "text-ok" : "text-muted"}>{profiles == null ? "…" : ready(exe) ? tr("Ready") : tr("Not set up")}</span>
          </div>
        ))}
        <div className="ml-auto flex items-center gap-2">
          <Button
            size="sm"
            disabled={!nvpiFound || !isTauri}
            onClick={() => void pick()}
            title={nvpiFound ? tr("Apply your own NVIDIA Profile Inspector export (.nip) to FurrVI's builds") : tr("Locate NVIDIA Profile Inspector first")}
          >
            <FileUp className="h-3.5 w-3.5" />{" "}{tr("Import profile")}</Button>
          {profiles != null && !allReady && (
            <Button size="sm" variant="primary" disabled={busy || !isTauri} loading={busy} onClick={() => void apply()} title={nvpiFound ? tr("Runs NVIDIA Profile Inspector (asks for administrator rights)") : tr("Writes FurrVI's profiles into the NVIDIA driver (needs the launcher running as administrator)")}>
              <ShieldCheck className="h-3.5 w-3.5" />{" "}{tr("Set up")}</Button>
          )}
        </div>
      </div>

      <Dialog
        open={!!preview}
        onOpenChange={(o) => !o && close()}
        title={tr("Apply this profile?")}
        description={file ? shortName(file) : undefined}
        wide
        footer={
          <>
            <Button variant="ghost" onClick={close}>{tr("Cancel")}</Button>
            <Button variant="primary" onClick={() => void doImport()} loading={importing} disabled={!preview || preview.profiles.length === 0}>
              <ShieldCheck className="h-4 w-4" />{" "}{tr("Apply")}</Button>
          </>
        }
      >
        {preview && (
          <div className="space-y-3">
            {preview.foreign.length > 0 && (
              <div className="rounded-2xl bg-warn/[0.08] px-4 py-3 ring-1 ring-inset ring-warn/25">
                <p className="text-sm text-strong">
                  {preview.profiles.length > 0 && targets.length === 0
                    ? tr("Parts of this file are for {0}. FurrVI leaves those out and only applies its own builds' profiles.", preview.foreign.join(", "))
                    : tr("This file was made for {0}. FurrVI never changes another program's profile, but it can give these settings to its own builds:", preview.foreign.join(", "))}
                </p>
                {(preview.profiles.length === 0 || targets.length > 0) && (
                  <div className="mt-2.5 flex gap-2">
                    {TIERS.map(([exe, tier]) => (
                      <button
                        key={exe}
                        type="button"
                        aria-pressed={targets.includes(exe)}
                        onClick={() => void aim(exe)}
                        className={cn(
                          "h-8 cursor-pointer rounded-full px-3.5 text-[13px] font-medium ring-1 transition-colors",
                          targets.includes(exe) ? "bg-white text-ink ring-white" : "text-white/75 ring-white/20 hover:text-white",
                        )}
                      >
                        {tr(tier)}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            )}

            {preview.profiles.map((p) => (
              <div key={p.executable} className="glass-tile rounded-2xl px-4 py-3">
                <div className="flex items-baseline justify-between gap-3">
                  <span className="font-semibold text-strong">{tr(p.tier)}</span>
                  <span className="truncate text-xs text-muted">{tr(p.executable)}</span>
                </div>
                <ul className="mt-2 space-y-1">
                  {p.settings.map((s) => (
                    <li key={s.id} className="flex items-center justify-between gap-3 text-[13px]">
                      <span className="truncate text-soft">{s.label ?? tr("Setting 0x{0}", s.id.toString(16).toUpperCase())}</span>
                      <span className="shrink-0 font-mono text-strong">{tr(s.value)}</span>
                    </li>
                  ))}
                </ul>
              </div>
            ))}

            {needsTarget ? (
              <p className="text-xs text-muted">{tr("Pick at least one build to apply it to.")}</p>
            ) : (
              <p className="text-xs text-muted">{tr("Merged into FurrVI's own driver profile for each build; settings the file doesn't mention stay as they are. NVIDIA Profile Inspector runs once and Windows may ask for administrator rights.")}</p>
            )}
          </div>
        )}
      </Dialog>
    </>
  );
}
