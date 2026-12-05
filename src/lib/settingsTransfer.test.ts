import { describe, expect, it } from "vitest";
import { parseAstraSettings, parseMaxSettings, perPc } from "./settingsTransfer";

describe("MAX settings files", () => {
  it("keeps Darner settings and leaves out what belongs to one PC", () => {
    const m = parseMaxSettings(
      JSON.stringify({
        format: "furrvi-max-settings",
        version: 1,
        overrideSettings: true,
        fgCap: 80,
        settings: { DARNER_MENU_FPS: "60", darner_menu_dlss: "quality", DARNER_ADAPTER: "NVIDIA GeForce RTX 4090", DARNER_MNK_BINDINGS: String.raw`C:\Users\x\bindings.ini`, BAD: "1", DARNER_X: "a\nb" },
      }),
    );
    expect(m).toEqual({ overrideSettings: true, fgCap: 80, settings: { DARNER_MENU_FPS: "60", DARNER_MENU_DLSS: "quality" } });
  });
  it("refuses other files and clamps the cap", () => {
    expect(() => parseMaxSettings(JSON.stringify({ format: "furrvi-graphics-preset" }))).toThrow();
    expect(parseMaxSettings(JSON.stringify({ format: "furrvi-max-settings", fgCap: 5000 })).fgCap).toBe(1000);
  });
  it("tells per-PC values", () => {
    expect(perPc("DARNER_ADAPTER", "x")).toBe(true);
    expect(perPc("DARNER_CACHE", "%LOCALAPPDATA%\darner")).toBe(true);
    expect(perPc("DARNER_MENU_RES", "1080to1440")).toBe(false);
  });
});

describe("ASTRA settings files", () => {
  it("keeps larp's choices and leaves out paths and bad values", () => {
    const a = parseAstraSettings(
      JSON.stringify({
        format: "furrvi-astra-settings",
        version: 1,
        settings: { rt: true, frameGeneration: "3x", upscalerScale: "0.667", resolution: "2560x1440", frameRate: 40, sharpening: "0.3", reflex: "turbo", exe: String.raw`C:\larp\larp.exe`, root: "D:/x",frameRate2: 1 },
      }),
    );
    expect(a).toEqual({ rt: true, frameGeneration: "3x", upscalerScale: "0.667", resolution: "2560x1440", frameRate: 40, sharpening: "0.3" });
  });
  it("refuses another file", () => {
    expect(() => parseAstraSettings(JSON.stringify({ format: "furrvi-max-settings", settings: {} }))).toThrow();
  });
});
