import { Lock } from "lucide-react";
import type { Tier } from "@/types/api";
import { cn } from "@/lib/cn";
import { useApp } from "@/stores/app";
import { themedArt } from "@/lib/themes";

import { tr } from "@/lib/i18n";
const TIERS: { id: Tier | "custom"; label: string; sub: string; img: string }[] = [
  { id: "mid", label: "MID", sub: "Performance", img: "/assets/onboarding-mid.webp" },
  { id: "high", label: "HIGH", sub: "Visuals", img: "/assets/onboarding-high.webp" },
  { id: "custom", label: "Custom", sub: "Your builds", img: "/assets/onboarding-mid.webp" },
];

/** Photo-chip tier picker. The chosen chip gets a plain white ring. */
export function TierSwitch<T extends Tier | "custom" = Tier>({ value, onChange, highLocked, withCustom }: { value: T; onChange: (t: T) => void; highLocked?: boolean; withCustom?: boolean }) {
  const theme = useApp((s) => s.config?.app.theme);
  return (
    <div role="radiogroup" aria-label={tr("Tier")} className="flex gap-2 p-0.5">
      {TIERS.filter((t) => withCustom || t.id !== "custom").map((t) => {
        const on = value === t.id;
        const isHigh = t.id === "high";
        return (
          <button
            key={t.id}
            role="radio"
            aria-checked={on}
            onClick={() => onChange(t.id as T)}
            className={cn(
              "group relative h-[clamp(56px,6.2vh,68px)] w-[clamp(128px,11vw,164px)] cursor-pointer overflow-hidden rounded-2xl text-left transition-all",
              on ? "ring-2 ring-white" : "opacity-60 ring-1 ring-white/15 hover:opacity-100",
            )}
          >
            <img src={themedArt(theme, t.img)} alt="" draggable={false} className="theme-art absolute inset-0 h-full w-full object-cover transition-transform duration-500 group-hover:scale-105" />
            <div className="absolute inset-0 bg-gradient-to-t from-black/90 via-black/40 to-black/10" />
            <div className="absolute bottom-[clamp(6px,0.8vh,9px)] left-[clamp(10px,1.1vh,13px)]">
              <div className="flex items-center gap-1 text-[clamp(16px,1.8vh,20px)] font-semibold leading-none tracking-[-0.02em] text-white">
                {tr(t.label)}
                {isHigh && highLocked && <Lock className="h-3 w-3 text-white/60" />}
              </div>
              <div className="mt-1 text-[clamp(9px,0.95vh,10.5px)] font-semibold uppercase tracking-[0.14em] text-white/65">{tr(t.sub)}</div>
            </div>
          </button>
        );
      })}
    </div>
  );
}
