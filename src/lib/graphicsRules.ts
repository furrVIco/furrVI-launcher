import type { Capabilities, Upscaler } from "@/types/api";

import { tr } from "@/lib/i18n";
export interface Option<T extends string> {
  value: T;
  label: string;
  disabled?: boolean;
  hint?: string;
}

/** HIGH's `-Dlss quality|balanced|performance`. DLSS needs an RTX GPU. */
export function dlssOptions(caps: Capabilities | null): Option<Upscaler>[] {
  const hint = caps?.dlss ? undefined : tr("DLSS needs an NVIDIA RTX GPU");
  return (
    [
      { value: "dlss-quality", label: tr("DLSS Quality") },
      { value: "dlss-balanced", label: tr("DLSS Balanced") },
      { value: "dlss-performance", label: tr("DLSS Performance") },
    ] as Option<Upscaler>[]
  ).map((o) => ({ ...o, disabled: !caps?.dlss, hint }));
}

/** MID `-FsrQuality`: the game's own fsrQuality level. 2 is the seed's value. */
export const FSR_LEVELS = [0, 1, 2, 3, 4].map((n) => ({ value: String(n), label: n === 2 ? tr("2 (default)") : String(n) }));

export function smoothMotionAvailable(caps: Capabilities | null): { available: boolean; reason?: string } {
  if (!caps) return { available: false, reason: tr("Hardware not detected yet") };
  if (caps.linux) return { available: false, reason: tr("Not available on Linux (it uses Windows NVIDIA driver profiles)") };
  if (!caps.smoothMotion) return { available: false, reason: tr("Needs an NVIDIA RTX 40 or 50 series GPU") };
  return { available: true };
}

export const SERIES_X_WARNING =
  "Experimental: Series X causes severe stalls in the current builds (6–20 fps, a stall every frame).";
export const FG_NOTE = "Experimental: game frame generation is untested in these builds.";

export const BANDING_NOTICE =
  "Some launches may exhibit sky and outdoor color banding due to an upstream issue. Restarting the game fixes it.";
