// Graphics presets as JSON files (2026-11-29): import / export on the Graphics page, and the three built-in
// presets (low-end, mid-tier and high-end PC), which go through the same checks as an imported file.
//
// {
//   "format": "furrvi-graphics-preset", "version": 1,
//   "name": "High-end PC", "description": "…",
//   "tiers": {
//     "mid":  { "graphics": { "resolution": "1440p", … }, "advanced": { "game": { "lodScale": "1.500000" }, "env": {} } },
//     "high": { … }
//   }
// }
//
// Every part is optional except format, version and name. A tier's "graphics" is merged over the current
// settings; its "advanced" replaces that tier's Game and host settings. Unknown or out-of-range entries are left
// out with a warning; a file that isn't a FurrVI preset at all is refused.

import type { AdvancedSettings, AmbientMode, AppConfig, BakeSources, ConsoleProfile, GraphicsSettings, Resolution, Tier, Upscaler } from "@/types/api";
import { clampNumber, emptyAdvanced, formatNumber, ITEMS, type Item } from "@/lib/buildSettings";

export const PRESET_FORMAT = "furrvi-graphics-preset";
export const PRESET_VERSION = 1;
export const TIERS: Tier[] = ["mid", "high"];

/** The basic settings a preset carries (mouse settings are not graphics and stay out). */
export type PresetGraphics = Partial<Pick<GraphicsSettings, "resolution" | "customResolution" | "console" | "upscaler" | "frameGeneration" | "smoothMotion" | "rayTracing" | "ambientMode" | "ambientFloor" | "ambientStrength" | "bakeSources" | "framesInFlight" | "fsrQuality" | "fsrSharpen">>;

export interface PresetTier {
  graphics?: PresetGraphics;
  advanced?: AdvancedSettings;
}

export interface GraphicsPreset {
  format: typeof PRESET_FORMAT;
  version: number;
  name: string;
  description?: string;
  tiers: Partial<Record<Tier, PresetTier>>;
}

export interface ParsedPreset {
  preset: GraphicsPreset;
  /** entries left out, in plain words */
  warnings: string[];
}

const RESOLUTIONS: Resolution[] = ["720p", "1080p", "1440p", "custom"];
const CONSOLES: ConsoleProfile[] = ["series-s", "series-x"];
const AMBIENT: AmbientMode[] = ["Constant", "Estimate", "Off"];
const BAKE: BakeSources[] = ["Off", "Count", "Upload"];
/** MID uses the game's FSR; HIGH is DLSS-only. */
const UPSCALERS: Record<Tier, Upscaler[]> = {
  mid: ["fsr-off", "fsr-quality", "fsr-balanced", "fsr-performance"],
  high: ["dlss-quality", "dlss-balanced", "dlss-performance"],
};

type Check = (v: unknown) => unknown | undefined;
const oneOf = <T extends string>(list: readonly T[]): Check => (v) => (typeof v === "string" && (list as readonly string[]).includes(v) ? v : undefined);
const bool: Check = (v) => (typeof v === "boolean" ? v : undefined);
const num = (min: number, max: number, int = false): Check => (v) =>
  typeof v === "number" && Number.isFinite(v) && v >= min && v <= max && (!int || Number.isInteger(v)) ? v : undefined;
/** "WIDTHxHEIGHT", the same limits the launcher keeps a custom resolution to. */
const resolutionSize: Check = (v) => {
  if (typeof v !== "string") return undefined;
  const m = v.trim().toLowerCase().match(/^(\d{3,5})x(\d{3,5})$/);
  if (!m) return undefined;
  const [w, h] = [Number(m[1]), Number(m[2])];
  return w >= 320 && w <= 7680 && h >= 240 && h <= 4320 ? `${w}x${h}` : undefined;
};

function graphicsChecks(tier: Tier): Record<keyof PresetGraphics, Check> {
  return {
    resolution: oneOf(RESOLUTIONS),
    customResolution: resolutionSize,
    console: oneOf(CONSOLES),
    upscaler: oneOf(UPSCALERS[tier]),
    frameGeneration: bool,
    smoothMotion: bool,
    rayTracing: bool,
    ambientMode: oneOf(AMBIENT),
    ambientFloor: num(0, 1),
    ambientStrength: num(0, 1),
    bakeSources: oneOf(BAKE),
    framesInFlight: num(1, 2, true),
    fsrQuality: num(0, 4, true),
    fsrSharpen: num(0, 1),
  };
}

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);

/** The value as the launcher stores it, or undefined when the item does not take it. */
export function normalizeItemValue(item: Item, raw: unknown): string | undefined {
  if (item.kind === "bool") {
    if (item.target === "game" && typeof raw === "boolean") return raw ? item.on : item.off;
    return typeof raw === "string" && (raw === item.on || raw === item.off) ? raw : undefined;
  }
  if (item.kind === "enum") {
    const s = typeof raw === "number" ? String(raw) : raw;
    return typeof s === "string" && item.options.some((o) => o.write !== null && o.write === s) ? s : undefined;
  }
  const n = typeof raw === "number" ? raw : typeof raw === "string" && raw.trim() !== "" ? Number(raw) : NaN;
  if (!Number.isFinite(n) || n < item.min || n > item.max) return undefined;
  return formatNumber(item, clampNumber(item, n));
}

/** the game's "manually changed" flags written along with a value */
const ALSO = new Map(ITEMS.flatMap((i) => (i.kind === "number" && i.also ? Object.entries(i.also) : [])));

function parseAdvanced(tier: Tier, raw: unknown, warn: (s: string) => void): AdvancedSettings {
  const out = emptyAdvanced();
  if (!isObject(raw)) {
    warn(`${tier.toUpperCase()}: "advanced" is not an object`);
    return out;
  }
  for (const target of ["game", "env"] as const) {
    const part = raw[target];
    if (part === undefined) continue;
    if (!isObject(part)) {
      warn(`${tier.toUpperCase()}: advanced.${target} is not an object`);
      continue;
    }
    for (const [key, value] of Object.entries(part)) {
      if (target === "game" && ALSO.has(key)) {
        if (value === ALSO.get(key) || value === true) out.game[key] = ALSO.get(key)!;
        continue;
      }
      const item = ITEMS.find((i) => i.key === key && i.target === target);
      if (!item) {
        warn(`${tier.toUpperCase()}: ${key} is not a setting FurrVI offers`);
        continue;
      }
      if (!item.tiers.includes(tier)) {
        warn(`${tier.toUpperCase()}: ${key} is for ${item.tiers.map((t) => t.toUpperCase()).join(" / ")} only`);
        continue;
      }
      const v = normalizeItemValue(item, value);
      if (v === undefined) warn(`${tier.toUpperCase()}: ${key} = ${JSON.stringify(value)} is not a value it takes`);
      else out[target][key] = v;
    }
  }
  return out;
}

/** Reads a preset file's text. Throws when it isn't a FurrVI graphics preset; skips (with a warning) what doesn't fit. */
export function parsePreset(text: string): ParsedPreset {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (e) {
    throw new Error(`Not valid JSON: ${e instanceof Error ? e.message : String(e)}`);
  }
  if (!isObject(raw) || raw.format !== PRESET_FORMAT) throw new Error(`Not a FurrVI graphics preset (its "format" must be "${PRESET_FORMAT}").`);
  if (typeof raw.version !== "number" || raw.version < 1) throw new Error('The preset has no valid "version".');
  if (raw.version > PRESET_VERSION) throw new Error(`The preset is version ${raw.version}; this launcher reads up to version ${PRESET_VERSION}. Update the launcher.`);
  const name = typeof raw.name === "string" ? raw.name.trim().slice(0, 80) : "";
  if (!name) throw new Error('The preset has no "name".');
  if (!isObject(raw.tiers)) throw new Error('The preset has no "tiers" (an object with "mid" and/or "high").');

  const warnings: string[] = [];
  const warn = (s: string) => warnings.push(s);
  const preset: GraphicsPreset = { format: PRESET_FORMAT, version: PRESET_VERSION, name, tiers: {} };
  if (typeof raw.description === "string" && raw.description.trim()) preset.description = raw.description.trim().slice(0, 300);

  for (const [key, value] of Object.entries(raw.tiers)) {
    if (!TIERS.includes(key as Tier)) {
      warn(`"${key}" is not a build (mid or high)`);
      continue;
    }
    const tier = key as Tier;
    if (!isObject(value)) {
      warn(`${tier.toUpperCase()} is not an object`);
      continue;
    }
    const t: PresetTier = {};
    if (value.graphics !== undefined) {
      if (!isObject(value.graphics)) warn(`${tier.toUpperCase()}: "graphics" is not an object`);
      else {
        const checks = graphicsChecks(tier);
        const g: Record<string, unknown> = {};
        for (const [k, v] of Object.entries(value.graphics)) {
          const check = checks[k as keyof PresetGraphics];
          if (!check) warn(`${tier.toUpperCase()}: ${k} is not a graphics setting presets carry`);
          else if (check(v) === undefined) warn(`${tier.toUpperCase()}: ${k} = ${JSON.stringify(v)} is not a value it takes`);
          else g[k] = v;
        }
        t.graphics = g as PresetGraphics;
      }
    }
    if (value.advanced !== undefined) t.advanced = parseAdvanced(tier, value.advanced, warn);
    for (const k of Object.keys(value)) if (k !== "graphics" && k !== "advanced") warn(`${tier.toUpperCase()}: "${k}" is not part of a preset`);
    preset.tiers[tier] = t;
  }
  if (!preset.tiers.mid && !preset.tiers.high) throw new Error("The preset has settings for neither MID nor HIGH.");
  return { preset, warnings };
}

/** Puts a checked preset into the config: graphics merged over the current ones, advanced settings replaced. */
export function applyGraphicsPreset(c: AppConfig, preset: GraphicsPreset, only?: Tier) {
  for (const tier of TIERS) {
    const t = preset.tiers[tier];
    if (!t || (only && only !== tier)) continue;
    if (t.graphics) Object.assign(c.graphics[tier], t.graphics);
    if (t.advanced) {
      c.advanced ??= { mid: emptyAdvanced(), high: emptyAdvanced() };
      c.advanced[tier] = { game: { ...t.advanced.game }, env: { ...t.advanced.env } };
    }
  }
}

/** The current settings of the chosen builds as a preset file's text. */
export function exportGraphicsPreset(c: AppConfig, name: string, tiers: Tier[], description?: string): string {
  const preset: GraphicsPreset = { format: PRESET_FORMAT, version: PRESET_VERSION, name, tiers: {} };
  if (description) preset.description = description;
  for (const tier of tiers) {
    const g = c.graphics[tier];
    const keys = Object.keys(graphicsChecks(tier)) as (keyof PresetGraphics)[];
    const graphics = Object.fromEntries(keys.filter((k) => graphicsChecks(tier)[k](g[k]) !== undefined).map((k) => [k, g[k]])) as PresetGraphics;
    const adv = c.advanced?.[tier] ?? emptyAdvanced();
    preset.tiers[tier] = { graphics, advanced: { game: { ...adv.game }, env: { ...adv.env } } };
  }
  return JSON.stringify(preset, null, 2) + "\n";
}
