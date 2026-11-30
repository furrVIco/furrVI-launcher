import { useEffect, useRef, useState } from "react";
import { api, windowAction } from "@/services/api";
import { useApp, type Screen } from "@/stores/app";
import SplashScreen, { type SplashStep as Step, type SplashStepState as StepState } from "@/components/SplashScreen";
import { Button } from "@/components/ui/button";
import { DEMO } from "@/lib/demo";

import { tr } from "@/lib/i18n";
const LABELS = [
  "Initializing launcher",
  "Detecting hardware",
  "Verifying game installation",
  "Checking launcher dependencies",
  "Loading FurrVI modules",
];

/** The loading box stays up at least this long, just so it registers before it grows into the launcher. */
const MIN_SPLASH_MS = 250;

function withTimeout<T>(p: Promise<T>, ms: number, what: string): Promise<T> {
  return Promise.race([p, new Promise<T>((_, rej) => setTimeout(() => rej(new Error(`${what} took longer than ${ms / 1000} s`)), ms))]);
}

/** Boot orchestration: runs the real start-up steps and shows their progress in the SplashScreen's loading box. */
export function Splash() {
  const [steps, setSteps] = useState<Step[]>(LABELS.map((label) => ({ label, state: "pending" })));
  const [fatal, setFatal] = useState<string | null>(null);
  const [done, setDone] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const ran = useRef(-1);
  const startedAt = useRef(0);
  const s = useApp.getState;

  useEffect(() => {
    if (ran.current === attempt) return;
    ran.current = attempt;
    startedAt.current = performance.now();
    const set = (i: number, state: StepState, detail?: string) =>
      setSteps((prev) => prev.map((st, j) => (j === i ? { ...st, state, detail } : st)));

    (async () => {
      setFatal(null);
      setDone(false);
      setSteps(LABELS.map((label) => ({ label, state: "pending" })));
      set(0, "running");
      let boot;
      try {
        boot = await withTimeout(api.bootstrap(), 15000, "Starting the launcher");
        s().setBoot(boot);
        set(0, boot.load.status === "recovered-from-corrupt" ? "warn" : "ok", boot.load.message ?? `Settings ${boot.load.status}`);
      } catch (e) {
        set(0, "fail", String(e instanceof Error ? e.message : e));
        setFatal("FurrVI could not start its backend.");
        return;
      }
      const pkg = boot.layout.package;
      set(2, pkg.valid ? "ok" : "warn", pkg.valid ? pkg.path : `${pkg.message} Set the game folder during setup or in Settings.`);

      // The settings are all the launcher needs to open, so it opens now. The slow scans (hardware, dependencies, the
      // game and trainer state) run side by side in the background and fill the store as they finish; every page
      // shows its own "detecting…" state until then.
      setDone(true);
      set(1, "running");
      set(3, "running");
      set(4, "running");
      void (async () => {
        try {
          const hw = await withTimeout(api.detectHardware(false), 30000, "Hardware detection");
          s().setHardware(hw);
          set(1, hw.report.errors.length ? "warn" : "ok", `${hw.report.gpu?.name ?? "No GPU detected"} · ${hw.report.cpu.name}`);
        } catch (e) {
          set(1, "warn", `Detection failed: ${e instanceof Error ? e.message : e}. Values will show as Unknown.`);
        }
      })();
      void (async () => {
        try {
          const deps = await withTimeout(api.dependencies(), 15000, "Dependency check");
          s().setDeps(deps);
          const missing = deps.filter((d) => !d.ok);
          set(3, missing.length ? "warn" : "ok", missing.length ? `Missing: ${missing.map((m) => m.label).join(", ")}` : `${deps.length} component${deps.length === 1 ? "" : "s"} found`);
        } catch (e) {
          set(3, "warn", String(e instanceof Error ? e.message : e));
        }
      })();
      void (async () => {
        try {
          await withTimeout(Promise.all([s().refreshRuntime(), s().refreshTrainer()]), 30000, "Loading modules");
          const t = s().trainer;
          set(4, "ok", t ? `Trainer ${t.state} · menu key ${t.menuKey}` : "Ready");
        } catch (e) {
          set(4, "warn", String(e instanceof Error ? e.message : e));
        }
      })();
    })();
  }, [attempt, s]);

  useEffect(() => {
    if (!done) return;
    let cancelled = false;
    // the website's preview skips the splash's minimum time
    const remaining = DEMO ? 0 : Math.max(0, MIN_SPLASH_MS - (performance.now() - startedAt.current));
    const t = setTimeout(() => {
      if (cancelled) return;
      const cfg = s().config;
      if (!cfg || (!cfg.onboardingComplete && !DEMO)) {
        s().setPhase("onboarding");
        return;
      }
      const last = cfg.app.lastScreen as Screen | null;
      if (cfg.app.startup === "last-screen" && last) useApp.setState({ screen: last });
      s().setPhase("app");
    }, remaining);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [done, s]);

  // the website's preview: no loading animation, just a dark screen for the moment the preview data takes
  if (DEMO && !fatal) return <div className="h-full bg-base" aria-busy="true" />;

  return (
    <SplashScreen
      steps={steps}
      fatalMessage={fatal}
      action={
        fatal ? (
          // the loading box has no window buttons, so it offers a way out beside Retry
          <>
            <Button variant="ghost" className="h-9 px-4 text-[13.5px]" onClick={() => windowAction("close")}>{tr("Close")}</Button>
            <Button variant="primary" className="h-9 px-5 text-[13.5px]" onClick={() => setAttempt((a) => a + 1)}>{tr("Retry")}</Button>
          </>
        ) : null
      }
    />
  );
}
