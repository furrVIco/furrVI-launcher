// The advanced MID / HIGH settings the Graphics page offers (2026-11-29): the game's own graphics options
// (its settings.xml) and the host's switches (VICTORY_*). The launcher stores only what was changed and hands
// it to the build's launch script as a JSON file (-SettingsFile). See src-tauri/src/advanced.rs.
//
// Never offered: VICTORY_WAVE_WIDE (GPU driver crashes), VICTORY_SKIP_PIPELINES (blocky lighting), the
// CARD_HASH / CARD_MERGE switches (banding) and anything with DUMP, TRACE or DEBUG in its name. The backend
// and the scripts drop those too.

import type { AdvancedSettings, Tier } from "@/types/api";

export type Target = "game" | "env";

interface Base {
  key: string;
  target: Target;
  title: string;
  tip: string;
  tiers: Tier[];
  group: GroupId;
  experimental?: boolean;
}

/** A tickbox. Only a state other than the default is stored. */
export interface BoolItem extends Base {
  kind: "bool";
  def: boolean;
  /** what is written for on / off (game: "true" / "false"; switches: e.g. "1" / "" where "" switches it off) */
  on: string;
  off: string;
}

/** A dropdown. `write: null` is the build's default (nothing stored). */
export interface EnumItem extends Base {
  kind: "enum";
  def: string;
  options: { value: string; label: string; write: string | null }[];
}

/** A slider with a number box. `def: null` means the build picks the value itself (shown as "Auto"). */
export interface NumberItem extends Base {
  kind: "number";
  min: number;
  max: number;
  step: number;
  /** digits written: the game writes its decimals with six (1.000000) */
  decimals: number;
  def: number | null;
  unit?: string;
  /** what the slider shows while nothing is set (def null) */
  start?: number;
  /** other entries written with this one (the game's "manually changed" flags) */
  also?: Record<string, string>;
  /** labels for special values (1000 → "none") */
  label?: (v: number) => string | null;
}

export type Item = BoolItem | EnumItem | NumberItem;

export type GroupId = "detail" | "textures" | "post" | "water" | "shadows" | "effects" | "display" | "picture" | "lighting" | "pipeline" | "window" | "cpu";

export const GROUPS: { id: GroupId; title: string; hint: string }[] = [
  { id: "detail", title: "Detail and distance", hint: "The game's settings.xml" },
  { id: "textures", title: "Textures", hint: "The game's settings.xml" },
  { id: "post", title: "Sharpening and motion blur", hint: "The game's settings.xml" },
  { id: "water", title: "Water reflections", hint: "The game's settings.xml" },
  { id: "shadows", title: "Shadows", hint: "The game's settings.xml" },
  { id: "effects", title: "Fog, reflections and effects", hint: "The game's settings.xml" },
  { id: "display", title: "Brightness and HDR", hint: "The game's settings.xml" },
  { id: "picture", title: "DLSS and frame rate", hint: "HIGH host" },
  { id: "lighting", title: "NVIDIA scene lighting", hint: "HIGH host" },
  { id: "pipeline", title: "Draw pipeline", hint: "HIGH host" },
  { id: "window", title: "Window, display and start", hint: "HIGH host" },
  { id: "cpu", title: "CPU, loading and background", hint: "Host (both builds)" },
];

const BOTH: Tier[] = ["mid", "high"];
const HIGH: Tier[] = ["high"];
const gBool = (key: string, title: string, tip: string, def: boolean, group: GroupId): BoolItem => ({ key, target: "game", kind: "bool", title, tip, tiers: BOTH, group, def, on: "true", off: "false" });
const gNum = (key: string, title: string, tip: string, def: number, min: number, max: number, step: number, decimals: number, group: GroupId, extra: Partial<NumberItem> = {}): NumberItem => ({ key, target: "game", kind: "number", title, tip, tiers: BOTH, group, def, min, max, step, decimals, ...extra });
const gEnum = (key: string, title: string, tip: string, def: string, values: [string, string][], group: GroupId): EnumItem => ({ key, target: "game", kind: "enum", title, tip, tiers: BOTH, group, def, options: values.map(([value, label]) => ({ value, label, write: value })) });

export const ITEMS: Item[] = [
  // ---- the game's own graphics options (settings.xml), both builds ----
  gNum("lodScale", "Object detail distance", "lodScale: higher is sharper far away, but slower. Default 1.0.", 1, 0.5, 2, 0.05, 6, "detail"),
  gNum("grassLod", "Grass distance and density", "grassLod. Default 0.8.", 0.8, 0, 1.5, 0.05, 6, "detail"),
  gNum("vehicleLodBias", "Car detail bias", "vehicleLodBias: higher keeps cars detailed further away. Default 0.", 0, -1, 2, 0.1, 6, "detail"),
  gNum("vehicleHDCount", "Full-detail cars", "vehicleHDCount: how many cars are drawn at full detail. Default 0.", 0, 0, 20, 1, 0, "detail"),
  gBool("treeTessellationEnabled", "Tree detail (tessellation)", "treeTessellationEnabled. Default off.", false, "detail"),
  gNum("decorationResolutionShift", "Skin and decal resolution", "decorationResolutionShift: the bake resolution of skin and decals. 0 is sharpest. Default 1.", 1, 0, 3, 1, 0, "textures"),
  gNum("manualMipBias", "Texture sharpness (mip bias)", "manualMipBias: lower is sharper, closer to 0 is softer but steadier. Default −1.5.", -1.5, -3, 0, 0.1, 6, "textures"),
  gEnum("anisotropicFiltering", "Anisotropic filtering", "anisotropicFiltering: texture sharpness at angles (ground, roads). Default 0.", "0", [["0", "Off"], ["2", "2×"], ["4", "4×"], ["8", "8×"], ["16", "16×"]], "textures"),
  gNum("maxTexUpgradesPerFrame", "Texture upgrades per frame", "maxTexUpgradesPerFrame: faster texture pop-in versus stutter. Default 5.", 5, 1, 30, 1, 0, "textures"),
  gBool("sharpenEnabled", "Sharpening", "sharpenEnabled: post-process sharpening. Default on.", true, "post"),
  gNum("sharpenIntensity", "Sharpening strength", "sharpenIntensity. Default 1.0.", 1, 0, 2, 0.05, 6, "post"),
  gBool("motionBlur", "Motion blur", "motionBlur. Default on; many people turn it off.", true, "post"),
  gNum("motionBlurScale", "Motion blur strength", "motionBlurScale. Default 1.0.", 1, 0, 2, 0.05, 6, "post"),
  gEnum("waterReflectionResX", "Reflection width", "waterReflectionResX. Default 512.", "512", [["256", "256"], ["512", "512"], ["1024", "1024"], ["2048", "2048"]], "water"),
  gEnum("waterReflectionResY", "Reflection height", "waterReflectionResY. Default 256.", "256", [["128", "128"], ["256", "256"], ["512", "512"], ["1024", "1024"]], "water"),
  gBool("waterReflectionSSR", "Screen-space water reflections", "waterReflectionSSR. Default on.", true, "water"),
  gBool("shadowLongShadows", "Long shadows", "shadowLongShadows. Default off.", false, "shadows"),
  gBool("shadowParticleShadows", "Particle shadows", "shadowParticleShadows. Default on.", true, "shadows"),
  gBool("shadowAlphaTintedShadows", "Tinted shadows (glass, foliage)", "shadowAlphaTintedShadows. Default off.", false, "shadows"),
  gNum("directionalScreenSpaceShadowQuality", "Contact shadows", "directionalScreenSpaceShadowQuality. Default 0.", 0, 0, 3, 1, 6, "shadows"),
  gNum("worldHeightShadowQuality", "Terrain shadows", "worldHeightShadowQuality. Default 0.", 0, 0, 3, 1, 6, "shadows"),
  gBool("volumetricsRaymarchResolutionUnclamped", "High-resolution fog and volumetrics", "volumetricsRaymarchResolutionUnclamped: sharper fog and light shafts; expensive. Default off.", false, "effects"),
  gNum("ssroSampleCount", "Reflection and occlusion samples", "ssroSampleCount: screen-space reflection and occlusion samples. Default 2.", 2, 1, 8, 1, 0, "effects"),
  gNum("lensFlaresScreenResDivExponent", "Lens flare resolution", "lensFlaresScreenResDivExponent: 0 is full resolution, each step halves it. Default 2.", 2, 0, 3, 1, 0, "effects"),
  gBool("vrsEnabled", "Variable-rate shading", "vrsEnabled: faster, slightly softer. Default off.", false, "effects"),
  gNum("gamma", "Brightness (gamma)", "gamma. Default 15.", 15, 0, 30, 1, 0, "display"),
  gBool("hdr", "HDR", "hdr. Needs an HDR display with HDR on in Windows. Default off.", false, "display"),
  gNum("hdrPeakBrightness", "HDR peak brightness", "hdrPeakBrightness in nits. Default 1000.", 1000, 400, 4000, 50, 0, "display", { unit: "nits", also: { hdrPeakBrightnessManuallyChanged: "true" } }),
  gNum("hdrIntensity", "HDR intensity", "hdrIntensity. Default 50.", 50, 0, 100, 1, 0, "display"),
  gNum("hdrBlackLevels", "HDR black level", "hdrBlackLevels. Default 50.", 50, 0, 100, 1, 0, "display"),
  gBool("hdrFilmicMode", "HDR filmic tone mapping", "hdrFilmicMode. Default on.", true, "display"),

  // ---- HIGH host (the NVIDIA build) ----
  { key: "VICTORY_MENU_FPS", target: "env", kind: "number", title: "Frame-rate cap", tip: "VICTORY_MENU_FPS: 1000 is no cap; 30 is the game's own. Default no cap.", tiers: HIGH, group: "picture", def: 1000, min: 30, max: 1000, step: 1, decimals: 0, unit: "fps", label: (v) => (v >= 1000 ? "No cap" : null) },
  { key: "VICTORY_MENU_DLSS", target: "env", kind: "bool", title: "DLAA (native resolution)", tip: "VICTORY_MENU_DLSS=dlaa: DLSS anti-aliasing at native resolution, the best quality. Replaces the DLSS mode above.", tiers: HIGH, group: "picture", def: false, on: "dlaa", off: "" },
  { key: "VICTORY_DLSS_PRESET", target: "env", kind: "enum", title: "DLSS model", tip: "VICTORY_DLSS_PRESET: K is usually sharpest.", tiers: HIGH, group: "picture", def: "default", options: [{ value: "default", label: "Default", write: null }, { value: "k", label: "K", write: "k" }, { value: "j", label: "J", write: "j" }, { value: "m", label: "M", write: "m" }, { value: "l", label: "L", write: "l" }] },
  { key: "VICTORY_AMBIENT_AIR", target: "env", kind: "enum", title: "Fog cap", tip: "VICTORY_AMBIENT_AIR: caps the fog the light estimate adds; clears milky indoor haze. Default 1.5.", tiers: HIGH, group: "lighting", def: "1.5", options: [{ value: "1.5", label: "1.5", write: null }, { value: "1", label: "1", write: "1" }, { value: "2", label: "2", write: "2" }, { value: "none", label: "None", write: "" }] },
  { key: "VICTORY_WATER_LIGHT", target: "env", kind: "bool", title: "Water light", tip: "VICTORY_WATER_LIGHT: lights the water, but it turns green with dark blocks. Default off.", tiers: HIGH, group: "lighting", def: false, on: "1", off: "", experimental: true },
  { key: "VICTORY_AMBIENT_SPECULAR_ALPHA", target: "env", kind: "bool", title: "Glass and foam reflections", tip: "VICTORY_AMBIENT_SPECULAR_ALPHA: reflections on see-through surfaces. Known dark patches on water. Default off.", tiers: HIGH, group: "lighting", def: false, on: "1", off: "", experimental: true },
  { key: "VICTORY_LEAVE_OUT", target: "env", kind: "bool", title: "Run heat haze and decal defrag", tip: "VICTORY_LEAVE_OUT: these two passes are left out by default; running them is slower and can smear.", tiers: HIGH, group: "lighting", def: false, on: "", off: "02384a60fda6f2d0,731a39171b568298", experimental: true },
  { key: "VICTORY_EARLY_DEPTH", target: "env", kind: "bool", title: "Early depth test", tip: "VICTORY_EARLY_DEPTH (performance). Default on.", tiers: HIGH, group: "pipeline", def: true, on: "1", off: "" },
  { key: "VICTORY_WC_NO_BACK", target: "env", kind: "bool", title: "Skip big copy-backs", tip: "VICTORY_WC_NO_BACK (performance). Default on.", tiers: HIGH, group: "pipeline", def: true, on: "1", off: "" },
  { key: "VICTORY_SOFT_VIEWS", target: "env", kind: "bool", title: "Soft views (no freezes at cuts)", tip: "VICTORY_SOFT_VIEWS=copies: prevents freezes at cutscene cuts. Default on.", tiers: HIGH, group: "pipeline", def: true, on: "copies", off: "" },
  ...(["RELAY", "CARD_STEPS", "INDIRECT_BATCH"] as const).map((n): EnumItem => ({
    key: `VICTORY_${n}`,
    target: "env",
    kind: "enum",
    title: { RELAY: "Relay stage", CARD_STEPS: "Card steps stage", INDIRECT_BATCH: "Indirect batch stage" }[n],
    tip: `VICTORY_${n}: a speed stage of the draw pipeline. 2 is fastest, 0 is off. Default 2.`,
    tiers: HIGH,
    group: "pipeline",
    def: "2",
    options: [{ value: "2", label: "2", write: null }, { value: "1", label: "1", write: "1" }, { value: "0", label: "0 (off)", write: "0" }],
  })),
  { key: "VICTORY_MENU_RES", target: "env", kind: "enum", title: "Series X picture", tip: "VICTORY_MENU_RES: the output picture of the Series X profile.", tiers: HIGH, group: "window", def: "default", options: [{ value: "default", label: "Build default", write: null }, { value: "1440", label: "2560 × 1440", write: "1440" }, { value: "1080to1440", label: "1080p to 1440p", write: "1080to1440" }, { value: "4k", label: "3840 × 2160", write: "4k" }] },
  { key: "VICTORY_NATIVE_1440P", target: "env", kind: "bool", title: "Native 1440p menus", tip: "VICTORY_NATIVE_1440P: draws menus correctly at a native 1440p target.", tiers: HIGH, group: "window", def: false, on: "1", off: "" },
  { key: "VICTORY_DISPLAY_REFRESH", target: "env", kind: "number", title: "Offered refresh rate", tip: "VICTORY_DISPLAY_REFRESH: offers the game a high-refresh mode (61–240 Hz) so it allows higher frame rates. Auto: not offered.", tiers: HIGH, group: "window", def: null, start: 120, min: 61, max: 240, step: 1, decimals: 0, unit: "Hz" },
  { key: "VICTORY_FULLSCREEN", target: "env", kind: "bool", title: "Borderless fullscreen", tip: "VICTORY_FULLSCREEN. Default off.", tiers: HIGH, group: "window", def: false, on: "1", off: "" },
  { key: "VICTORY_FULLSCREEN_RES", target: "env", kind: "enum", title: "Fullscreen size", tip: "VICTORY_FULLSCREEN_RES: the borderless window's size. Default: the desktop's.", tiers: HIGH, group: "window", def: "default", options: [{ value: "default", label: "Desktop size", write: null }, { value: "1920x1080", label: "1920 × 1080", write: "1920x1080" }, { value: "2560x1440", label: "2560 × 1440", write: "2560x1440" }, { value: "3440x1440", label: "3440 × 1440", write: "3440x1440" }, { value: "3840x2160", label: "3840 × 2160", write: "3840x2160" }] },
  { key: "VICTORY_SKIP_BINK", target: "env", kind: "enum", title: "Skip movies", tip: "VICTORY_SKIP_BINK: skips the intro movies for a faster start (or every movie).", tiers: HIGH, group: "window", def: "none", options: [{ value: "none", label: "Play them", write: null }, { value: "1", label: "Intro movies", write: "1" }, { value: "all", label: "All movies", write: "all" }] },
  { key: "VICTORY_HELPER_PRIORITY", target: "env", kind: "number", title: "Helper-thread priority", tip: "VICTORY_HELPER_PRIORITY (−2 to 2): the priority of the host's helper threads; higher can cut frame-time spikes. Auto: unchanged.", tiers: HIGH, group: "window", def: null, start: 0, min: -2, max: 2, step: 1, decimals: 0 },
  { key: "VICTORY_TEXTURE_BUDGET_MB", target: "env", kind: "number", title: "Texture budget", tip: "VICTORY_TEXTURE_BUDGET_MB: a hard texture-copy budget, which stops video memory spilling into system RAM. Auto: no hard budget.", tiers: HIGH, group: "window", def: null, start: 8192, min: 1024, max: 24576, step: 256, decimals: 0, unit: "MB" },

  // ---- host switches, both builds ----
  { key: "VICTORY_EFFICIENCY_MODE", target: "env", kind: "bool", title: "Efficiency mode", tip: "VICTORY_EFFICIENCY_MODE=1: lets Windows throttle the game in the background. Keep off for streaming.", tiers: BOTH, group: "cpu", def: false, on: "1", off: "" },
  { key: "VICTORY_PROCESS_PRIORITY", target: "env", kind: "bool", title: "Above-normal priority", tip: "Off sets VICTORY_PROCESS_PRIORITY=normal, which drops the default above-normal priority.", tiers: BOTH, group: "cpu", def: true, on: "", off: "normal" },
  { key: "VICTORY_FAST_CORES", target: "env", kind: "number", title: "P-core threads", tip: "VICTORY_FAST_CORES (0–3): how many threads ask for P-cores on Intel hybrid CPUs. Default 2.", tiers: BOTH, group: "cpu", def: 2, min: 0, max: 3, step: 1, decimals: 0 },
  { key: "VICTORY_STREAM_PRIORITY", target: "env", kind: "bool", title: "Boost the streaming thread", tip: "Off sets VICTORY_STREAM_PRIORITY=0. Default on.", tiers: BOTH, group: "cpu", def: true, on: "1", off: "0" },
  { key: "VICTORY_PIPELINE_WORKERS", target: "env", kind: "number", title: "Shader compile threads", tip: "VICTORY_PIPELINE_WORKERS: more means fewer stutters on first load, but more CPU use. Auto: from your CPU and RAM.", tiers: BOTH, group: "cpu", def: null, start: 4, min: 1, max: 16, step: 1, decimals: 0 },
  { key: "VICTORY_DSTORAGE_IO", target: "env", kind: "enum", title: "Game data reads", tip: "VICTORY_DSTORAGE_IO: how game files are read. Direct bypasses the Windows file cache.", tiers: BOTH, group: "cpu", def: "default", options: [{ value: "default", label: "Build default", write: null }, { value: "one", label: "One", write: "one" }, { value: "handles", label: "Handles", write: "handles" }, { value: "overlapped", label: "Overlapped", write: "overlapped" }, { value: "direct", label: "Direct (no file cache)", write: "direct" }] },
  { key: "VICTORY_ASYNC_SUBMIT", target: "env", kind: "bool", title: "Submit frames on a separate thread", tip: "VICTORY_ASYNC_SUBMIT=1. Default off.", tiers: BOTH, group: "cpu", def: false, on: "1", off: "", experimental: true },
];

export function itemsFor(tier: Tier): Item[] {
  return ITEMS.filter((i) => i.tiers.includes(tier));
}

export function stored(adv: AdvancedSettings | undefined, item: Item): string | undefined {
  return adv?.[item.target]?.[item.key];
}

export function formatNumber(item: NumberItem, v: number): string {
  return item.decimals ? v.toFixed(item.decimals) : String(Math.round(v));
}

/** The value a control shows: what is stored, else the default. */
export function boolValue(adv: AdvancedSettings | undefined, item: BoolItem): boolean {
  const s = stored(adv, item);
  if (s === undefined) return item.def;
  return s === item.on;
}

export function enumValue(adv: AdvancedSettings | undefined, item: EnumItem): string {
  const s = stored(adv, item);
  if (s === undefined) return item.def;
  return item.options.find((o) => o.write === s)?.value ?? item.def;
}

export function numberValue(adv: AdvancedSettings | undefined, item: NumberItem): number | null {
  const s = stored(adv, item);
  if (s === undefined) return item.def;
  const n = Number(s);
  return Number.isFinite(n) ? n : item.def;
}

export function clampNumber(item: NumberItem, v: number): number {
  const c = Math.min(item.max, Math.max(item.min, v));
  return item.decimals ? Math.round(c * 1e6) / 1e6 : Math.round(c);
}

/**
 * Writes a choice. Switches equal to the build default are removed, so the build keeps its own default; a game
 * value is always written (the game keeps its settings.xml between runs, so the default has to be written back).
 */
export function apply(adv: AdvancedSettings, item: Item, value: boolean | string | number | null) {
  const map = adv[item.target];
  const put = (v: string | null) => {
    if (v === null) delete map[item.key];
    else map[item.key] = v;
  };
  if (item.kind === "bool") {
    const b = value as boolean;
    put(item.target === "env" && b === item.def ? null : b ? item.on : item.off);
  } else if (item.kind === "enum") {
    const o = item.options.find((x) => x.value === value);
    if (item.target === "game") put(o?.write ?? item.def);
    else put(o && o.value !== item.def ? o.write : null);
  } else {
    if (value === null) return put(null);
    const n = clampNumber(item, value as number);
    put(item.target === "env" && n === item.def ? null : formatNumber(item, n));
    if (item.also) for (const [k, v] of Object.entries(item.also)) adv.game[k] = v;
  }
}

/** Back to the default: switches are removed; game values are written back to the game's default. */
export function reset(adv: AdvancedSettings, item: Item) {
  if (item.target === "env") return void delete adv.env[item.key];
  apply(adv, item, item.def);
  if (item.kind === "number" && item.also) for (const k of Object.keys(item.also)) delete adv.game[k];
}

export function isChanged(adv: AdvancedSettings | undefined, item: Item): boolean {
  const s = stored(adv, item);
  if (s === undefined) return false;
  if (item.kind === "bool") return boolValue(adv, item) !== item.def;
  if (item.kind === "enum") return enumValue(adv, item) !== item.def;
  return numberValue(adv, item) !== item.def;
}

/** Quality / Performance presets for the game's options with the largest effect. */
export const PRESETS: { id: string; label: string; hint: string; values: Record<string, boolean | string | number> }[] = [
  {
    id: "quality",
    label: "Quality",
    hint: "Further detail, sharper skin, no motion blur, finer water",
    values: { lodScale: 1.5, grassLod: 1.2, decorationResolutionShift: 0, motionBlur: false, sharpenEnabled: true, sharpenIntensity: 1, waterReflectionResX: "1024", waterReflectionResY: "512", waterReflectionSSR: true },
  },
  {
    id: "balanced",
    label: "Game default",
    hint: "The game's own values",
    values: { lodScale: 1, grassLod: 0.8, decorationResolutionShift: 1, motionBlur: true, sharpenEnabled: true, sharpenIntensity: 1, waterReflectionResX: "512", waterReflectionResY: "256", waterReflectionSSR: true },
  },
  {
    id: "performance",
    label: "Performance",
    hint: "Shorter detail distance, less grass, simpler water",
    values: { lodScale: 0.8, grassLod: 0.5, decorationResolutionShift: 2, motionBlur: false, sharpenEnabled: true, sharpenIntensity: 0.6, waterReflectionResX: "256", waterReflectionResY: "128", waterReflectionSSR: false },
  },
];

export function applyPreset(adv: AdvancedSettings, preset: (typeof PRESETS)[number]) {
  for (const [key, v] of Object.entries(preset.values)) {
    const item = ITEMS.find((i) => i.key === key);
    if (item) apply(adv, item, v);
  }
}

export function emptyAdvanced(): AdvancedSettings {
  return { game: {}, env: {} };
}
