// Procedural night-city art (no image assets): neon sky, skyline with lit windows, palm
// silhouettes, a horizon glow and, for the "visual" variant, water reflections.
import { useId, useMemo } from "react";
import { cn } from "@/lib/cn";

type Variant = "purple" | "cyan" | "dusk" | "sunset";

const PALETTES: Record<Variant, { skyTop: string; skyMid: string; glow: string; window: string[]; haze: string; water: string }> = {
  sunset: { skyTop: "#3b1f6e", skyMid: "#c0509a", glow: "#ffb37a", window: ["#fde68a", "#fbcfe8", "#c4b5fd"], haze: "#e879f9", water: "#2a1440" },
  purple: { skyTop: "#07051a", skyMid: "#4c1d95", glow: "#e040fb", window: ["#f0abfc", "#a78bfa", "#fbbf24"], haze: "#7c3aed", water: "#1e0b33" },
  cyan: { skyTop: "#020814", skyMid: "#0e3a6b", glow: "#38e1ff", window: ["#a5f3fc", "#93c5fd", "#fde68a"], haze: "#0891b2", water: "#06182b" },
  dusk: { skyTop: "#0a0518", skyMid: "#6b1d74", glow: "#ff4fd8", window: ["#f9a8d4", "#c4b5fd", "#fcd34d"], haze: "#a21caf", water: "#1c0a2e" },
};

function rand(seed: number) {
  const x = Math.sin(seed * 12.9898 + 78.233) * 43758.5453;
  return x - Math.floor(x);
}

function Palm({ x, base, h, flip, fill }: { x: number; base: number; h: number; flip?: boolean; fill: string }) {
  const s = flip ? -1 : 1;
  const top = base - h;
  const lean = 14 * s;
  // trunk: slightly curved
  const trunk = `M ${x - 3} ${base} Q ${x + lean * 0.4} ${base - h * 0.5} ${x + lean} ${top} L ${x + lean + 3} ${top} Q ${x + lean * 0.4 + 4} ${base - h * 0.5} ${x + 3} ${base} Z`;
  const cx = x + lean + 1.5;
  const fronds = [-150, -115, -80, -40, -10, 20, 50].map((deg, i) => {
    const r = 30 + (i % 3) * 6;
    const a = (deg * Math.PI) / 180;
    const ex = cx + Math.cos(a) * r * s;
    const ey = top + Math.sin(a) * r * 0.55 + 10;
    const mx = cx + Math.cos(a) * r * 0.55 * s;
    const my = top + Math.sin(a) * r * 0.5 - 8;
    return `M ${cx} ${top} Q ${mx} ${my} ${ex} ${ey} Q ${mx} ${my + 6} ${cx} ${top + 2} Z`;
  });
  return (
    <g fill={fill}>
      <path d={trunk} />
      {fronds.map((d, i) => (
        <path key={i} d={d} />
      ))}
    </g>
  );
}

export function CityScene({
  variant = "purple",
  className,
  water = false,
  palms = true,
  seed = 1,
  density = 1,
}: {
  variant?: Variant;
  className?: string;
  water?: boolean;
  palms?: boolean;
  seed?: number;
  density?: number;
}) {
  const id = useId().replace(/:/g, "");
  const p = PALETTES[variant];
  const W = 800;
  const H = 450;
  const horizon = water ? 330 : 400;
  const buildings = useMemo(() => {
    const out: { x: number; w: number; h: number; i: number; spire: boolean }[] = [];
    let x = -10;
    let i = 0;
    while (x < W + 10) {
      const center = 1 - Math.abs(x - W * 0.58) / (W * 0.75);
      const w = 18 + rand(seed * 100 + i) * 38;
      const h = (40 + rand(seed * 200 + i) * 120 + Math.max(0, center) * 170 * rand(seed * 300 + i)) * density;
      out.push({ x, w, h, i, spire: rand(seed * 400 + i) > 0.86 });
      x += w + 2;
      i++;
    }
    return out;
  }, [seed, density]);

  return (
    <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="xMidYMid slice" className={cn("h-full w-full", className)} aria-hidden>
      <defs>
        <linearGradient id={`sky${id}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={p.skyTop} />
          <stop offset="0.7" stopColor={p.skyMid} />
          <stop offset="1" stopColor={p.glow} stopOpacity="0.8" />
        </linearGradient>
        <radialGradient id={`moon${id}`} cx="0.72" cy="0.22" r="0.35">
          <stop offset="0" stopColor={p.glow} stopOpacity="0.5" />
          <stop offset="1" stopColor={p.glow} stopOpacity="0" />
        </radialGradient>
        <linearGradient id={`bld${id}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#120b22" />
          <stop offset="1" stopColor="#05040a" />
        </linearGradient>
        <linearGradient id={`water${id}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={p.water} />
          <stop offset="1" stopColor="#020205" />
        </linearGradient>
        <linearGradient id={`fade${id}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0.55" stopColor="#000" stopOpacity="0" />
          <stop offset="1" stopColor="#000" stopOpacity="0.75" />
        </linearGradient>
      </defs>
      <rect width={W} height={H} fill={`url(#sky${id})`} />
      <rect width={W} height={H} fill={`url(#moon${id})`} />
      {/* stars */}
      {Array.from({ length: 40 }, (_, i) => (
        <circle key={i} cx={rand(seed + i * 3) * W} cy={rand(seed + i * 7) * horizon * 0.5} r={rand(i) * 0.9 + 0.2} fill="#fff" opacity={0.25 + rand(i * 5) * 0.4} />
      ))}
      {/* far haze skyline */}
      <g opacity="0.35">
        {buildings.map((b) => (
          <rect key={`f${b.i}`} x={b.x + 8} y={horizon - b.h * 0.55 - 10} width={b.w * 0.8} height={b.h * 0.55 + 10} fill={p.haze} opacity="0.35" />
        ))}
      </g>
      {/* skyline */}
      {buildings.map((b) => (
        <g key={b.i}>
          <rect x={b.x} y={horizon - b.h} width={b.w} height={b.h} fill={`url(#bld${id})`} />
          {b.spire && <rect x={b.x + b.w / 2 - 1} y={horizon - b.h - 22} width="2" height="22" fill="#1a1030" />}
          {b.spire && <circle cx={b.x + b.w / 2} cy={horizon - b.h - 23} r="1.6" fill="#f43f5e" />}
          {Array.from({ length: Math.floor(b.h / 11) }, (_, row) =>
            Array.from({ length: Math.max(1, Math.floor(b.w / 7)) }, (_, col) => {
              const r = rand(seed * 1000 + b.i * 97 + row * 13 + col);
              if (r < 0.7) return null;
              const c = p.window[Math.floor(rand(b.i + row * 3 + col) * p.window.length)];
              return <rect key={`${row}-${col}`} x={b.x + 2 + col * 7} y={horizon - b.h + 5 + row * 11} width="3" height="4" fill={c} opacity={0.35 + r * 0.5} />;
            }),
          )}
        </g>
      ))}
      {/* horizon neon */}
      <rect x="0" y={horizon - 6} width={W} height="10" fill={p.glow} opacity="0.35" />
      <rect x="0" y={horizon - 2} width={W} height="3" fill={p.glow} opacity="0.75" />
      {water && (
        <g>
          <rect x="0" y={horizon} width={W} height={H - horizon} fill={`url(#water${id})`} />
          {/* soft purple sheen under the skyline */}
          <rect x="0" y={horizon} width={W} height="28" fill={p.glow} opacity="0.18" />
          {buildings.map((b) =>
            Array.from({ length: 8 }, (_, k) => {
              const r = rand(b.i * 31 + k);
              if (r < 0.45) return null;
              return (
                <rect
                  key={`w${b.i}-${k}`}
                  x={b.x + r * b.w * 0.6}
                  y={horizon + 4 + k * 12 + r * 5}
                  width={b.w * (0.18 + r * 0.55)}
                  height="1.8"
                  fill={p.window[k % p.window.length]}
                  opacity={0.16 + r * 0.32}
                />
              );
            }),
          )}
        </g>
      )}
      {palms && (
        <g>
          <Palm x={40} base={H} h={230} fill="#030206" />
          <Palm x={95} base={H} h={170} flip fill="#05030a" />
          <Palm x={W - 70} base={H} h={250} flip fill="#030206" />
          <Palm x={W - 140} base={H} h={160} fill="#05030a" />
        </g>
      )}
      <rect width={W} height={H} fill={`url(#fade${id})`} />
    </svg>
  );
}
