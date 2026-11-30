import { describe, expect, it } from "vitest";
import type { Capabilities } from "@/types/api";
import { dlssOptions } from "./graphicsRules";
import { DEFAULT_GRAPHICS } from "./defaults";
import { gbFromMb, shortPath, timeAgo, yesNo } from "./format";

const rtx40: Capabilities = { rtx: true, rtxSource: "detected", highAllowed: true, dlss: true, smoothMotion: true, meetsMinimum: true };
const amd: Capabilities = { rtx: false, rtxSource: "detected", highAllowed: false, dlss: false, smoothMotion: false, meetsMinimum: true };

describe("graphics rules", () => {
  it("HIGH offers the three DLSS modes, only on RTX GPUs", () => {
    expect(dlssOptions(rtx40).map((o) => o.value)).toEqual(["dlss-quality", "dlss-balanced", "dlss-performance"]);
    expect(dlssOptions(rtx40).every((o) => !o.disabled)).toBe(true);
    expect(dlssOptions(amd).every((o) => o.disabled)).toBe(true);
    expect(dlssOptions(null).every((o) => o.disabled)).toBe(true);
  });

  it("defaults match the launcher scripts", () => {
    expect(DEFAULT_GRAPHICS.mid).toMatchObject({ ambientMode: "Constant", ambientFloor: 0.28, framesInFlight: 2 });
    expect(DEFAULT_GRAPHICS.high).toMatchObject({ resolution: "1080p", upscaler: "dlss-quality", mouseLook: false, mouseSensitivity: 1 });
  });
});

describe("format", () => {
  it("formats unknowns honestly", () => {
    expect(gbFromMb(null)).toBe("Unknown");
    expect(gbFromMb(24138)).toBe("24 GB");
    expect(yesNo(undefined)).toBe("Unknown");
    expect(timeAgo(null)).toBe("never");
    expect(timeAgo(new Date(Date.now() - 5 * 60000).toISOString())).toBe("5 min ago");
    expect(shortPath("C:\\a\\b\\c\\d\\e.log", 2)).toBe("C:\\…\\d\\e.log");
  });
});
