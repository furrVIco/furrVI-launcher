import { useState, type MouseEvent } from "react";
import { Check, Clock, Download, Loader2, Lock, Star, X } from "lucide-react";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";
import type { MarketItem } from "@/lib/marketplace";
import { REAL_INSTALLS, useMarket, useUnlocked } from "@/stores/marketplace";

/**
 * An item's cover: its picture when it has one, otherwise a drawn poster in its colours (a glow, a striped sun on the
 * horizon, a neon floor and the model's name in big outlined letters). Sizes follow the cover's own width.
 */
/**
 * `wide`: a banner (the featured row, an item's page), so the sun and the name are scaled down to fit its height; a
 * banner already crops the shot a lot, so it zooms in half as far. `center`: where across the cover the item sits
 * (the featured row puts it right of its text).
 */
export function Cover({ item, className, still, wide, center }: { item: MarketItem; className?: string; still?: boolean; wide?: boolean; center?: number }) {
  const [a, b] = item.colors;
  const shot = item.images?.[0];
  if (shot) {
    const zoom = item.zoom ? (wide ? 1 + (item.zoom - 1) / 2 : item.zoom) : 1;
    return <FramedImage src={shot} focus={item.focus} zoom={zoom} center={center} className={className} />;
  }
  const size = Math.min(30, 132 / Math.max(item.monogram.length, 3)) * (wide ? 0.55 : 1);
  const sun = wide ? 20 : 40;
  return (
    <div className={cn("@container relative isolate h-full w-full overflow-hidden bg-[#05060a]", className)} aria-hidden>
      <div
        className="absolute inset-0"
        style={{
          background: `radial-gradient(70% 90% at 70% 12%, color-mix(in srgb, ${a} 60%, transparent), transparent 64%), radial-gradient(55% 60% at 4% 108%, color-mix(in srgb, ${b} 30%, transparent), transparent 70%), linear-gradient(172deg, color-mix(in srgb, ${a} 26%, #07080d), #05060a 78%)`,
        }}
      />
      {/* the striped sun sitting on the horizon */}
      <div
        className="absolute left-[70%] top-[50%] -translate-x-1/2 -translate-y-[96%] rounded-full opacity-75"
        style={{
          width: `${sun}cqw`,
          height: `${sun}cqw`,
          background: `linear-gradient(180deg, ${b}, ${a} 70%)`,
          maskImage: "linear-gradient(180deg, #000 0 52%, transparent 52% 57%, #000 57% 66%, transparent 66% 70%, #000 70% 78%, transparent 78% 81%, #000 81% 88%, transparent 88%)",
          filter: `drop-shadow(0 0 4cqw color-mix(in srgb, ${a} 70%, transparent))`,
        }}
      />
      {/* the horizon and the neon floor running into it */}
      <div className="absolute inset-x-0 top-[50%] h-px" style={{ background: `linear-gradient(90deg, transparent, ${b} 50%, transparent)`, boxShadow: `0 0 2cqw ${b}` }} />
      <div
        className={cn("absolute inset-x-[-40%] bottom-0 top-[50%] origin-top", !still && "market-floor")}
        style={{
          backgroundImage: `linear-gradient(color-mix(in srgb, ${b} 55%, transparent) 1px, transparent 1px), linear-gradient(90deg, color-mix(in srgb, ${b} 45%, transparent) 1px, transparent 1px)`,
          backgroundSize: wide ? "3.5cqw 3.5cqw" : "6cqw 6cqw",
          transform: "perspective(30cqw) rotateX(58deg)",
          maskImage: "linear-gradient(180deg, transparent, #000 45%)",
        }}
      />
      {/* the name: an outline, filled toward the bottom */}
      <span
        className="absolute bottom-[7%] right-[4%] select-none whitespace-nowrap font-black italic leading-none tracking-[-0.05em] text-transparent"
        style={{ fontSize: `${size}cqw`, WebkitTextStroke: "1px rgb(255 255 255 / 0.4)" }}
      >
        {item.monogram}
      </span>
      <span
        className="absolute bottom-[7%] right-[4%] select-none whitespace-nowrap font-black italic leading-none tracking-[-0.05em] text-transparent"
        style={{
          fontSize: `${size}cqw`,
          backgroundImage: `linear-gradient(180deg, #fff, ${b})`,
          WebkitBackgroundClip: "text",
          backgroundClip: "text",
          maskImage: "linear-gradient(180deg, transparent 30%, #000 85%)",
          filter: `drop-shadow(0 0 2cqw color-mix(in srgb, ${b} 60%, transparent))`,
        }}
      >
        {item.monogram}
      </span>
    </div>
  );
}

function parseFocus(focus?: string): [number, number] {
  const m = focus?.match(/(-?[\d.]+)%\s+(-?[\d.]+)%/);
  const f = (v: string) => Math.min(1, Math.max(0, Number(v) / 100));
  return m ? [f(m[1]), f(m[2])] : [0.5, 0.5];
}

/**
 * A picture filling its box, zoomed in and moved so its `focus` point (the car) sits in the middle, or at `center`
 * across, as far as the picture's edges allow (it never shows past them). Sized against the box with container units,
 * so it follows the box at any size.
 */
export function FramedImage({ src, focus, zoom = 1, center = 0.5, className }: { src: string; focus?: string; zoom?: number; center?: number; className?: string }) {
  const [ratio, setRatio] = useState(16 / 9);
  const [fx, fy] = parseFocus(focus);
  const w = `(max(100cqw, 100cqh * ${ratio}) * ${zoom})`;
  const h = `(max(100cqh, 100cqw / ${ratio}) * ${zoom})`;
  return (
    <div className={cn("relative h-full w-full overflow-hidden", className)} style={{ containerType: "size" }}>
      <img
        src={src}
        alt=""
        draggable={false}
        onLoad={(e) => {
          const i = e.currentTarget;
          if (i.naturalWidth && i.naturalHeight) setRatio(i.naturalWidth / i.naturalHeight);
        }}
        className="absolute max-w-none select-none"
        style={{
          width: `calc${w}`,
          height: `calc${h}`,
          left: `clamp(100cqw - ${w}, ${center * 100}cqw - ${w} * ${fx}, 0px)`,
          top: `clamp(100cqh - ${h}, 50cqh - ${h} * ${fy}, 0px)`,
        }}
      />
    </div>
  );
}

/** The star in a cover's corner: starred items gather under Starred. */
export function StarButton({ id, className }: { id: string; className?: string }) {
  const on = useMarket((s) => s.stars.includes(id));
  const toggle = useMarket((s) => s.toggleStar);
  return (
    <button
      type="button"
      aria-pressed={on}
      aria-label={on ? tr("Unstar") : tr("Star")}
      title={on ? tr("Unstar") : tr("Star")}
      onClick={(e: MouseEvent) => (e.stopPropagation(), toggle(id))}
      className={cn(
        "grid size-9 cursor-pointer place-items-center rounded-full backdrop-blur-md transition-all active:scale-90",
        on ? "bg-amber-400/20 text-amber-300 ring-1 ring-amber-300/40" : "bg-black/40 text-white/80 ring-1 ring-white/15 hover:bg-black/60 hover:text-white",
        className,
      )}
      style={{ outline: "none" }}
    >
      <Star className={cn("size-[17px] transition-transform", on && "scale-110 fill-current")} />
    </button>
  );
}

/**
 * Install, and everything after it on the same button: the download filling it (percent and speed; hover to cancel),
 * then installing, then Installed. Locked until the account owns the item (a gift from FurrVI).
 */
export function InstallButton({ item, size = "md", className }: { item: MarketItem; size?: "sm" | "md" | "lg"; className?: string }) {
  const d = useMarket((s) => s.downloads[item.id]);
  const install = useMarket((s) => s.install);
  const cancel = useMarket((s) => s.cancel);
  const h = size === "lg" ? "h-12 text-[15px]" : size === "md" ? "h-10 text-[14px]" : "h-9 text-[13px]";
  const base = cn("group/ib relative isolate inline-flex shrink-0 items-center justify-center gap-2 overflow-hidden rounded-full px-4 font-semibold transition-colors", h, className);
  const stop = (f: () => void) => (e: MouseEvent) => (e.stopPropagation(), f());
  const ok = useUnlocked(item.id);

  if (!ok && d?.state !== "installed")
    return (
      <span
        title={tr("Locked: it unlocks when FurrVI gifts it to you")}
        className={cn(base, "cursor-default bg-white/[0.07] text-white/60 ring-1 ring-inset ring-white/12")}
        onClick={(e) => e.stopPropagation()}
      >
        <Lock className="size-4" />
        {tr("Locked")}
      </span>
    );
  if (!d && REAL_INSTALLS && !item.pack)
    return (
      <span
        title={tr("Its download isn't ready yet")}
        className={cn(base, "cursor-default bg-white/[0.07] text-white/60 ring-1 ring-inset ring-white/12")}
        onClick={(e) => e.stopPropagation()}
      >
        <Clock className="size-4" />
        {tr("Coming soon")}
      </span>
    );
  if (!d)
    return (
      <button type="button" onClick={stop(() => install(item.id))} className={cn(base, "cursor-pointer bg-white text-ink hover:bg-white/90 active:scale-[0.98]")} style={{ outline: "none" }}>
        <Download className="size-4" />
        {tr("Install")}
      </button>
    );
  if (d.state === "installed")
    return (
      <span className={cn(base, "bg-emerald-400/12 text-emerald-300 ring-1 ring-inset ring-emerald-300/30")}>
        <Check className="size-4" strokeWidth={2.6} />
        {tr("Installed")}
      </span>
    );
  const pct = Math.round(d.progress * 100);
  const downloading = d.state === "downloading";
  const canCancel = downloading && d.cancellable !== false;
  return (
    <button
      type="button"
      onClick={stop(() => canCancel && cancel(item.id))}
      aria-label={canCancel ? tr("Downloading {0}%. Click to cancel.", pct) : downloading ? tr("Downloading {0}%", pct) : tr("Installing")}
      title={canCancel ? tr("Cancel") : undefined}
      className={cn(base, "bg-white/10 text-white ring-1 ring-inset ring-white/15", canCancel && "cursor-pointer")}
      style={{ outline: "none" }}
    >
      <span className="absolute inset-y-0 left-0 -z-10 bg-[color-mix(in_srgb,var(--accent)_55%,transparent)] transition-[width] duration-200 ease-linear" style={{ width: `${pct}%` }} />
      {downloading ? (
        <>
          <span className={cn("tabular-nums", canCancel && "group-hover/ib:hidden")}>{pct}%</span>
          <span className={cn("hidden items-center gap-1.5", canCancel && "group-hover/ib:inline-flex")}>
            <X className="size-4" />
            {tr("Cancel")}
          </span>
        </>
      ) : (
        <>
          <Loader2 className="size-4 animate-spin" />
          {tr("Installing")}
        </>
      )}
    </button>
  );
}
