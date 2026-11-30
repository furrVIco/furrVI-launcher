import { useEffect, useState } from "react";
import { AlertTriangle, ExternalLink, FolderInput, Trash2, Unlock } from "lucide-react";
import type { DlssUnlockStatus } from "@/types/api";
import { api, openExternalUrl, pickFolder } from "@/services/api";
import { useApp } from "@/stores/app";
import { Badge, Panel, PanelTitle } from "@/components/ui/primitives";
import { Button } from "@/components/ui/button";

import { tr } from "@/lib/i18n";
/** ShyVortex/dlss-unlocked (OptiScaler + dlssg_sm86): DLSS frame generation on RTX 20/30. HIGH only. */
export function DlssUnlockPanel({ frameGeneration }: { frameGeneration: boolean }) {
  const toast = useApp((s) => s.toast);
  const running = useApp((s) => s.runtime?.running ?? false);
  const gen = useApp((s) => s.hardware?.report.gpu?.rtxGeneration ?? null);
  const [st, setSt] = useState<DlssUnlockStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const err = (e: unknown) => String(e instanceof Error ? e.message : e);

  useEffect(() => {
    api.dlssUnlockStatus().then(setSt).catch(() => setSt(null));
  }, []);

  const older = gen != null && Number(gen) < 40;
  const install = async () => {
    const dir = await pickFolder("Select the extracted dlss-unlocked-standalone folder");
    if (!dir) return;
    setBusy(true);
    try {
      setSt(await api.dlssUnlockInstall(dir));
      toast({ kind: "ok", title: tr("DLSS unlock installed"), body: tr("Turn on Frame generation for HIGH, then press Insert in game for the OptiScaler overlay.") });
    } catch (e) {
      toast({ kind: "error", title: tr("Install failed"), body: err(e) });
    } finally {
      setBusy(false);
    }
  };
  const remove = async () => {
    setBusy(true);
    try {
      setSt(await api.dlssUnlockRemove());
      toast({ kind: "ok", title: tr("DLSS unlock removed"), body: tr("The host folder is back to how it was.") });
    } catch (e) {
      toast({ kind: "error", title: tr("Remove failed"), body: err(e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <Panel>
      <PanelTitle
        icon={<Unlock className="h-4 w-4" />}
        title={tr("DLSS unlock")}
        hint={tr("Frame generation on RTX 20 and 30 series (ShyVortex/dlss-unlocked)")}
        right={<Badge tone={st?.installed ? "warn" : "bad"}>{st?.installed ? tr("Installed") : tr("Not compatible yet")}</Badge>}
      />
      <div className="mb-3 flex gap-2 rounded-xl border border-bad/25 bg-bad/[0.07] p-3 text-xs text-soft">
        <AlertTriangle className="h-4 w-4 shrink-0 text-bad" />
        <span>{tr("Tested 2026-11-29 with dlss-unlocked NR-v0.9.97 on HIGH. With OptiScaler's overlay menu on, the host crashed on its first frame; FurrVI now turns the menu and overlays off on install, and HIGH then runs normally. But it gains no frame generation: HIGH's Streamline rejects DLSS-G (\"no supported adapter found\") because the HIGH host checks the first graphics adapter, which on PCs with integrated graphics is not the RTX card it renders on (crates/victory-gpu/src/streamline.rs, default_adapter) and OptiScaler never sees HIGH's DLSS calls, so its FSR frame generation cannot hook in either. Install stays off until a HIGH host build supports frame generation.")}</span>
      </div>
      <p className="text-xs leading-relaxed text-soft">{tr("OptiScaler with the")}{" "}<span className="font-mono">{tr("dlssg_sm86")}</span>{" "}{tr("unlock, placed next to the HIGH host as a proxy")}{" "}<span className="font-mono">{tr("dxgi.dll")}</span>{tr(". It lets RTX 20/30 cards use DLSS frame generation and RTX 40 cards use multi-frame generation.")}{gen != null && <>{" "}{tr("Your GPU is RTX {0} series", tr(gen))}{older ? tr(", which this is made for.") : tr("; it already has DLSS frame generation, so you only need this for multi-frame generation.")}</>}
      </p>
      {!frameGeneration && <p className="mt-2 text-xs text-warn">{tr("Turn on Frame generation above: with it off, HIGH starts the host with --no-framegen-ready.")}</p>}
      {st?.foreign && (
        <div className="mt-3 flex gap-2 rounded-xl border border-warn/25 bg-warn/[0.07] p-3 text-xs text-soft">
          <AlertTriangle className="h-4 w-4 shrink-0 text-warn" />{tr("A dxgi.dll or OptiScaler.ini that FurrVI did not install is already in the host folder. Installing backs it up first.")}</div>
      )}
      <ol className="mt-3 list-decimal space-y-1 pl-5 text-xs text-muted">
        <li>{tr("Download")}{" "}<span className="font-mono text-soft">{tr("dlss-unlocked-standalone-*.zip")}</span>{" "}{tr("from the releases page and extract it.")}</li>
        <li>{tr("Choose the extracted folder. FurrVI copies dxgi.dll, OptiScaler.ini, the nvngx DLLs and the OptiScaler folder, and records what it copied so Remove undoes exactly that.")}</li>
      </ol>
      <div className="mt-4 flex flex-wrap gap-2">
        <Button size="sm" onClick={() => void openExternalUrl(st?.releasesUrl ?? "https://github.com/ShyVortex/dlss-unlocked/releases")}>
          <ExternalLink className="h-3.5 w-3.5" />{" "}{tr("Releases page")}</Button>
        {st?.installed ? (
          <Button size="sm" variant="danger" onClick={remove} loading={busy} disabled={running}>
            <Trash2 className="h-3.5 w-3.5" />{" "}{tr("Remove")}</Button>
        ) : (
          <Button size="sm" variant="primary" onClick={install} loading={busy} disabled title={tr("Disabled: no frame generation on the current HIGH host (see above)")}>
            <FolderInput className="h-3.5 w-3.5" />{" "}{tr("Install from folder")}</Button>
        )}
      </div>
      <p className="mt-3 text-2xs text-muted">{tr("Third-party DLLs, single-player only, untested with these builds: if HIGH misbehaves, remove it here. Target:")}{" "}<span className="selectable font-mono">{st?.hostDir ?? "…"}</span>
      </p>
    </Panel>
  );
}
