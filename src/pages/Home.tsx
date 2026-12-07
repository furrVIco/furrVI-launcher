import { useEffect, useState, type CSSProperties } from "react";
import { Check, Lock } from "lucide-react";
import type { Tier } from "@/types/api";
import { themedArt } from "@/lib/themes";
import { useApp } from "@/stores/app";
import { PlayButton } from "@/components/launcher/GameControls";
import { CustomBuildsAction } from "@/components/launcher/CustomBuilds";
import { ArchivedButton, useArchived } from "@/components/launcher/Archive";
import { DarnerCard, DarnerPlayButton, useDarner, useDarnerInfo } from "@/components/launcher/Darner";
import { AstraCard, AstraPlayButton, useAstra, useAstraInfo, usePotato } from "@/components/launcher/Astra";
import { TierCardBadge, TierCardMenu, useTierBuild } from "@/components/launcher/TierBuilds";
import { Wordmark } from "@/components/layout/brand";
import { useLaunchPlan } from "@/hooks";
import { NewsPanel } from "@/components/launcher/News";
import { cn } from "@/lib/cn";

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
const POTATO_INFO = { label: "POTATO", sub: "larp", desc: "larp tuned for RTX 30 cards: ray tracing kept, DLSS Performance, lighter textures and fewer hitches." };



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
  const caps = useApp((s) => s.hardware?.capabilities ?? null);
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
  const potato = useAstraInfo("potato");
  const selectPotato = usePotato((s) => s.select);
  const darnerRunning = !!runtime?.processes.some((p) => p.name.toLowerCase().startsWith("darner"));
  const larpRunning = !!runtime?.processes.some((p) => p.name.toLowerCase().startsWith("larp"));
  // ASTRA and POTATO both run larp.exe: the chosen card says which one is running
  const potatoSelected = running ? larpRunning && !!potato?.prefs.selected : !!potato?.prefs.selected;
  const astraSelected = !potatoSelected && (running ? larpRunning : !!astra?.prefs.selected);
  const darnerSelected = !astraSelected && !potatoSelected && (running ? darnerRunning : !!darner?.prefs.selected);
  useEffect(() => {
    if (config.selectedTier === "mid") update((c) => void (c.selectedTier = "high"));
  }, [config.selectedTier, update]);
  const select = (t: Tier) => {
    void selectDarner(false);
    void selectAstra(false);
    void selectPotato(false);
    update((c) => void (c.selectedTier = t));
  };
  const pickDarner = async () => {
    await selectAstra(false);
    await selectPotato(false);
    await selectDarner(true);
  };
  const pickAstra = async () => {
    await selectDarner(false);
    await selectPotato(false);
    await selectAstra(true);
  };
  const pickPotato = async () => {
    await selectDarner(false);
    await selectAstra(false);
    await selectPotato(true);
  };
  const activeTier = running ? runningTier : tier;
  // archiving the chosen card moves the choice to the first card still on Home
  const archived = useArchived();
  const chosen = potatoSelected ? "potato" : astraSelected ? "astra" : darnerSelected ? "max" : "high";
  useEffect(() => {
    if (running || !archived.includes(chosen)) return;
    const next = (["high", "max", "astra", "potato"] as const).find((k) => !archived.includes(k));
    if (next === "high") select("high");
    else if (next === "max") void pickDarner();
    else if (next === "astra") void pickAstra();
    else if (next === "potato") void pickPotato();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [archived, chosen, running]);

  useEffect(() => setBackdrop("/assets/home-hero.webp"), [setBackdrop]);

  const info = potatoSelected ? POTATO_INFO : astraSelected ? ASTRA_INFO : darnerSelected ? DARNER_INFO : TIER_INFO[activeTier];

  return (
    <div className="flex flex-1 flex-col" style={SCALE}>
      {/* Hero: eyebrow, the wordmark as the title, the tier line and PLAY, sitting on the art's dark left side */}
      <section className="flex flex-1 items-end justify-between gap-8 pb-[var(--fv-hero-pb)] pt-2">
      <div className="flex min-w-0 flex-col items-start">
        <Wordmark size="hero" className="-ml-1" />
        <p className="mt-[var(--fv-hero-gap)] max-w-[var(--fv-lead-w)] text-[length:var(--fv-lead)] leading-relaxed text-white/70">
          <span className="font-semibold text-white">{tr(info.label)}</span> · {tr(info.sub)}. {tr(info.desc)}
        </p>
        {potatoSelected && !running ? (
          <AstraPlayButton edition="potato" className="mt-[var(--fv-play-mt)]" />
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
            {!archived.includes("high") && <ProfileCard
              tier="high"
              selected={tier === "high" && !running && !darnerSelected && !astraSelected && !potatoSelected}
              locked={!!caps && !caps.highAllowed}
              onSelect={() => select("high")}
            />}
            {!archived.includes("max") && <DarnerCard selected={darnerSelected && !running} onSelect={() => void pickDarner()} />}
            {!archived.includes("astra") && <AstraCard selected={astraSelected && !running} onSelect={() => void pickAstra()} />}
            {!archived.includes("potato") && <AstraCard edition="potato" selected={potatoSelected && !running} onSelect={() => void pickPotato()} />}

            <CustomBuildsAction card />
          </div>
        </div>
      </section>
      <ArchivedButton />
    </div>
  );
}

/** A tier as a photo card: the art, its name and sub-label, a short description. The chosen one has a white ring. */
function ProfileCard({
  tier,
  selected,
  locked,
  onSelect,
}: {
  tier: Tier;
  selected: boolean;
  locked?: boolean;
  onSelect: () => void;
}) {
  const info = TIER_INFO[tier];
  const theme = useApp((s) => s.config?.app.theme);
  const themed = !!theme && theme !== "night";
  const [failed, setFailed] = useState(false);

  const build = useTierBuild(tier);
  const notDownloaded = !!build && !build.installed;
  return (
    <div className="group relative h-[var(--fv-card-h)] min-w-0 max-w-[var(--fv-card-w)] flex-1">
    <button
      onClick={onSelect}
      disabled={locked}
      aria-pressed={selected}
      title={locked ? tr("HIGH needs an NVIDIA RTX graphics card") : notDownloaded ? tr("Not downloaded yet: select it, then Download") : undefined}
      className={cn(
        "relative h-full w-full overflow-hidden rounded-[var(--fv-card-r)] text-left outline-none",
        "transition-shadow focus-visible:ring-2 focus-visible:ring-white",
        selected ? "ring-2 ring-white" : "ring-1 ring-white/10",
        locked ? "cursor-not-allowed" : "cursor-pointer",
        !locked && !selected && "hover:ring-white/40",
      )}
    >
      {!failed ? (
        <img
          src={themedArt(theme, info.img)}
          alt=""
          draggable={false}
          onError={() => setFailed(true)}
          // the theme tint darkens a picture; the card frames get it back so the skyline reads
          style={themed ? { filter: "var(--art-filter) brightness(1.4) saturate(1.1)" } : undefined}
          className={cn(
            "theme-art absolute inset-0 h-full w-full object-cover transition-transform duration-500",
            locked ? "opacity-60 grayscale" : notDownloaded ? "opacity-70 group-hover:scale-[1.04]" : "group-hover:scale-[1.04]",
          )}
        />
      ) : (
        <span className="absolute inset-0 bg-white/[0.04]" />
      )}
      {/* a dark side for the text: Default darkens the foot; the theme frames are shaded from the left only, so the
          picture stays bright on the right. The unchosen card is dimmed a little more. */}
      {themed ? (
        <span className="absolute inset-0 bg-gradient-to-r from-black/85 from-5% via-black/50 via-45% to-black/0" />
      ) : (
        <span className="absolute inset-0 bg-gradient-to-t from-black/95 from-15% via-black/65 via-50% to-black/0" />
      )}
      <span className={cn("absolute inset-0 bg-black transition-opacity", selected ? "opacity-0" : "opacity-25 group-hover:opacity-10")} />

      {selected && (
        <span className={cn("absolute top-[0.7em] flex size-[var(--fv-check)] items-center justify-center rounded-full bg-white text-ink", "right-[calc(0.7em+var(--fv-check)+0.4em)]")}>
          <Check className="size-[58%]" strokeWidth={3} />
        </span>
      )}
      {!locked && notDownloaded && <TierCardBadge tier={tier} className="absolute left-[var(--fv-card-pad)] top-[var(--fv-card-pad)]" />}
      {locked && (
        <span className="absolute left-[var(--fv-card-pad)] top-[var(--fv-card-pad)] inline-flex items-center gap-1 rounded-full bg-black/60 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-[0.1em] text-white/85 ring-1 ring-white/15">
          <Lock className="size-2.5" aria-hidden />{" "}{tr("RTX only")}</span>
      )}

      <span className="absolute inset-x-0 bottom-0 flex flex-col p-[var(--fv-card-pad)]">
        <span className="flex items-baseline gap-[0.6em]">
          <span className="font-display text-[length:var(--fv-name)] font-semibold leading-none tracking-[-0.02em] text-white">{tr(info.label)}</span>
          <span className="label-micro truncate text-[length:var(--fv-label)] text-white/65">{tr(info.sub)}</span>
        </span>
        <span className="mt-[0.5em] line-clamp-2 text-[length:var(--fv-desc)] leading-snug text-white/70">{tr(info.desc)}</span>
      </span>
    </button>
    <TierCardMenu tier={tier} className="absolute right-[0.7em] top-[0.7em] z-10" />
    </div>
  );
}
