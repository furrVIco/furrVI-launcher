import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { AppConfig } from "@/types/api";
import { DEFAULT_GRAPHICS } from "@/lib/defaults";
import { applyGraphicsPreset, exportGraphicsPreset, parsePreset } from "@/lib/graphicsPresets";
import { emptyAdvanced } from "@/lib/buildSettings";

const FILES = ["low-end-pc.json", "mid-tier-pc.json", "high-end-pc.json"];
const read = (f: string) => readFileSync(new URL(`../presets/${f}`, import.meta.url), "utf8");
const fresh = () => ({ graphics: structuredClone(DEFAULT_GRAPHICS), advanced: { mid: emptyAdvanced(), high: emptyAdvanced() } }) as unknown as AppConfig;

describe("built-in presets", () => {
  for (const f of FILES) {
    it(`${f} imports with no warnings and survives export → import`, () => {
      const { preset, warnings } = parsePreset(read(f));
      expect(warnings).toEqual([]);
      expect(preset.tiers.mid && preset.tiers.high).toBeTruthy();
      // nothing in the file was dropped: same number of entries after the checks
      const raw = JSON.parse(read(f));
      for (const t of ["mid", "high"] as const) {
        expect(Object.keys(preset.tiers[t]!.graphics!)).toEqual(Object.keys(raw.tiers[t].graphics));
        expect(preset.tiers[t]!.advanced).toEqual(raw.tiers[t].advanced);
      }
      const c = fresh();
      applyGraphicsPreset(c, preset);
      const again = parsePreset(exportGraphicsPreset(c, preset.name, ["mid", "high"]));
      expect(again.warnings).toEqual([]);
      for (const t of ["mid", "high"] as const) {
        expect(again.preset.tiers[t]!.advanced).toEqual(preset.tiers[t]!.advanced);
        expect(again.preset.tiers[t]!.graphics).toMatchObject(preset.tiers[t]!.graphics!);
      }
    });
  }
});

describe("parsePreset", () => {
  it("refuses what is not a preset", () => {
    expect(() => parsePreset("{")).toThrow(/JSON/);
    expect(() => parsePreset('{"format":"x"}')).toThrow(/format/);
    expect(() => parsePreset('{"format":"furrvi-graphics-preset","version":9,"name":"a","tiers":{}}')).toThrow(/version 9/);
    expect(() => parsePreset('{"format":"furrvi-graphics-preset","version":1,"name":"a","tiers":{}}')).toThrow(/neither/);
  });

  it("drops forbidden, unknown and out-of-range entries with warnings", () => {
    const { preset, warnings } = parsePreset(
      JSON.stringify({
        format: "furrvi-graphics-preset",
        version: 1,
        name: "t",
        tiers: {
          mid: {
            graphics: { upscaler: "dlss-quality", resolution: "1080p", mouseSensitivity: 2 },
            advanced: { game: { lodScale: 9, motionBlur: false, gamma: "15", bogus: "1" }, env: { VICTORY_WAVE_WIDE: "1", VICTORY_FAST_CORES: "3", VICTORY_WATER_LIGHT: "1" } },
          },
        },
      }),
    );
    expect(preset.tiers.mid!.graphics).toEqual({ resolution: "1080p" });
    expect(preset.tiers.mid!.advanced).toEqual({ game: { motionBlur: "false", gamma: "15" }, env: { VICTORY_FAST_CORES: "3" } });
    expect(warnings.join("\n")).toMatch(/upscaler/);
    expect(warnings.join("\n")).toMatch(/mouseSensitivity/);
    expect(warnings.join("\n")).toMatch(/lodScale = 9/);
    expect(warnings.join("\n")).toMatch(/WAVE_WIDE/);
    expect(warnings.join("\n")).toMatch(/WATER_LIGHT is for HIGH only/);
  });
});
