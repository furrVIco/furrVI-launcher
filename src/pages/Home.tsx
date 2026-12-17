import { useEffect, useRef, type CSSProperties } from "react";
import type { Tier } from "@/types/api";
import { useApp } from "@/stores/app";
import { PlayButton } from "@/components/launcher/GameControls";
import { CustomBuildsAction } from "@/components/launcher/CustomBuilds";
import { ArchivedButton, useArchived } from "@/components/launcher/Archive";
import { DarnerCard, DarnerPlayButton, useDarner, useDarnerInfo } from "@/components/launcher/Darner";
import { AstraCard, AstraPlayButton, useAstra, useAstraInfo } from "@/components/launcher/Astra";
import { VodkaCard, VodkaPlayButton, useVodka, useVodkaInfo, VODKA_INFO } from "@/components/launcher/Vodka";
import { KelvarokCard, KelvarokPlayButton, useKelvarok, useKelvarokInfo, KELVAROK_INFO } from "@/components/launcher/Kelvarok";
import { Wordmark } from "@/components/layout/brand";
import { useLaunchPlan } from "@/hooks";
import { NewsPanel } from "@/components/launcher/News";

import { tr } from "@/lib/i18n";
const TIER_INFO = {
  mid: {
    label: "MID",
    sub: "Performance",
    desc: "Smooth, tuned gameplay for wider hardware.",
    img: "/assets/onboarding-mid.webp",
  },
  high: {
    label: "HIGH",
    sub: "Visuals",
    desc: "Enhanced lighting and reflections for the best look.",
    img: "/assets/onboarding-high.webp",
  },
};
const DARNER_INFO = { label: "MAX", sub: "Darner", desc: "TrustNo1's Darner with DLSS, frame generation and its tuned play profile." };
const ASTRA_INFO = { label: "ASTRA", sub: "larp", desc: "The larp build with DLSS, frame generation and ray tracing." };



/**
 * A length that follows the window: `a` px in a 960x720 window, `b` px at 1448x1086, linear in between and on up to a
 * 1440px-tall window, held outside that. min(100vh, 75vw) is the height of a 4:3 window that fits, so a tall narrow
 * window keeps the small sizes instead of overflowing.
 */
function fluid(a: number, b: number) {
  const k = (b - a) / 366;
  const base = a - k * 720;
  return `clamp(${a}px, calc(min(100vh, 75vw) * ${k.toFixed(5)} + ${base.toFixed(2)}px), ${(base + k * 1440).toFixed(1)}px)`;
}

/** The page's sizes (the PlayButton and the Wordmark read the ones they need, with the small sizes as fallbacks). */
const SCALE = {
  // hero
  "--fv-eyebrow": fluid(11, 13),
  "--fv-dot": fluid(7, 8),
  "--fv-title": fluid(84, 140),
  "--fv-hero-gap": fluid(20, 26),
  "--fv-lead": fluid(15, 18),
  "--fv-lead-w": fluid(440, 540),
  "--fv-play-mt": fluid(32, 40),
  "--fv-play-h": fluid(48, 64),
  "--fv-play-disc": fluid(36, 50),
  "--fv-play-icon": fluid(16, 20),
  "--fv-play-t": fluid(15, 18),
  "--fv-hero-pb": fluid(36, 60),
  // the profile row
  "--fv-label": fluid(11, 12),
  "--fv-label-gap": fluid(10, 14),
  "--fv-card-w": fluid(250, 360),
  "--fv-card-h": fluid(116, 168),
  "--fv-card-gap": fluid(12, 16),
  "--fv-card-pad": fluid(14, 18),
  "--fv-card-r": fluid(16, 20),
  "--fv-name": fluid(20, 24),
  "--fv-desc": fluid(12.5, 14),
  "--fv-check": fluid(24, 28),
  "--fv-link": fluid(12.5, 14),
  "--fv-link-gap": fluid(8, 10),
} as CSSProperties;


export function Home() {
  const config = useApp((s) => s.config)!;
  const runtime = useApp((s) => s.runtime);
  const update = useApp((s) => s.update);
  const setBackdrop = useApp((s) => s.setBackdrop);
  // MID is no longer offered here: a MID choice saved earlier shows (and plays) HIGH
  const tier: Tier = config.selectedTier === "mid" ? "high" : config.selectedTier;
  // keeps the plan fresh for the title bar's status and PLAY
  useLaunchPlan(tier);
  const running = runtime?.running ?? false;
  const runningTier: Tier = runtime?.processes.find((p) => p.tier)?.tier ?? runtime?.launch?.tier ?? tier;
  const darner = useDarnerInfo();
  const selectDarner = useDarner((s) => s.select);
  const astra = useAstraInfo();
  const selectAstra = useAstra((s) => s.select);
  const vodka = useVodkaInfo();
  const selectVodka = useVodka((s) => s.select);
  const kelvarok = useKelvarokInfo();
  const selectKelvarok = useKelvarok((s) => s.select);
  const darnerRunning = !!runtime?.processes.some((p) => p.name.toLowerCase().startsWith("darner"));
  const larpRunning = !!runtime?.processes.some((p) => p.name.toLowerCase().startsWith("larp"));
  const vodkaRunning = !!runtime?.processes.some((p) => p.name.toLowerCase().startsWith("vodka"));
  // Kelvarok.exe or kelvaroq-engine.exe (the package spells the engine with a q)
  const kelvarokRunning = !!runtime?.processes.some((p) => p.name.toLowerCase().startsWith("kelvar"));
  const kelvarokSelected = running ? kelvarokRunning : !!kelvarok?.prefs.selected;
  const vodkaSelected = !kelvarokSelected && (running ? vodkaRunning : !!vodka?.prefs.selected);
  const astraSelected = !kelvarokSelected && !vodkaSelected && (running ? larpRunning : !!astra?.prefs.selected);
  const darnerSelected = !kelvarokSelected && !vodkaSelected && !astraSelected && (running ? darnerRunning : !!darner?.prefs.selected);
  useEffect(() => {
    if (config.selectedTier === "mid") update((c) => void (c.selectedTier = "high"));
  }, [config.selectedTier, update]);
  // a pick of ours is in flight: the effect below must not start the other one in the gap between the two writes
  const picking = useRef(false);
  // target first: while the old build is still selected the effect sees a choice, never "nothing selected"
  const pickDarner = async () => {
    picking.current = true;
    try {
      await selectDarner(true);
      await selectAstra(false);
      await selectVodka(false);
      await selectKelvarok(false);
    } finally {
      picking.current = false;
    }
  };
  const pickAstra = async () => {
    picking.current = true;
    try {
      await selectAstra(true);
      await selectDarner(false);
      await selectVodka(false);
      await selectKelvarok(false);
    } finally {
      picking.current = false;
    }
  };
  const pickVodka = async () => {
    picking.current = true;
    try {
      await selectVodka(true);
      await selectAstra(false);
      await selectDarner(false);
      await selectKelvarok(false);
    } finally {
      picking.current = false;
    }
  };
  const pickKelvarok = async () => {
    picking.current = true;
    try {
      await selectKelvarok(true);
      await selectVodka(false);
      await selectAstra(false);
      await selectDarner(false);
    } finally {
      picking.current = false;
    }
  };
  const activeTier = running ? runningTier : tier;
  // MAX is Home's build now (HIGH is no longer offered): picked only while nothing is chosen, and when the chosen
  // card is archived - never over a choice the player just made.
  const archived = useArchived();
  useEffect(() => {
    // every card read: before that, "nothing selected" means "not loaded yet"
    if (running || picking.current || !darner || !astra || !vodka || !kelvarok) return;
    const selected = darnerSelected ? "max" : astraSelected ? "astra" : vodkaSelected ? "vodka" : kelvarokSelected ? "kelvarok" : null;
    // a pick that is still on Home stays: only an archived one is replaced
    if (selected && !archived.includes(selected)) return;
    const next = (["max", "astra", "vodka", "kelvarok"] as const).find((k) => !archived.includes(k) && k !== selected) ?? null;
    if (!next) return;
    void (next === "max" ? pickDarner() : next === "astra" ? pickAstra() : next === "vodka" ? pickVodka() : pickKelvarok());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [archived, darner, astra, vodka, kelvarok, darnerSelected, astraSelected, vodkaSelected, kelvarokSelected, running]);

  useEffect(() => setBackdrop("/assets/home-hero.webp"), [setBackdrop]);

  const info = kelvarokSelected ? KELVAROK_INFO : vodkaSelected ? VODKA_INFO : astraSelected ? ASTRA_INFO : darnerSelected ? DARNER_INFO : TIER_INFO[activeTier];

  return (
    <div className="flex flex-1 flex-col" style={SCALE}>
      {/* Hero: eyebrow, the wordmark as the title, the tier line and PLAY, sitting on the art's dark left side */}
      <section className="flex flex-1 items-end justify-between gap-8 pb-[var(--fv-hero-pb)] pt-2">
      <div className="flex min-w-0 flex-col items-start">
        <Wordmark size="hero" className="-ml-1" />
        <p className="mt-[var(--fv-hero-gap)] max-w-[var(--fv-lead-w)] text-[length:var(--fv-lead)] leading-relaxed text-white/70">
          <span className="font-semibold text-white">{tr(info.label)}</span> · {tr(info.sub)}. {tr(info.desc)}
        </p>
        {kelvarokSelected && !running ? (
          <KelvarokPlayButton className="mt-[var(--fv-play-mt)]" />
        ) : vodkaSelected && !running ? (
          <VodkaPlayButton className="mt-[var(--fv-play-mt)]" />
        ) : astraSelected && !running ? (
          <AstraPlayButton className="mt-[var(--fv-play-mt)]" />
        ) : darnerSelected && !running ? (
          <DarnerPlayButton className="mt-[var(--fv-play-mt)]" />
        ) : (
          <PlayButton tier={activeTier} className="mt-[var(--fv-play-mt)]" />
        )}
      </div>
        {/* the latest release notes, on the art's right where wide windows have room */}
        <NewsPanel className="hidden min-[1180px]:flex" />
      </section>

      {/* The profile selector: the two tiers as photo cards on the art's dark foot, the two links at the right */}
      <section aria-labelledby="play-as" className="flex flex-col gap-[var(--fv-label-gap)]">
        <h2 id="play-as" className="label-micro px-0.5 text-[length:var(--fv-label)] text-white/60 [text-shadow:0_1px_10px_rgb(0_0_0/0.6)]">{tr("Play as")}</h2>
        <div className="flex items-end gap-[var(--fv-card-gap)]">
          {/* the cards share what the links leave, up to their full size */}
          <div className="flex min-w-0 flex-1 gap-[var(--fv-card-gap)]">
            {!archived.includes("max") && <DarnerCard selected={darnerSelected && !running} onSelect={() => void pickDarner()} />}
            {!archived.includes("astra") && <AstraCard selected={astraSelected && !running} onSelect={() => void pickAstra()} />}
            {!archived.includes("vodka") && <VodkaCard selected={vodkaSelected && !running} onSelect={() => void pickVodka()} />}
            {!archived.includes("kelvarok") && <KelvarokCard selected={kelvarokSelected && !running} onSelect={() => void pickKelvarok()} />}

            <CustomBuildsAction card />
          </div>
        </div>
      </section>
      <ArchivedButton />
    </div>
  );
}
