import { Check, Gem, Layers, Lock, MonitorPlay, Sparkles, Sun, SunDim } from "lucide-react";
import type { Tier } from "@/types/api";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
export const TIER_INFO: Record<
  Tier,
  { name: string; tagline: string; short: string; description: string; chips: { icon: typeof Sun; label: string }[]; build: string }
> = {
  mid: {
    name: "MID",
    tagline: "Performance",
    short: "Smooth, tuned gameplay for wider hardware.",
    description:
      "Frozen, hash-verified Impressed build for any D3D12 GPU with mesh shaders: the game's FSR, CCD/lane-core placement, ReBAR windows and the 16 MB card-step fix for heavy scenes.",
    chips: [
      { icon: MonitorPlay, label: "FSR Quality" },
      { icon: SunDim, label: "Ambient Constant" },
      { icon: Layers, label: "Card-step tuning" },
    ],
    build: "Frozen Impressed build · hash-pinned",
  },
  high: {
    name: "HIGH",
    tagline: "Visuals",
    short: "Enhanced lighting and reflections for the best look.",
    description:
      "TrustNo1 with DLSS through Streamline and NVIDIA scene lighting: correct nights, lamps that light, reflections and water volumetrics. RTX GPUs only.",
    chips: [
      { icon: Gem, label: "DLSS Quality" },
      { icon: Sun, label: "Scene lighting" },
      { icon: Sparkles, label: "Reflections" },
    ],
    build: "TrustNo1 · victory-fox-strong3-rt.exe",
  },
};

/**
 * A tier as a compact choice: a check disc, the name and tagline, and "Recommended" on the recommended one. Chosen is a
 * white ring and a white check disc, like the Launch page's "Play as" tiles; a locked tier shows a lock and can't be picked.
 */
export function TierCard({
  tier,
  selected,
  recommended,
  locked,
  lockedReason,
  onSelect,
  className,
}: {
  tier: Tier;
  selected: boolean;
  recommended: boolean;
  locked?: boolean;
  lockedReason?: string;
  onSelect: () => void;
  className?: string;
}) {
  const info = TIER_INFO[tier];
  return (
    <button
      type="button"
      onClick={locked ? undefined : onSelect}
      aria-pressed={selected}
      aria-disabled={locked}
      title={locked ? lockedReason : info.description}
      className={cn(
        "flex w-full min-w-0 items-center gap-[clamp(10px,0.9vw,12px)] rounded-2xl px-[clamp(12px,1.1vw,16px)] py-[clamp(10px,1.3vh,14px)] text-left transition-[background-color,box-shadow] duration-150",
        "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white",
        selected ? "bg-white/[0.08] ring-2 ring-inset ring-white" : "bg-white/[0.03] ring-1 ring-inset ring-white/10",
        locked ? "cursor-not-allowed opacity-50" : !selected && "cursor-pointer hover:bg-white/[0.06] hover:ring-white/25",
        className,
      )}
    >
      <span
        className={cn(
          "grid h-5 w-5 shrink-0 place-items-center rounded-full",
          selected ? "bg-white text-ink" : "text-white/60 ring-1 ring-inset ring-white/25",
        )}
      >
        {selected ? <Check className="h-3 w-3" strokeWidth={3} /> : locked ? <Lock className="h-2.5 w-2.5" /> : null}
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex items-baseline justify-between gap-2">
          <span className="text-[length:clamp(14px,1.5vh,16px)] font-semibold tracking-[-0.01em] text-white">{tr(info.name)}</span>
          {recommended && <span className="truncate text-[10px] font-semibold uppercase tracking-[0.08em] text-white/70">{tr("Recommended")}</span>}
          {locked && <span className="truncate text-[10px] font-semibold uppercase tracking-[0.08em] text-white/50">{tr("RTX only")}</span>}
        </span>
        <span className="mt-0.5 block truncate text-[length:clamp(12px,1.2vh,13px)] text-muted">{tr(info.tagline)}</span>
      </span>
    </button>
  );
}
