// VODKA's pure logic, kept out of the card so it can be tested without React or Tauri
// (src/components/launcher/Vodka.tsx uses it; src-tauri/src/vodka.rs does the same on the Rust side).

/** `v1.2.10` → [1, 2, 10]; a part that is not a number counts as 0 (Darner's ordering). */
export function versionParts(v: string): number[] {
  return v
    .replace(/^v/i, "")
    .split(/[.-]/)
    .map((x) => parseInt(x, 10) || 0);
}

/** a is a later version than b (Darner.tsx's newer(), moved here so VODKA has its own copy). */
export function newer(a: string, b: string): boolean {
  const [x, y] = [versionParts(a), versionParts(b)];
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  }
  return false;
}

export type VodkaBadge = "not-downloaded" | "up-to-date" | "update";

/**
 * The card's version badge: no build → not-downloaded; a newer release than the installed one → update;
 * else up-to-date (with no latest known yet, an installed build is assumed current).
 */
export function vodkaBadge(version: string | null | undefined, latest: string | null | undefined): VodkaBadge {
  if (!version) return "not-downloaded";
  return latest && newer(latest, version) ? "update" : "up-to-date";
}

/** base + parts, one backslash between them, whatever trailing separators base came with. */
function join(base: string, ...parts: string[]): string {
  return [base.replace(/[\\/]+$/, ""), ...parts].join("\\");
}

/**
 * Where VODKA's build lives: `<builds folder>\vodka`, else `%LOCALAPPDATA%\FurrVI\vodka`
 * (the same chain as src-tauri/src/vodka.rs; null when neither folder is known).
 */
export function vodkaDir(buildsDir: string | null | undefined, localAppData: string | null | undefined): string | null {
  const builds = buildsDir?.trim();
  if (builds) return join(builds, "vodka");
  const local = localAppData?.trim();
  return local ? join(local, "FurrVI", "vodka") : null;
}
