import { useEffect, useRef } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Check, Info, Loader2 } from "lucide-react";
import { useApp } from "@/stores/app";
import { api } from "@/services/api";
import { themeArt } from "@/lib/themes";
import { Wordmark } from "@/components/layout/brand";
import { Button } from "@/components/ui/button";
import { tierLabel } from "@/lib/format";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
type S = "ok" | "loading" | "unknown" | "fail";

export function LaunchOverlay() {
  const launching = useApp((s) => s.launching);
  const runtime = useApp((s) => s.runtime);
  const setLaunching = useApp((s) => s.setLaunching);
  const launch = runtime?.launch;
  const tier = launching?.tier;
  // a custom build: no tier launcher to follow, only its launch call and the game process
  const custom = launching?.custom;
  const mine =
    !custom &&
    launch &&
    tier &&
    launch.tier === tier &&
    new Date(launch.startedAt).getTime() >= (launching?.since ?? 0) - 5000;
  const tail = mine ? launch!.tail.join("\n") : "";
  const gameUp = (runtime?.processes.length ?? 0) > 0;
  const staged = /FurrVI trainer synced/i.test(tail) || gameUp;
  const failed = mine && !launch!.running && !gameUp && (launch!.exitCode ?? 0) !== 0;
  const applied = custom ? !!launching?.started : !!mine;
  // Track if the game was ever running during this launch (normal close = not an error)
  const gameWasUp = useRef(false);
  if (gameUp) gameWasUp.current = true;
  if (!launching) gameWasUp.current = false;
  const exitedQuiet = mine && !launch!.running && !gameUp && (launch!.exitCode ?? 0) === 0 && !gameWasUp.current;

  // "Pre-compile and play": the shaders come first; the rest waits for them
  const sh = launching?.shaders;
  const compiling = sh?.state === "running";
  const steps: { label: string; s: S }[] = [
    ...(sh
      ? [
          {
            label: compiling && sh.pipelines
              ? sh.pct != null
                ? tr("Warming pipelines… {0}%", sh.pct)
                : tr("Warming pipelines…")
              : compiling
              ? sh.pct != null
                ? tr("Pre-compiling shaders… {0}%", sh.pct)
                : sh.count > 0
                  ? tr("Pre-compiling shaders… {0}", sh.count.toLocaleString())
                  : tr("Pre-compiling shaders…")
              : sh.state === "done"
                ? tr("Shaders pre-compiled ({0})", sh.count.toLocaleString())
                : sh.state === "skipped"
                  ? tr("Shaders: stopped, the rest compiles while you play")
                  : tr("Shaders: not pre-compiled, they compile while you play"),
            s: (compiling ? "loading" : sh.state === "done" ? "ok" : "unknown") as S,
          },
        ]
      : []),
    { label: tr("Applying settings ({0})", custom ?? (tier ? tierLabel(tier) : "")), s: compiling ? "unknown" : applied ? "ok" : "loading" },
    {
      label: tr("Preparing mod menu"),
      s: staged ? "ok" : failed ? "fail" : applied ? "loading" : "unknown",
    },
    {
      label: gameUp ? tr("Game started") : tr("Starting game…"),
      s: gameUp ? "ok" : failed ? "fail" : staged ? "loading" : "unknown",
    },
  ];
  const done = steps.filter((x) => x.s === "ok").length;
  // while compiling, the bar follows the shaders (their step is most of the wait)
  const pct = compiling ? (sh?.pct ?? 0) : Math.round((done / steps.length) * 100);

  useEffect(() => {
    if (!launching || !gameUp) return;
    const t = setTimeout(() => setLaunching(null), 1800);
    return () => clearTimeout(t);
  }, [launching, gameUp, setLaunching]);

  // Auto-dismiss when launcher exits cleanly after the game was already running (user closed game)
  const shouldAutoDismiss = !!launching && !!mine && !launch!.running && !gameUp && (launch!.exitCode ?? 0) === 0 && gameWasUp.current;
  useEffect(() => {
    if (!shouldAutoDismiss) return;
    const t = setTimeout(() => setLaunching(null), 500);
    return () => clearTimeout(t);
  }, [shouldAutoDismiss, setLaunching]);

  const theme = useApp((s) => s.config?.app.theme);
  // Default shows the tier's character art; every other theme shows its own picture, tinted like the rest
  // (the full-screen picture, not the wide frames cut for the tier cards)
  // a custom build plays with the MID recipe, so it shows MID's art
  const tierArt = tier === "high" && !custom ? "/assets/onboarding-high.webp" : "/assets/onboarding-mid.webp";
  const bgSrc = !theme || theme === "night" ? tierArt : themeArt(theme).card;

  return (
    <AnimatePresence>
      {launching && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0, transition: { duration: 0.3 } }}
          transition={{ duration: 0.4 }}
          className="fixed inset-0 z-40 flex overflow-hidden bg-[#0b0b0c]"
          role="dialog"
          aria-label={tr("Launching the game")}
        >
          {/* Background photo */}
          <div className="absolute inset-0">
            <img
              src={bgSrc}
              alt=""
              className="theme-art backdrop-camera h-full w-full object-cover object-center"
              draggable={false}
            />
          </div>

          {/* Gradient — photo fades to dark on the right */}
          <div className="absolute inset-0 bg-gradient-to-r from-black/10 via-black/50 to-black/90" />
          <div className="absolute inset-0 bg-gradient-to-r from-transparent from-30% to-[#0b0b0c] to-70%" />

          {/* Content panel — right side */}
          <div className="relative z-10 ml-auto flex w-[48%] min-w-[500px] flex-col justify-center px-16 py-14">
            {/* Brand */}
            <Wordmark size="lg" className="self-start" />
            <div className="mt-5 h-px w-[min(220px,55vw)] bg-gradient-to-r from-white/40 to-transparent" aria-hidden />

            {/* Heading */}
            <div className="mt-10">
              <h2 className="text-[34px] font-semibold leading-[1.05] tracking-[-0.025em] text-white">
                {failed
                  ? tr("The launcher stopped")
                  : gameUp
                    ? tr("Have fun!")
                    : compiling
                      ? tr("Pre-compiling shaders…")
                      : tr("Launching the game…")}
              </h2>
              <p className="mt-3 text-sm leading-relaxed text-white/60">
                {compiling
                  ? tr("Translating every shader of the game once, so it doesn't stutter or stay black while you play. The game starts by itself when this is done.")
                  : tr("Applying settings and starting GTA VI through the {0} launcher.", <span className="font-semibold text-strong">{custom ?? (tier ? tierLabel(tier) : "")}</span>)}
              </p>
            </div>

            {/* Steps */}
            <ul className="mt-8 space-y-4">
              {steps.map((st) => (
                <li key={st.label} className="flex items-center gap-3.5">
                  <StepIcon status={st.s} />
                  <span
                    className={cn(
                      "text-sm font-medium",
                      st.s === "unknown" ? "text-muted" : st.s === "fail" ? "text-bad" : "text-strong",
                    )}
                  >
                    {tr(st.label)}
                  </span>
                </li>
              ))}
            </ul>

            {/* Progress bar */}
            <div className="mt-8 flex items-center gap-4">
              <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-white/10">
                <motion.div
                  className="fv-gradient h-full rounded-full"
                  animate={{ width: `${Math.max(6, pct)}%` }}
                  transition={{ duration: 0.5, ease: "easeOut" }}
                />
              </div>
              <span className="w-10 text-right text-sm font-semibold tabular-nums text-strong">
                {tr(pct)}%
              </span>
            </div>

            {/* Error output */}
            {(failed || exitedQuiet) && (
              <div className="mt-5 rounded-2xl bg-bad/[0.06] p-4 ring-1 ring-inset ring-bad/20 backdrop-blur-xl">
                <div className="text-sm text-bad">
                  {failed
                    ? tr("The {0} launcher exited with code {1}.", tierLabel(tier!), launch!.exitCode)
                    : tr("The launcher finished without starting the game.")}
                </div>
                <pre className="selectable mt-2 max-h-36 overflow-auto whitespace-pre-wrap break-all font-mono text-[11px] text-soft">
                  {launch!.tail.slice(-12).join("\n") || tr("(no output)")}
                </pre>
                <div className="mt-1 text-2xs text-muted">{tr("Full output: {0}", tr(launch!.captureLog))}</div>
              </div>
            )}

            {/* Hint + hide button */}
            <div className="mt-8 flex items-center justify-between gap-4">
              {!failed && !exitedQuiet ? (
                <div className="glass-tile flex items-center gap-2 rounded-full px-4 py-2.5">
                  <Info className="h-3.5 w-3.5 shrink-0 text-white/60" />
                  <span className="text-xs text-soft">{tr("Keep this window open until the game starts.")}</span>
                </div>
              ) : (
                <div />
              )}
              <div className="flex items-center gap-2">
                {compiling && tier && (
                  <Button variant="ghost" size="sm" onClick={() => void api.shaderStop(tier)}>
                    {tr("Stop and play now")}
                  </Button>
                )}
                <Button variant="secondary" size="sm" onClick={() => setLaunching(null)}>
                  {failed || exitedQuiet ? tr("Close") : tr("Hide")}
                </Button>
              </div>
            </div>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function StepIcon({ status }: { status: S }) {
  if (status === "ok") {
    return (
      <div className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-ok/[0.12] ring-1 ring-inset ring-ok/40">
        <Check className="h-3.5 w-3.5 text-ok" strokeWidth={2.5} />
      </div>
    );
  }
  if (status === "loading") {
    return (
      <div className="flex h-6 w-6 shrink-0 items-center justify-center">
        <Loader2 className="h-5 w-5 animate-spin text-white/70" />
      </div>
    );
  }
  if (status === "fail") {
    return (
      <div className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-bad/10 ring-1 ring-inset ring-bad/40">
        <span className="text-[11px] font-semibold text-bad">✕</span>
      </div>
    );
  }
  // unknown
  return (
    <div className="h-6 w-6 shrink-0 rounded-full ring-1 ring-inset ring-white/20" />
  );
}
