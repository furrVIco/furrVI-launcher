import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
/** The FurrVI mark (VI squircle — same asset as public/logo.svg). */
export function LogoMark({ className }: { className?: string }) {
  return <img src="/logo.svg" alt="" className={cn("theme-mark h-8 w-8", className)} draggable={false} aria-hidden />;
}

/**
 * Original lockup from the SVG asset — white Furr + lavender→purple VI.
 * (CSS bg-clip-text washed VI out to charcoal in WebView2; the SVG keeps ref colors.)
 */
export function Wordmark({ className, size = "md" }: { className?: string; size?: "sm" | "md" | "lg" | "xl" | "hero" }) {
  const h = {
    sm: "h-5",
    md: "h-[26px]",
    lg: "h-10",
    xl: "h-[46px]",
    hero: "h-[var(--fv-title,84px)]", // the Launch page title; Home scales it with the window
  }[size];
  // the bloom stays faint so the letter edges read crisp over it
  const glow =
    size === "hero"
      ? "blur-[26px] opacity-35"
      : size === "xl" || size === "lg"
        ? "blur-[14px] opacity-90"
        : "blur-[9px] opacity-80";
  // a tight contact shadow for a sharp edge, and a soft one that lifts the mark off the art
  const shadow =
    size === "hero"
      ? "drop-shadow(0 1px 0.5px rgb(0 0 0 / 0.55)) drop-shadow(0 6px 18px rgb(0 0 0 / 0.5))"
      : size === "xl" || size === "lg"
        ? "drop-shadow(0 1px 0.5px rgb(0 0 0 / 0.5)) drop-shadow(0 3px 8px rgb(0 0 0 / 0.4))"
        : "drop-shadow(0 1px 0.5px rgb(0 0 0 / 0.45))";

  return (
    <span className={cn("relative inline-block align-[-0.12em] leading-none", className)} style={{ filter: shadow }}>
      {/* Bloom under VI only (~right 38% of the mark) */}
      <span
        aria-hidden
        className={cn(
          "theme-mark pointer-events-none absolute right-[-4%] top-[5%] bottom-[-5%] w-[42%] rounded-[42%] bg-[radial-gradient(ellipse_at_48%_50%,rgb(233_213_255/0.95)_0%,rgb(192_132_252/0.55)_40%,rgb(168_85_247/0.2)_62%,transparent_78%)]",
          glow,
        )}
      />
      <img
        src="/assets/furrvi-wordmark.svg"
        alt={tr("FurrVI")}
        draggable={false}
        className={cn("theme-mark relative z-[1] w-auto select-none [backface-visibility:hidden]", h)}
      />
    </span>
  );
}

/** "FurrVI / GAME LAUNCHER" lockup used in the sidebar and onboarding headers. */
export function BrandLockup({
  size = "md",
  className,
  divider = false,
}: {
  size?: "md" | "lg" | "xl";
  className?: string;
  /** Thin neon rule + center glint under the subtitle (splash). */
  divider?: boolean;
}) {
  const mark = { md: "md" as const, lg: "lg" as const, xl: "xl" as const }[size];
  const sub = { md: "text-[8.5px] tracking-[0.32em]", lg: "text-[10px] tracking-[0.36em]", xl: "text-sm tracking-[0.45em]" }[size];
  return (
    <div className={cn("inline-flex flex-col leading-none", className)}>
      <Wordmark size={mark} />
      <span className={cn("mt-1.5 font-semibold uppercase text-white/90", sub)}>{tr("Game Launcher")}</span>
      {divider && (
        <div className="relative mx-auto mt-5 h-px w-[min(220px,55vw)]" aria-hidden>
          <div className="absolute inset-0 bg-gradient-to-r from-transparent via-violet-300/80 to-transparent" />
          <div className="absolute left-1/2 top-1/2 h-[5px] w-[5px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-white shadow-[0_0_10px_3px_rgb(233_213_255),0_0_28px_8px_rgb(168_85_247/0.85)]" />
        </div>
      )}
    </div>
  );
}

/** Night-city atmosphere: soft violet/cyan glows and a skyline silhouette with lit windows. */
export function Backdrop({ intensity = 1, skyline = false }: { intensity?: number; skyline?: boolean }) {
  return (
    <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden>
      <div
        className="absolute -left-1/4 -top-1/3 h-[80vh] w-[80vw] animate-drift rounded-full blur-3xl"
        style={{ background: "radial-gradient(closest-side, var(--backdrop-a), transparent)", opacity: intensity }}
      />
      <div
        className="absolute -bottom-1/3 -right-1/4 h-[70vh] w-[70vw] animate-drift rounded-full blur-3xl [animation-delay:-9s]"
        style={{ background: "radial-gradient(closest-side, var(--backdrop-b), transparent)", opacity: intensity }}
      />
      {skyline && <Skyline />}
      <div className="absolute inset-0 bg-[radial-gradient(ellipse_at_top,transparent_40%,rgb(0_0_0/0.55))]" />
    </div>
  );
}

// Deterministic pseudo-random so the skyline is the same on every render.
function rand(seed: number) {
  const x = Math.sin(seed * 9301 + 49297) * 233280;
  return x - Math.floor(x);
}

function Skyline() {
  const buildings = Array.from({ length: 34 }, (_, i) => {
    const w = 26 + rand(i) * 46;
    const h = 70 + rand(i + 100) * 210 + (i % 7 === 3 ? 120 : 0);
    return { w, h };
  });
  let x = 0;
  const rects: { x: number; w: number; h: number; i: number }[] = [];
  for (const [i, b] of buildings.entries()) {
    rects.push({ x, w: b.w, h: b.h, i });
    x += b.w + 3;
  }
  const width = x;
  return (
    <svg className="absolute bottom-0 left-0 h-[42%] w-full opacity-70" viewBox={`0 0 ${width} 420`} preserveAspectRatio="xMidYMax slice">
      <defs>
        <linearGradient id="sky-b" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#141029" />
          <stop offset="1" stopColor="#07070d" />
        </linearGradient>
        <linearGradient id="sky-haze" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="rgb(139 92 246 / 0)" />
          <stop offset="1" stopColor="rgb(139 92 246 / 0.18)" />
        </linearGradient>
      </defs>
      <rect x="0" y="180" width={width} height="240" fill="url(#sky-haze)" />
      {rects.map((r) => (
        <g key={r.i}>
          <rect x={r.x} y={420 - r.h} width={r.w} height={r.h} fill="url(#sky-b)" />
          {Array.from({ length: Math.floor(r.h / 18) }, (_, row) =>
            Array.from({ length: Math.floor(r.w / 10) }, (_, col) => {
              const lit = rand(r.i * 1000 + row * 31 + col) > 0.78;
              if (!lit) return null;
              const warm = rand(r.i + row + col * 7) > 0.6;
              return (
                <rect
                  key={`${row}-${col}`}
                  x={r.x + 4 + col * 10}
                  y={420 - r.h + 8 + row * 18}
                  width="4"
                  height="6"
                  fill={warm ? "rgb(251 191 36 / 0.55)" : "rgb(167 139 250 / 0.6)"}
                />
              );
            }),
          )}
        </g>
      ))}
    </svg>
  );
}
