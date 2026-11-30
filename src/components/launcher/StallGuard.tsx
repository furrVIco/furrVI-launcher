import { useEffect, useRef, useState } from "react";
import { AlertTriangle, Power } from "lucide-react";
import type { StallReport } from "@/types/api";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";

import { tr } from "@/lib/i18n";
const AUTO_KEY = "furrvi-autoclose-stalls";
const SNOOZE_MS = 2 * 60 * 1000;

/**
 * Watches a running custom build for multi-second GPU submissions (they freeze the whole desktop)
 * and offers to close it; with "always close" ticked it closes it right away and says so.
 */
export function StallGuard() {
  const customRunning = useApp((s) => s.runtime?.processes.some((p) => p.name.toLowerCase() === "furrvi-custom.exe") ?? false);
  const toast = useApp((s) => s.toast);
  const [report, setReport] = useState<StallReport | null>(null);
  const [auto, setAuto] = useState(() => localStorage.getItem(AUTO_KEY) === "1");
  const [busy, setBusy] = useState(false);
  const snoozedUntil = useRef(0);

  const close = async (why: string) => {
    setBusy(true);
    try {
      await api.closeGame(true);
      toast({ kind: "warn", title: tr("Closed the custom build"), body: why });
      setReport(null);
    } catch (e) {
      toast({ kind: "error", title: tr("Could not close the game"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setBusy(false);
      void useApp.getState().refreshRuntime();
    }
  };

  useEffect(() => {
    if (!customRunning) {
      setReport(null);
      return;
    }
    const tick = async () => {
      if (Date.now() < snoozedUntil.current) return;
      const r = await api.customStallStatus().catch(() => null);
      if (!r?.stalled) return;
      if (localStorage.getItem(AUTO_KEY) === "1") {
        void close(`The GPU took up to ${(r.worstMs / 1000).toFixed(1)} s per submission (${r.count} times in 30 s), which freezes the PC.`);
      } else {
        setReport(r);
      }
    };
    const t = setInterval(() => void tick(), 3000);
    return () => clearInterval(t);
  }, [customRunning]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <Dialog
      open={!!report}
      onOpenChange={(o) => {
        if (!o) {
          snoozedUntil.current = Date.now() + SNOOZE_MS;
          setReport(null);
        }
      }}
      title={tr("The custom build is freezing your PC")}
      footer={
        <>
          <Button
            variant="ghost"
            onClick={() => {
              snoozedUntil.current = Date.now() + SNOOZE_MS;
              setReport(null);
            }}
          >{tr("Keep it running")}</Button>
          <Button variant="danger" loading={busy} onClick={() => void close("Closed at your request after GPU stalls.")}>
            <Power className="h-4 w-4" />{" "}{tr("Close the game")}</Button>
        </>
      }
    >
      {report && (
        <div className="space-y-3 text-sm text-soft">
          <div className="flex gap-2 rounded-2xl bg-bad/[0.06] p-3.5 ring-1 ring-inset ring-bad/20">
            <AlertTriangle className="h-4 w-4 shrink-0 text-bad" />
            <span>{tr("Its GPU work took up to")}{" "}<b className="text-strong">{tr("{0} s", (report.worstMs / 1000).toFixed(1))}</b>{" "}{tr("per submission, {0} times in the last 30 seconds. While the GPU is that busy Windows cannot redraw the desktop, so everything stutters or freezes. Builds without the MID/HIGH stall fixes (such as plain upstream VIctory) do this while the world loads.", tr(report.count))}</span>
          </div>
          <label className="flex cursor-pointer items-center gap-2 text-xs">
            <input
              type="checkbox"
              checked={auto}
              onChange={(e) => {
                setAuto(e.target.checked);
                localStorage.setItem(AUTO_KEY, e.target.checked ? "1" : "0");
              }}
              className="accent-brand"
            />{tr("Always close a custom build automatically when this happens")}</label>
          <p className="text-2xs text-muted">{tr("Closing ends the game without saving. Keep it running hides this for 2 minutes.")}</p>
        </div>
      )}
    </Dialog>
  );
}
