// A mod as a big photo card in the Mods row, after the Launch page's "Play as" cards: art, the name in capitals with a
// short kind, a line of description and a status pill. A picked card has a white ring and a white check disc; the
// current card (the one the panel under the row describes) is lit, the others are dimmed. The row (ModCarousel) owns
// clicks and keys; the card is an option of its listbox.
import { useState, type CSSProperties, type HTMLAttributes, type ReactNode, type Ref } from "react";
import { Check } from "lucide-react";
import { modArt, type CardInfo } from "@/lib/mods";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
/**
 * A length that follows the window like the Launch page's: `a` px in a 960x720 window, `b` px at 1448x1086, linear in
 * between and on up to a 1440px-tall window. min(100vh, 75vw) keeps a tall narrow window on the small sizes.
 */
export function fluid(a: number, b: number) {
  const k = (b - a) / 366;
  const base = a - k * 720;
  return `clamp(${a}px, calc(min(100vh, 75vw) * ${k.toFixed(5)} + ${base.toFixed(2)}px), ${(base + k * 1440).toFixed(1)}px)`;
}

/** the row's sizes (a card's width follows the row's own width, in ModCarousel.css); set them on an ancestor */
export const MOD_CARD_SCALE = {
  "--mc-h": fluid(200, 300),
  "--mc-gap": fluid(12, 16),
  "--mc-pad": fluid(16, 22),
  "--mc-r": fluid(16, 20),
  "--mc-name": fluid(19, 26),
  "--mc-kind": fluid(10.5, 11.5),
  "--mc-desc": fluid(12.5, 14.5),
  "--mc-note": fluid(11.5, 12.5),
  "--mc-check": fluid(24, 30),
  "--mc-pill": fluid(10, 11),
  "--mc-arrow": fluid(32, 38),
  "--mc-thumb": fluid(44, 56),
} as CSSProperties;

export type PillTone = "ok" | "warn" | "bad" | "soon" | "checking";

const DOT: Record<PillTone, string> = {
  ok: "bg-ok",
  warn: "bg-warn",
  bad: "bg-bad",
  soon: "bg-white/40",
  checking: "animate-pulse-soft bg-white/40",
};

/** the status, as a small dark pill that reads over any art (like Launch's "RTX only") */
export function StatusPill({ tone, children }: { tone: PillTone; children: ReactNode }) {
  return (
    <span className="inline-flex items-center gap-[0.55em] whitespace-nowrap rounded-full bg-black/55 px-[0.8em] py-[0.35em] text-[length:var(--mc-pill)] font-semibold uppercase leading-none tracking-[0.1em] text-white/85 ring-1 ring-white/15 backdrop-blur-md">
      <span className={cn("size-[0.6em] shrink-0 rounded-full", DOT[tone])} aria-hidden />
      {tr(children)}
    </span>
  );
}

/** the mod's gradient: two dark tones and a soft light from the top right */
const gradient = ({ tones: [from, to, light] }: CardInfo) =>
  `radial-gradient(90% 85% at 88% 8%, rgb(${light} / 0.32), transparent 62%), linear-gradient(150deg, ${from} 0%, ${to} 78%)`;

type ArtState = "loading" | "ok" | "failed";

/** The card's picture: /assets/mods/<id>.webp once it loads, over the mod's gradient (kept if it fails). */
function ModArt({ mod, img, setImg }: { mod: CardInfo; img: ArtState; setImg: (s: ArtState) => void }) {
  const zoom = "transition-transform duration-500 group-hover:scale-[1.04]";

  return (
    <>
      <span className={cn("mod-tone absolute inset-0", zoom)} style={{ background: gradient(mod) }} />
      {mod.art && <span className={cn("absolute inset-0", zoom)}>{mod.art}</span>}
      {!mod.art && img !== "failed" && (
        <img
          src={modArt(mod.id)}
          alt=""
          draggable={false}
          onLoad={() => setImg("ok")}
          onError={() => setImg("failed")}
          className={cn("mod-art absolute inset-0 h-full w-full object-cover", zoom, img === "ok" ? "opacity-100" : "opacity-0")}
        />
      )}
    </>
  );
}

/** a small square of the mod's art and icon, for the panel under the row */
export function ModThumb({ mod }: { mod: CardInfo }) {
  const Icon = mod.icon;
  return (
    <span
      aria-hidden
      className="relative flex size-[var(--mc-thumb)] shrink-0 items-center justify-center overflow-hidden rounded-[30%] text-white ring-1 ring-inset ring-white/15"
    >
      <span className="mod-tone absolute inset-0" style={{ background: gradient(mod) }} />
      {mod.art ? <span className="absolute inset-0">{mod.art}</span> : <Icon className="relative size-[46%]" strokeWidth={1.75} />}
    </span>
  );
}

export function ModCard({
  mod,
  selected,
  current,
  status,
  note,
  ref,
  className,
  ...rest
}: {
  mod: CardInfo;
  selected: boolean;
  /** the card the panel under the row describes */
  current: boolean;
  status: ReactNode;
  /** a small line under the description (the locked card's reason) */
  note?: ReactNode;
  ref?: Ref<HTMLDivElement>;
} & Omit<HTMLAttributes<HTMLDivElement>, "role">) {
  const id = `mod-${mod.id}`;
  const [img, setImg] = useState<ArtState>(mod.art ? "ok" : "loading");
  const Icon = mod.icon;

  return (
    <div
      {...rest}
      ref={ref}
      id={id}
      role="option"
      aria-selected={selected}
      aria-labelledby={`${id}-name`}
      aria-describedby={`${id}-status ${id}-desc${note ? ` ${id}-note` : ""}`}
      className={cn(
        "mods-card group relative h-[var(--mc-h)] shrink-0 cursor-pointer snap-start overflow-hidden rounded-[var(--mc-r)] text-left",
        "transition-shadow",
        selected ? "ring-2 ring-white" : "ring-1 ring-white/10 hover:ring-white/40",
        className,
      )}
    >
      <ModArt mod={mod} img={img} setImg={setImg} />
      {/* a dark foot for the text; a card other than the current one is dimmed */}
      <span className="absolute inset-0 bg-gradient-to-t from-black/95 from-20% via-black/60 via-55% to-black/0" />
      <span className={cn("absolute inset-0 bg-black transition-opacity duration-300", current ? "opacity-0" : "opacity-40 group-hover:opacity-20")} />

      <span className="absolute inset-x-0 top-0 flex items-start justify-between gap-2 p-[var(--mc-pad)]">
        <span id={`${id}-status`}>{tr(status)}</span>
        {/* the mark: a white disc with a check on the card whose details are open */}
        <span
          aria-hidden
          className={cn(
            "flex size-[var(--mc-check)] shrink-0 items-center justify-center rounded-full transition-colors",
            // only the card whose details are open shows its mark; the others keep the space empty
            selected ? "bg-white text-ink" : "invisible",
          )}
        >
          {selected && <Check className="size-[58%]" strokeWidth={3} />}
        </span>
      </span>

      <span className="absolute inset-x-0 bottom-0 flex flex-col p-[var(--mc-pad)]">
        {/* until the mod has its own picture, its icon sits above the name in a small glass circle */}
        {img !== "ok" && (
          <span
            aria-hidden
            className="mb-[0.9em] flex size-[var(--mc-thumb)] items-center justify-center rounded-full bg-white/[0.08] text-white ring-1 ring-inset ring-white/15 backdrop-blur-md"
          >
            <Icon className="size-[44%]" strokeWidth={1.75} />
          </span>
        )}
        <span className="flex min-w-0 items-baseline gap-[0.7em]">
          <span id={`${id}-name`} className="truncate font-display text-[length:var(--mc-name)] font-semibold uppercase leading-none tracking-[-0.015em] text-white">
            {tr(mod.name)}
          </span>
          <span className="label-micro shrink-0 text-[length:var(--mc-kind)] text-white/60">{tr(mod.kind)}</span>
        </span>
        {/* always two lines tall, so every card's name sits at the same height */}
        <span id={`${id}-desc`} className="mt-[0.6em] line-clamp-2 min-h-[2.75em] text-[length:var(--mc-desc)] leading-snug text-white/70">
          {tr(mod.description)}
        </span>
        {/* read out, not shown: the panel under the row explains it, and a third line would lift this card's name */}
        {note && (
          <span id={`${id}-note`} className="sr-only">
            {tr(note)}
          </span>
        )}
      </span>
    </div>
  );
}
