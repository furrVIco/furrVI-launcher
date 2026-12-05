// Launcher themes: Default keeps FurrVI's own colours and art. Every other theme recolours the launcher (index.css,
// [data-theme]) and shows the theme art from public/assets/themes/ instead of the character art.
import type { Theme } from "@/types/api";

export interface ThemeInfo {
  id: Theme;
  name: string;
  blurb: string;
  /** background, panel, accent, second accent: the preview card's swatch */
  swatch: [string, string, string, string];
}

export const THEMES: ThemeInfo[] = [
  { id: "night", name: "Default", blurb: "FurrVI's violet and the character art.", swatch: ["#0b0b0c", "#18181b", "#9a3cff", "#ff4fd8"] },
  { id: "obsidian", name: "Obsidian", blurb: "Near-black and graphite, no colour.", swatch: ["#08080a", "#17171a", "#a1a1aa", "#e4e4e7"] },
  { id: "arctic", name: "Arctic", blurb: "Ice blue on deep navy.", swatch: ["#06101a", "#112236", "#38bdf8", "#e0f2fe"] },
  { id: "gold", name: "Gold", blurb: "Warm gold on dark bronze.", swatch: ["#0e0b05", "#211a0e", "#eab308", "#fde68a"] },
  { id: "vice", name: "Vice", blurb: "Hot pink and teal neon.", swatch: ["#100616", "#240f30", "#ec4899", "#2dd4bf"] },
  { id: "midnight", name: "Midnight Blue", blurb: "Indigo and cyan.", swatch: ["#050816", "#10173a", "#6366f1", "#22d3ee"] },
  { id: "emerald", name: "Emerald", blurb: "Deep green and mint.", swatch: ["#04100b", "#0e241a", "#10b981", "#a7f3d0"] },
  { id: "crimson", name: "Crimson", blurb: "Blood red and rose.", swatch: ["#120507", "#280d12", "#dc2626", "#fb7185"] },
  { id: "frost", name: "Arctic Frost", blurb: "White frosted glass, light mode.", swatch: ["#f6f7f8", "#e5e7ea", "#ffffff", "#d4d6da"] },
  { id: "black", name: "Midnight Black", blurb: "Pure black and white.", swatch: ["#000000", "#0d0d0d", "#000000", "#2a2a2a"] },
  { id: "og", name: "OG", blurb: "The FurrVI GT-R livery: gunmetal, magenta and the neon city.", swatch: ["#141518", "#1e2024", "#b221aa", "#5830be"] },
  { id: "luxembourg", name: "Luxembourg", blurb: "Sky blue with a red line.", swatch: ["#06101a", "#112131", "#00a1de", "#ed2939"] },
];

/** The theme art, used by every theme but Default. A missing file falls back to the default art. */
export const THEME_ART = {
  hero: "/assets/themes/hero.webp",
  backdrop: "/assets/themes/backdrop.webp",
  card: "/assets/themes/card.webp",
  /** wide, bright frames cut for the MID and HIGH cards, one each so the two cards differ */
  tierMid: "/assets/themes/tier-mid.webp",
  tierHigh: "/assets/themes/tier-high.webp",
  /** the MAX and ASTRA cards: the HIGH frame here; a theme with its own art gives each its own shade */
  tierMax: "/assets/themes/tier-high.webp",
  tierAstra: "/assets/themes/tier-high.webp",
};

/** Themes with art of their own (public/assets/themes/<id>/, the same five files) instead of the shared, tinted art. */
const OWN_ART: Theme[] = ["og"];

/** The art set `theme` shows. */
export function themeArt(theme: Theme | undefined): typeof THEME_ART {
  if (!theme || !OWN_ART.includes(theme)) return THEME_ART;
  const dir = `/assets/themes/${theme}`;
  return {
    hero: `${dir}/hero.webp`,
    backdrop: `${dir}/backdrop.webp`,
    card: `${dir}/card.webp`,
    tierMid: `${dir}/tier-mid.webp`,
    tierHigh: `${dir}/tier-high.webp`,
    tierMax: `${dir}/tier-max.webp`,
    tierAstra: `${dir}/tier-astra.webp`,
  };
}

const KEY = "furrvi.theme";
/** The last theme the launcher used, kept in the window's storage so the loading screen (shown before the settings
 *  load) already wears it. Anything unknown reads as Default. */
export function rememberedTheme(): Theme {
  try {
    const t = localStorage.getItem(KEY);
    return THEMES.some((x) => x.id === t) ? (t as Theme) : "night";
  } catch {
    return "night";
  }
}
export function rememberTheme(t: Theme) {
  try {
    localStorage.setItem(KEY, t);
  } catch {
    /* storage off: the loading screen falls back to Default */
  }
}

/** The picture to show for `src` under `theme`: Default keeps it; the others swap in the theme art. `card` names the
 *  MAX or ASTRA card (they show the HIGH picture by default), so a theme can give each card its own shade. */
export function themedArt(theme: Theme | undefined, src: string, card?: "max" | "astra"): string {
  if (!theme || theme === "night") return src;
  const art = themeArt(theme);
  if (src.includes("home-hero")) return art.hero;
  if (src.includes("onboarding-mid")) return art.tierMid;
  if (card === "max") return art.tierMax;
  if (card === "astra") return art.tierAstra;
  if (src.includes("onboarding-high")) return art.tierHigh;
  return art.backdrop;
}
