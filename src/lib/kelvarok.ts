// KELVAROK's pure logic, kept out of the card so it can be tested without React or Tauri
// (src/components/launcher/Kelvarok.tsx uses it; src-tauri/src/kelvarok.rs does the same on the Rust side).
import type { KelvarokSetting } from "@/types/api";

/** `0.3.1-test.46` → [0, 3, 1, 0, 46]; a part that is not a number counts as 0 (VODKA's ordering). */
export function versionParts(v: string): number[] {
  return v
    .replace(/^v/i, "")
    .split(/[.-]/)
    .map((x) => parseInt(x, 10) || 0);
}

/** a is a later version than b (the same ordering as VODKA's, for Kelvarok's `0.3.1-test.46` names). */
export function newer(a: string, b: string): boolean {
  const [x, y] = [versionParts(a), versionParts(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  }
  return false;
}

export type KelvarokBadge = "not-downloaded" | "up-to-date" | "update";

/**
 * The card's version badge: no build → not-downloaded; a newer release than the installed one → update;
 * else up-to-date (with no latest known yet, an installed build is assumed current).
 */
export function kelvarokBadge(version: string | null | undefined, latest: string | null | undefined): KelvarokBadge {
  if (!version) return "not-downloaded";
  return latest && newer(latest, version) ? "update" : "up-to-date";
}

/** base + parts, one backslash between them, whatever trailing separators base came with. */
function join(base: string, ...parts: string[]): string {
  return [base.replace(/[\\/]+$/, ""), ...parts].join("\\");
}

/**
 * Where KELVAROK's build lives: `<builds folder>\kelvarok`, else `%LOCALAPPDATA%\FurrVI\kelvarok`
 * (the same chain as src-tauri/src/kelvarok.rs; null when neither folder is known).
 */
export function kelvarokDir(buildsDir: string | null | undefined, localAppData: string | null | undefined): string | null {
  const builds = buildsDir?.trim();
  if (builds) return join(builds, "kelvarok");
  const local = localAppData?.trim();
  return local ? join(local, "FurrVI", "kelvarok") : null;
}

/** The value a row shows: what the player saved, else what Kelvarok's file has, else its default. */
export function settingValue(s: KelvarokSetting, saved: Record<string, string> | undefined): string {
  return saved?.[s.key] ?? s.value ?? s.default ?? "";
}

/** The values that mean on, however Kelvarok's catalogue spells them. */
const ON = new Set(["1", "on", "true", "yes", "enabled"]);

/** Whether a bool setting's value means on ("on", "true", "1", … as Kelvarok writes them). */
export function isOn(v: string | null | undefined): boolean {
  return v != null && ON.has(v.trim().toLowerCase());
}

/** A bool setting's [on, off] values, from its catalogue values when it has them. */
export function boolPair(s: KelvarokSetting): [string, string] {
  const values = (s.values ?? []).map(([v]) => v);
  const on = values.find((v) => ON.has(v.toLowerCase())) ?? "on";
  const off = values.find((v) => !ON.has(v.toLowerCase())) ?? "off";
  return [on, off];
}

export interface NumberBounds {
  min: number;
  max: number;
  step: number;
}

/**
 * A slider's bounds for a number setting: its catalogue values when they list two numbers or more
 * (else null, and the row uses a number box: the catalogue gives no range).
 */
export function numberBounds(s: KelvarokSetting): NumberBounds | null {
  const nums = [...new Set((s.values ?? []).map(([v]) => Number(v)).filter((n) => Number.isFinite(n)))].sort((a, b) => a - b);
  if (nums.length < 2) return null;
  const steps = nums.slice(1).map((n, i) => n - nums[i]).filter((n) => n > 0);
  const step = steps.length ? Math.min(...steps) : 1;
  return { min: nums[0], max: nums[nums.length - 1], step };
}

/**
 * How many settings differ from a preset (or from the catalogue's defaults when `preset` is null):
 * each setting's shown value against the preset's, a preset that leaves one out keeping its default.
 * Keys the catalogue doesn't list are not counted.
 */
export function presetDiffCount(catalogue: KelvarokSetting[], saved: Record<string, string> | undefined, preset?: Record<string, string> | null): number {
  let n = 0;
  for (const s of catalogue) {
    const now = settingValue(s, saved);
    const ref = preset ? (preset[s.key] ?? s.default ?? null) : (s.default ?? null);
    if (now !== "" && ref !== null && now !== ref) n += 1;
  }
  return n;
}

/** The catalogue's settings by their group, in the order the catalogue lists them. */
export function byGroup(catalogue: KelvarokSetting[]): [string, KelvarokSetting[]][] {
  const out: [string, KelvarokSetting[]][] = [];
  for (const s of catalogue) {
    const g = out.find(([name]) => name === s.group);
    if (g) g[1].push(s);
    else out.push([s.group, [s]]);
  }
  return out;
}
