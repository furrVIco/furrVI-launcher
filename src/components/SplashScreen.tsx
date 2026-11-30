import type { CSSProperties, ReactNode } from "react";
import { rememberedTheme, themedArt } from "@/lib/themes";
import { AnimatePresence, motion, useReducedMotionConfig } from "framer-motion";
import { Wordmark } from "@/components/layout/brand";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
export type SplashStepState = "pending" | "running" | "ok" | "warn" | "fail";
export interface SplashStep {
  label: string;
  state: SplashStepState;
  detail?: string;
}

type SplashScreenProps = {
  /** The boot steps, live: each one's state and what it found. */
  steps: SplashStep[];
  fatalMessage?: string | null;
  /** Shown under the fatal message (Retry). */
  action?: ReactNode;
};

/** The loading box, centred in the window. App.tsx grows the next phase out of this rectangle. */
export const LOADING_BOX = { width: 400, height: 250, radius: 24 } as const;
/** The fatal case widens the box a little for the message and the buttons (its height follows the content). */
const FATAL_WIDTH = 440;
/** the picture in the box: the Launch art */
const BOX_ART = "/assets/home-hero.webp";

const EASE_OUT = [0.22, 1, 0.36, 1] as const;
const FINISHED: SplashStepState[] = ["ok", "warn", "fail"];
const noDrag = { WebkitAppRegion: "no-drag" } as CSSProperties;

// Dark glass, all but opaque: the window around the box is see-through, and nothing would blur the desktop behind it.
const BOX_FILL = [
  "radial-gradient(120% 85% at 50% 0%, color-mix(in srgb, var(--accent) 16%, transparent), transparent 62%)",
  "linear-gradient(180deg, color-mix(in srgb, var(--surface-1) 97%, transparent), color-mix(in srgb, var(--surface-0) 98%, transparent))",
].join(", ");

/**
 * The loading screen: a small box alone in the (see-through) window, with the wordmark, one progress line filled by
 * the share of boot steps finished, and the current step in a muted line. If start-up fails, the box widens a little
 * for the message and the buttons.
 */
export default function SplashScreen({ steps, fatalMessage = null, action }: SplashScreenProps) {
  const still = !!useReducedMotionConfig();
  const total = steps.length;
  const finished = steps.filter((s) => FINISHED.includes(s.state)).length;
  const fatal = !!fatalMessage;
  const current = steps.find((s) => s.state === "running") ?? steps.find((s) => s.state === "pending");
  const status = fatal ? (steps.find((s) => s.state === "fail")?.detail ?? tr("Couldn't start")) : current ? `${current.label}…` : tr("Ready");

  return (
    <main className="grid h-full w-full place-items-center" aria-label={tr("FurrVI is loading")}>
      {/* The app mounts the splash under AnimatePresence initial={false}, which would skip this entrance; the nested
          presence lets it run. */}
      <AnimatePresence>
        <motion.section
          key="box"
          // the box drags the window; its content lets the press through to it
          data-tauri-drag-region
          className="glass drag-region relative flex flex-col overflow-hidden p-7"
          style={{ minHeight: LOADING_BOX.height, borderRadius: LOADING_BOX.radius, background: BOX_FILL }}
          initial={still ? false : { opacity: 0, scale: 0.94, width: LOADING_BOX.width }}
          animate={{ opacity: 1, scale: 1, width: fatal ? FATAL_WIDTH : LOADING_BOX.width }}
          transition={{ duration: still ? 0 : 0.45, ease: EASE_OUT }}
        >
          {/* the Launch art behind the mark (the fox and the wolf), shaded so the mark and the progress read over it */}
          <img
            src={themedArt(rememberedTheme(), BOX_ART)}
            alt=""
            draggable={false}
            className="theme-art pointer-events-none absolute inset-0 h-full w-full select-none object-cover object-[70%_22%]"
          />
          <span
            aria-hidden
            className="pointer-events-none absolute inset-0"
            style={{
              background:
                "linear-gradient(180deg, rgb(var(--shade) / 0.3) 0%, rgb(var(--shade) / 0.2) 38%, rgb(var(--shade) / 0.88) 82%, rgb(var(--shade) / 0.95) 100%)",
            }}
          />

          <div className="pointer-events-none relative flex min-h-24 flex-1 items-center justify-center pb-3 [filter:drop-shadow(0_2px_12px_rgb(0_0_0/0.55))]">
            <Wordmark size="lg" />
          </div>

          <div className="pointer-events-none relative">
            <div
              className="h-[2px] overflow-hidden rounded-full bg-white/[0.08]"
              role="progressbar"
              aria-label={tr("Startup progress")}
              aria-valuemin={0}
              aria-valuemax={total}
              aria-valuenow={finished}
            >
              <motion.div
                className={cn("h-full rounded-full", fatal ? "bg-bad" : "fv-gradient")}
                initial={false}
                animate={{ width: `${total ? (finished / total) * 100 : 0}%` }}
                transition={{ duration: still ? 0 : 0.5, ease: EASE_OUT }}
              />
            </div>
            <p
              className={cn("mt-3 text-[12px] leading-4 text-muted", fatal ? "line-clamp-2" : "truncate")}
              role="status"
              aria-live="polite"
            >
              {tr(status)}
            </p>
          </div>

          <AnimatePresence initial={false}>
            {fatal && (
              <motion.div
                key="fatal"
                className="relative overflow-hidden"
                initial={still ? false : { height: 0, opacity: 0 }}
                animate={{ height: "auto", opacity: 1 }}
                exit={still ? { opacity: 0, transition: { duration: 0 } } : { height: 0, opacity: 0 }}
                transition={{ duration: 0.35, ease: EASE_OUT }}
              >
                <p className="pt-5 text-[14px] font-medium leading-snug text-white">{tr(fatalMessage)}</p>
                <div className="mt-4 flex items-center justify-end gap-2" style={noDrag}>
                  {tr(action)}
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </motion.section>
      </AnimatePresence>
    </main>
  );
}
