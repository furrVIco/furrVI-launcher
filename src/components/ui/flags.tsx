// Small flags for the language picker, drawn as SVG (Windows shows emoji flags as two letters).
// Arabic shows the flag of Saudi Arabia.
import { useId } from "react";
import type { Lang } from "@/lib/i18n";
import { cn } from "@/lib/cn";

function UnitedKingdom() {
  const id = useId().replace(/:/g, "");
  return (
    <svg viewBox="0 0 60 30" preserveAspectRatio="xMidYMid slice" className="h-full w-full">
      <clipPath id={`${id}t`}>
        <path d="M30,15 h30 v15 z v15 h-30 z h-30 v-15 z v-15 h30 z" />
      </clipPath>
      <rect width="60" height="30" fill="#012169" />
      <path d="M0,0 L60,30 M60,0 L0,30" stroke="#fff" strokeWidth="6" />
      <path d="M0,0 L60,30 M60,0 L0,30" clipPath={`url(#${id}t)`} stroke="#C8102E" strokeWidth="4" />
      <path d="M30,0 v30 M0,15 h60" stroke="#fff" strokeWidth="10" />
      <path d="M30,0 v30 M0,15 h60" stroke="#C8102E" strokeWidth="6" />
    </svg>
  );
}

function France() {
  return (
    <svg viewBox="0 0 3 2" preserveAspectRatio="none" className="h-full w-full">
      <rect width="1" height="2" fill="#0055A4" />
      <rect x="1" width="1" height="2" fill="#fff" />
      <rect x="2" width="1" height="2" fill="#EF4135" />
    </svg>
  );
}

function Germany() {
  return (
    <svg viewBox="0 0 5 3" preserveAspectRatio="none" className="h-full w-full">
      <rect width="5" height="1" fill="#000" />
      <rect y="1" width="5" height="1" fill="#DD0000" />
      <rect y="2" width="5" height="1" fill="#FFCE00" />
    </svg>
  );
}

function Luxembourg() {
  return (
    <svg viewBox="0 0 5 3" preserveAspectRatio="none" className="h-full w-full">
      <rect width="5" height="1" fill="#EA141D" />
      <rect y="1" width="5" height="1" fill="#fff" />
      <rect y="2" width="5" height="1" fill="#51ADDA" />
    </svg>
  );
}

function Russia() {
  return (
    <svg viewBox="0 0 3 2" preserveAspectRatio="none" className="h-full w-full">
      <rect width="3" height="0.667" fill="#fff" />
      <rect y="0.667" width="3" height="0.667" fill="#0039A6" />
      <rect y="1.333" width="3" height="0.667" fill="#D52B1E" />
    </svg>
  );
}

function Italy() {
  return (
    <svg viewBox="0 0 3 2" preserveAspectRatio="none" className="h-full w-full">
      <rect width="1" height="2" fill="#009246" />
      <rect x="1" width="1" height="2" fill="#fff" />
      <rect x="2" width="1" height="2" fill="#CE2B37" />
    </svg>
  );
}

function Spain() {
  return (
    <svg viewBox="0 0 750 500" preserveAspectRatio="none" className="h-full w-full">
      <rect width="750" height="500" fill="#AA151B" />
      <rect y="125" width="750" height="250" fill="#F1BF00" />
    </svg>
  );
}

function Brazil() {
  const id = useId().replace(/:/g, "");
  return (
    <svg viewBox="0 0 720 504" preserveAspectRatio="xMidYMid slice" className="h-full w-full">
      <rect width="720" height="504" fill="#009C3B" />
      <path d="M60 252 L360 42 L660 252 L360 462 Z" fill="#FFDF00" />
      <clipPath id={`${id}c`}>
        <circle cx="360" cy="252" r="126" />
      </clipPath>
      <circle cx="360" cy="252" r="126" fill="#002776" />
      {/* the white band across the globe */}
      <path d="M226 220 Q 370 186 500 286" fill="none" stroke="#fff" strokeWidth="22" clipPath={`url(#${id}c)`} />
    </svg>
  );
}

/** Kurdistan: red, white and green, with the golden sun of 21 rays */
function Kurdistan() {
  const rays = Array.from({ length: 42 }, (_, i) => {
    const r = i % 2 ? 0.27 : 0.42;
    const a = (i / 42) * Math.PI * 2 - Math.PI / 2;
    return `${(1.5 + Math.cos(a) * r).toFixed(3)},${(1 + Math.sin(a) * r).toFixed(3)}`;
  }).join(" ");
  return (
    <svg viewBox="0 0 3 2" preserveAspectRatio="xMidYMid slice" className="h-full w-full">
      <rect width="3" height="0.667" fill="#ED2024" />
      <rect y="0.667" width="3" height="0.667" fill="#fff" />
      <rect y="1.333" width="3" height="0.667" fill="#278E43" />
      <polygon points={rays} fill="#FEBD11" />
      <circle cx="1.5" cy="1" r="0.24" fill="#FEBD11" />
    </svg>
  );
}

/** Saudi Arabia: the Shahada over a sword on green (the script in the system's Arabic font) */
function Arabic() {
  return (
    <svg viewBox="0 0 3 2" preserveAspectRatio="xMidYMid slice" className="h-full w-full">
      <rect width="3" height="2" fill="#006C35" />
      <text x="1.5" y="1.0" textAnchor="middle" fontSize="0.34" textLength="2.2" lengthAdjust="spacingAndGlyphs" fill="#fff" fontFamily="'Arabic Typesetting', 'Segoe UI', Tahoma, sans-serif" direction="rtl">
        لا إله إلا الله محمد رسول الله
      </text>
      {/* the sword, its point toward the hoist */}
      <path d="M0.72 1.36 L2.06 1.36 L2.06 1.42 L0.82 1.42 Z" fill="#fff" />
      <rect x="2.06" y="1.31" width="0.05" height="0.16" fill="#fff" />
      <rect x="2.11" y="1.36" width="0.2" height="0.06" rx="0.02" fill="#fff" />
    </svg>
  );
}

const FLAGS: Record<Lang, () => React.JSX.Element> = {
  en: UnitedKingdom,
  fr: France,
  es: Spain,
  "pt-BR": Brazil,
  ar: Arabic,
  ckb: Kurdistan,
  de: Germany,
  lb: Luxembourg,
  it: Italy,
  ru: Russia,
};

/** A language's flag in a soft rounded frame with a light sheen. */
export function Flag({ lang, className }: { lang: Lang; className?: string }) {
  const F = FLAGS[lang];
  return (
    <span className={cn("relative inline-block aspect-[3/2] shrink-0 overflow-hidden rounded-[7px] shadow-[0_6px_16px_-6px_rgb(0_0_0/0.7)] ring-1 ring-white/20", className)} aria-hidden>
      <F />
      <span className="pointer-events-none absolute inset-0 bg-[linear-gradient(160deg,rgb(255_255_255/0.28),transparent_45%,rgb(0_0_0/0.18))]" />
    </span>
  );
}
