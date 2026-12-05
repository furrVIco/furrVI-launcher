// Import / export of one build's settings from its card's ⋯ menu (MID, HIGH, MAX, ASTRA).
// MID / HIGH: a graphics preset file (the Graphics page's Presets format) holding that build only; a file made for the
// other build is taken as this one's. MAX: Darner's settings, Override and the FPS cap (never paths, which differ per PC).
import type { Tier } from "@/types/api";
import { api, isTauri } from "@/services/api";
import { useApp } from "@/stores/app";
import { applyGraphicsPreset, exportGraphicsPreset, parsePreset } from "@/lib/graphicsPresets";
import { tierLabel } from "@/lib/format";
import { tr } from "@/lib/i18n";

const errText = (e: unknown) => String(e instanceof Error ? e.message : e);
const toast = (t: Parameters<ReturnType<typeof useApp.getState>["toast"]>[0]) => useApp.getState().toast(t);

async function pickOpen(title: string): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ title, multiple: false, filters: [{ name: tr("FurrVI settings"), extensions: ["json"] }] });
  return typeof r === "string" ? r : null;
}

async function pickSave(title: string, defaultPath: string): Promise<string | null> {
  if (!isTauri) return null;
  const { save } = await import("@tauri-apps/plugin-dialog");
  const r = await save({ title, defaultPath, filters: [{ name: tr("FurrVI settings"), extensions: ["json"] }] });
  return typeof r === "string" ? r : null;
}

export async function exportTierSettings(tier: Tier) {
  try {
    const path = await pickSave(tr("Export {0} settings", tierLabel(tier)), `furrvi-${tier}-settings.json`);
    if (!path) return;
    await api.presetWrite(path, exportGraphicsPreset(useApp.getState().config!, `FurrVI ${tierLabel(tier)} settings`, [tier]));
    toast({ kind: "ok", title: tr("{0} settings exported", tierLabel(tier)), body: path });
  } catch (e) {
    toast({ kind: "error", title: tr("Settings not exported"), body: errText(e) });
  }
}

export async function importTierSettings(tier: Tier) {
  try {
    const path = await pickOpen(tr("Import {0} settings", tierLabel(tier)));
    if (!path) return;
    const { preset, warnings } = parsePreset(await api.presetRead(path));
    // a file for the other build: its settings for this one
    if (!preset.tiers[tier]) {
      const other = preset.tiers[tier === "mid" ? "high" : "mid"];
      if (!other) throw new Error(tr("The file holds no MID or HIGH settings."));
      preset.tiers[tier] = other;
    }
    useApp.getState().update((c) => applyGraphicsPreset(c, preset, tier));
    toast({
      kind: warnings.length ? "warn" : "ok",
      title: tr("{0} settings imported", tierLabel(tier)),
      body: warnings.length ? tr("Left out: {0}", warnings.join("; ")) : path,
    });
  } catch (e) {
    toast({ kind: "error", title: tr("Settings not imported"), body: errText(e) });
  }
}

const MAX_FORMAT = "furrvi-max-settings";

/** Settings that belong to one PC: the graphics card's name and anything naming a file or folder. */
export function perPc(key: string, value: string) {
  const v = value.trim();
  return key === "DARNER_ADAPTER" || /^[A-Za-z]:[\\/]/.test(v) || v.startsWith("\\\\") || /%[A-Za-z]+%/.test(v);
}
const portable = (settings: Record<string, string>) => Object.fromEntries(Object.entries(settings).filter(([k, v]) => !perPc(k, v)));

interface MaxPrefs {
  overrideSettings: boolean;
  settings: Record<string, string>;
  fgCap: number;
}

export async function exportMaxSettings(prefs: MaxPrefs) {
  try {
    const path = await pickSave(tr("Export {0} settings", "MAX"), "furrvi-max-settings.json");
    if (!path) return;
    const file = { format: MAX_FORMAT, version: 1, overrideSettings: prefs.overrideSettings, fgCap: prefs.fgCap || 0, settings: portable(prefs.settings) };
    await api.presetWrite(path, JSON.stringify(file, null, 2) + "\n");
    toast({ kind: "ok", title: tr("{0} settings exported", "MAX"), body: path });
  } catch (e) {
    toast({ kind: "error", title: tr("Settings not exported"), body: errText(e) });
  }
}

/** The MAX settings in a file, checked: DARNER_ names with one-line values, a cap from 0 to 1000. */
export function parseMaxSettings(text: string): MaxPrefs {
  const raw = JSON.parse(text) as Record<string, unknown>;
  if (raw?.format !== MAX_FORMAT) throw new Error(tr("Not a MAX settings file."));
  const settings: Record<string, string> = {};
  for (const [k, v] of Object.entries((raw.settings as Record<string, unknown>) ?? {})) {
    const key = k.trim().toUpperCase();
    if (/^DARNER_[A-Z0-9_]+$/.test(key) && typeof v === "string" && !/[\r\n]/.test(v) && !perPc(key, v)) settings[key] = v.trim();
  }
  const cap = Number(raw.fgCap);
  return { overrideSettings: raw.overrideSettings === true, settings, fgCap: Number.isFinite(cap) ? Math.max(0, Math.min(1000, Math.round(cap))) : 0 };
}

/** The file's MAX settings, or null when nothing was picked (errors are shown). */
export async function readMaxSettings(): Promise<MaxPrefs | null> {
  try {
    const path = await pickOpen(tr("Import {0} settings", "MAX"));
    if (!path) return null;
    return parseMaxSettings(await api.presetRead(path));
  } catch (e) {
    toast({ kind: "error", title: tr("Settings not imported"), body: errText(e) });
    return null;
  }
}

// ---- ASTRA (larp): its Options, never its paths (larp.exe, the game, the cache folder differ per PC) ----------

const ASTRA_FORMAT = "furrvi-astra-settings";
/** The ASTRA options a file carries, with what each may hold. */
const ASTRA_KEYS: Record<string, "bool" | "number" | RegExp> = {
  rt: "bool",
  frameGen: "bool",
  hdr: "bool",
  frameRate: "number",
  frameGeneration: /^(off|2x|3x|4x)$/,
  frameGenerator: /^(dlss|fsr)$/,
  upscaler: /^(dlss|fsr|off)$/,
  reflex: /^(off|on|boost)$/,
  controls: /^(mnk|pad|auto)$/,
  sharpening: /^(|0|1|0\.\d{1,3}|1\.0)$/,
  console: /^series-(s|x)$/,
  resolution: /^\d{3,5}x\d{3,5}$/,
  upscalerScale: /^(0(\.\d{1,3})?|1(\.0{1,3})?)$/,
};
export type AstraSettings = Partial<Record<keyof typeof ASTRA_KEYS, string | number | boolean>>;

export async function exportAstraSettings(prefs: Record<string, unknown>) {
  try {
    const path = await pickSave(tr("Export {0} settings", "ASTRA"), "furrvi-astra-settings.json");
    if (!path) return;
    const settings = Object.fromEntries(Object.keys(ASTRA_KEYS).filter((k) => k in prefs).map((k) => [k, prefs[k]]));
    await api.presetWrite(path, JSON.stringify({ format: ASTRA_FORMAT, version: 1, settings }, null, 2) + "\n");
    toast({ kind: "ok", title: tr("{0} settings exported", "ASTRA"), body: path });
  } catch (e) {
    toast({ kind: "error", title: tr("Settings not exported"), body: errText(e) });
  }
}

/** The ASTRA settings in a file, checked against larp's choices; anything else is left out. */
export function parseAstraSettings(text: string): AstraSettings {
  const raw = JSON.parse(text) as Record<string, unknown>;
  if (raw?.format !== ASTRA_FORMAT) throw new Error(tr("Not an ASTRA settings file."));
  const out: AstraSettings = {};
  for (const [k, v] of Object.entries((raw.settings as Record<string, unknown>) ?? {})) {
    const rule = ASTRA_KEYS[k];
    if (!rule) continue;
    if (rule === "bool" && typeof v === "boolean") out[k] = v;
    else if (rule === "number" && typeof v === "number" && [30, 40, 60].includes(v)) out[k] = v;
    else if (rule instanceof RegExp && typeof v === "string" && rule.test(v.trim())) out[k] = v.trim();
  }
  return out;
}

/** The file's ASTRA settings, or null when nothing was picked (errors are shown). */
export async function readAstraSettings(): Promise<AstraSettings | null> {
  try {
    const path = await pickOpen(tr("Import {0} settings", "ASTRA"));
    if (!path) return null;
    return parseAstraSettings(await api.presetRead(path));
  } catch (e) {
    toast({ kind: "error", title: tr("Settings not imported"), body: errText(e) });
    return null;
  }
}
