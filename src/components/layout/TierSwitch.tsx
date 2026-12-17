import { Lock } from "lucide-react";
import type { Tier } from "@/types/api";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";

export type BuildPick = Tier | "custom" | "max" | "astra" | "potato" | "vodka" | "kelvarok";

const TIERS: { id: BuildPick; label: string }[] = [
  { id: "mid", label: "MID" },
  { id: "max", label: "MAX" },
  { id: "astra", label: "ASTRA" },
  { id: "vodka", label: "VODKA" },
  { id: "kelvarok", label: "KELVAROK" },
  { id: "custom", label: "Custom" },
];

/**
 * Which build's settings: a plain segmented control (names only), quieter than the page tabs beside it so the two
 * rows don't compete. `withBuilds`: MAX and ASTRA too (the Graphics tab); `noMid`: MID is left out (it is no longer
 * offered on Launch).
 */
export function TierSwitch<T extends BuildPick = Tier>({
  value,
  onChange,
  highLocked,
  withCustom,
  withBuilds,
  noMid,
}: {
  value: T;
  onChange: (t: T) => void;
  highLocked?: boolean;
  withCustom?: boolean;
  withBuilds?: boolean;
  noMid?: boolean;
}) {
  const shown = TIERS.filter((t) => (withCustom || t.id !== "custom") && (withBuilds || (t.id !== "max" && t.id !== "astra" && t.id !== "vodka" && t.id !== "kelvarok"))
 && !(noMid && t.id === "mid"));
  if (!shown.length) return null;
  return (
    <div role="radiogroup" aria-label={tr("Build")} className="flex gap-0.5 rounded-full bg-[rgb(var(--shade)/0.35)] p-1 ring-1 ring-inset ring-white/[0.10] backdrop-blur-xl">
      {shown.map((t) => {
        const on = value === t.id;
        return (
          <button
            key={t.id}
            type="button"
            role="radio"
            aria-checked={on}
            onClick={() => onChange(t.id as T)}
            className={cn(
              "flex h-[clamp(34px,3.8vh,42px)] cursor-pointer items-center gap-1.5 rounded-full px-[clamp(14px,1.6vh,20px)] text-[clamp(13px,1.4vh,15px)] font-semibold tracking-[0.02em] transition-colors",
              on ? "bg-white/[0.16] text-white ring-1 ring-inset ring-white/40" : "text-white/55 hover:bg-white/[0.06] hover:text-white",
            )}
          >
            {tr(t.label)}
            {t.id === "high" && highLocked && <Lock className="h-3 w-3 text-white/60" aria-label={tr("RTX only")} />}
          </button>
        );
      })}
    </div>
  );
}
