// The Mods row: every mod card in one line across the page, whole cards only (as many as fit, in ModCarousel.css). It
// is a multi-select listbox. Clicking a card that isn't the current one makes it current, sliding the row only if that
// card is partly out of view; clicking the current card picks or unpicks it. The arrows (and the arrow keys, Home
// and End) move the current card; Space or Enter picks it. The current card is the only one in the tab order.
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import type { CardInfo } from "@/lib/mods";
import { cn } from "@/lib/cn";
import { ModCard } from "./ModCard";
import "./ModCarousel.css";

import { tr } from "@/lib/i18n";
export interface CarouselItem {
  mod: CardInfo;
  selected: boolean;
  status: ReactNode;
  note?: ReactNode;
}

const ARROW =
  "glass flex size-[var(--mc-arrow)] cursor-pointer items-center justify-center rounded-full text-white transition-[opacity,background-color] " +
  "hover:bg-white/[0.12] disabled:cursor-default disabled:opacity-35 disabled:hover:bg-[var(--glass-fill)]";

/** the row's padding around the cards (p-[6px]), so their rings aren't clipped */
const PAD = 6;

function reducedMotion() {
  return document.documentElement.dataset.reduceMotion === "true" || matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function ModCarousel({
  items,
  current,
  onCurrentChange,
  onToggle,
  heading,
  labelId,
}: {
  items: CarouselItem[];
  current: number;
  onCurrentChange: (i: number) => void;
  /** pick or unpick a card (the page ignores the always-on trainer) */
  onToggle: (i: number) => void;
  /** the row's label and count, at the left above it */
  heading: ReactNode;
  /** the id of the element in `heading` that names the row */
  labelId: string;
}) {
  const row = useRef<HTMLDivElement>(null);
  // the arrows only show when the cards don't all fit
  const [overflow, setOverflow] = useState(false);
  useEffect(() => {
    const el = row.current;
    if (!el) return;
    const check = () => setOverflow(el.scrollWidth > el.clientWidth + 1);
    const ro = new ResizeObserver(check);
    ro.observe(el);
    check();
    return () => ro.disconnect();
  }, [items.length]);
  const cards = useRef<(HTMLDivElement | null)[]>([]);

  /** make card i current, slide the row just enough to show it whole, and focus it when the keyboard moved there */
  const go = (i: number, focus: boolean) => {
    const n = Math.max(0, Math.min(items.length - 1, i));
    onCurrentChange(n);
    const r = row.current;
    const card = cards.current[n];
    if (r && card) {
      // the card's offsetLeft includes the row's padding; these scroll positions put it first or last in view
      const asFirst = card.offsetLeft - PAD;
      const asLast = card.offsetLeft + card.offsetWidth + PAD - r.clientWidth;
      const to = r.scrollLeft > asFirst ? asFirst : r.scrollLeft < asLast ? asLast : null;
      if (to !== null) r.scrollTo({ left: to, behavior: reducedMotion() ? "auto" : "smooth" });
    }
    if (focus) card?.focus({ preventScroll: true });
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    switch (e.key) {
      case "ArrowRight":
      case "ArrowDown":
        go(current + 1, true);
        break;
      case "ArrowLeft":
      case "ArrowUp":
        go(current - 1, true);
        break;
      case "Home":
        go(0, true);
        break;
      case "End":
        go(items.length - 1, true);
        break;
      case " ":
      case "Enter":
        onToggle(current);
        break;
      default:
        return;
    }
    e.preventDefault();
  };

  return (
    <div className="flex flex-col gap-[clamp(8px,1.1vh,12px)]">
      {!overflow && heading}
      {overflow && <div className="flex items-center justify-between gap-4 px-0.5">
        <div className="min-w-0 [text-shadow:0_1px_10px_rgb(0_0_0/0.6)]">{tr(heading)}</div>
        <div className="flex shrink-0 items-center gap-2">
          <button type="button" className={ARROW} aria-label={tr("Previous mod")} aria-controls="mods-row" disabled={current === 0} onClick={() => go(current - 1, false)}>
            <ChevronLeft className="size-[48%]" aria-hidden />
          </button>
          <button
            type="button"
            className={ARROW}
            aria-label={tr("Next mod")}
            aria-controls="mods-row"
            disabled={current === items.length - 1}
            onClick={() => go(current + 1, false)}
          >
            <ChevronRight className="size-[48%]" aria-hidden />
          </button>
        </div>
      </div>}

      {/* the row keeps 6px around the cards for their rings; the outer box takes that back, so the cards line up with
          the page's edges */}
      <div className="mods-reach -mx-[6px] -my-[6px]">
        <div
          ref={row}
          id="mods-row"
          role="listbox"
          aria-multiselectable="true"
          aria-orientation="horizontal"
          aria-labelledby={labelId}
          onKeyDown={onKeyDown}
          className="mods-row relative flex snap-x snap-mandatory scroll-px-[6px] gap-[var(--mc-gap)] overflow-x-auto overflow-y-hidden p-[6px]"
        >
          {items.map((it, i) => (
            <ModCard
              key={it.mod.id}
              ref={(el) => {
                cards.current[i] = el;
              }}
              mod={it.mod}
              selected={it.selected}
              current={i === current}
              status={it.status}
              note={tr(it.note)}
              tabIndex={i === current ? 0 : -1}
              className={cn(i === current && "z-[1]")}
              // keep the browser from jumping the row on focus; go() slides it smoothly instead
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                if (i === current) onToggle(i);
                else go(i, false);
                cards.current[i]?.focus({ preventScroll: true });
              }}
            />
          ))}
        </div>
      </div>
    </div>
  );
}
