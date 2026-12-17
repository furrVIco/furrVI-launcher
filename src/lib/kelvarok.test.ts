import { describe, expect, it } from "vitest";
import { boolPair, byGroup, isOn, kelvarokBadge, kelvarokDir, newer, numberBounds, presetDiffCount, settingValue, versionParts } from "@/lib/kelvarok";
import type { KelvarokSetting } from "@/types/api";

const setting = (over: Partial<KelvarokSetting> & { key: string }): KelvarokSetting => ({
  label: over.key,
  group: "Picture",
  kind: "select",
  value: null,
  default: null,
  values: null,
  hint: null,
  ...over,
});

describe("version ordering", () => {
  it("reads Kelvarok's versions as number tuples", () => {
    expect(versionParts("0.3.1-test.46")).toEqual([0, 3, 1, 0, 46]);
    expect(versionParts("v0.3.1")).toEqual([0, 3, 1]);
    expect(versionParts("1.0")).toEqual([1, 0]);
  });

  it("compares by number, not by text", () => {
    expect(newer("0.3.1-test.46", "0.3.1-test.45")).toBe(true);
    expect(newer("0.3.2", "0.3.1-test.46")).toBe(true);
    expect(newer("0.3.10", "0.3.9")).toBe(true);
    expect(newer("0.3.1-test.46", "0.3.1-test.46")).toBe(false);
    expect(newer("0.3.0", "0.3.1")).toBe(false);
  });
});

describe("the card's badge", () => {
  it("is not-downloaded without a build", () => {
    expect(kelvarokBadge(null, "0.3.1-test.46")).toBe("not-downloaded");
    expect(kelvarokBadge(undefined, null)).toBe("not-downloaded");
    expect(kelvarokBadge("", "0.3.1-test.46")).toBe("not-downloaded");
  });

  it("is update only when the latest is newer", () => {
    expect(kelvarokBadge("0.3.1-test.46", "0.3.1-test.47")).toBe("update");
    expect(kelvarokBadge("0.3.1-test.46", "0.3.1-test.46")).toBe("up-to-date");
    expect(kelvarokBadge("0.3.2", "0.3.1-test.46")).toBe("up-to-date");
    // the latest is not known yet (the menu was never opened): an installed build is assumed current
    expect(kelvarokBadge("0.3.1-test.46", null)).toBe("up-to-date");
  });
});

describe("KELVAROK's build folder", () => {
  it("prefers the builds folder from Settings → Paths", () => {
    expect(kelvarokDir("D:\\builds", "C:\\Users\\me\\AppData\\Local")).toBe("D:\\builds\\kelvarok");
    expect(kelvarokDir("D:\\builds\\", "C:\\Users\\me\\AppData\\Local")).toBe("D:\\builds\\kelvarok");
    expect(kelvarokDir("D:/builds/", null)).toBe("D:/builds\\kelvarok");
  });

  it("falls back to %LOCALAPPDATA%\\FurrVI\\kelvarok", () => {
    expect(kelvarokDir(null, "C:\\Users\\me\\AppData\\Local")).toBe("C:\\Users\\me\\AppData\\Local\\FurrVI\\kelvarok");
    expect(kelvarokDir("  ", "C:\\Users\\me\\AppData\\Local\\")).toBe("C:\\Users\\me\\AppData\\Local\\FurrVI\\kelvarok");
  });

  it("is null when neither folder is known", () => {
    expect(kelvarokDir(null, null)).toBeNull();
    expect(kelvarokDir("", "")).toBeNull();
  });
});

describe("settings values", () => {
  it("shows the saved value, else the file's, else the default", () => {
    const s = setting({ key: "taa", value: "1", default: "0" });
    expect(settingValue(s, { taa: "2x" })).toBe("2x");
    expect(settingValue(s, {})).toBe("1");
    expect(settingValue(s, undefined)).toBe("1");
    expect(settingValue(setting({ key: "gamma", default: "10" }), {})).toBe("10");
    expect(settingValue(setting({ key: "none" }), {})).toBe("");
  });

  it("reads bools however the catalogue spells them", () => {
    expect(isOn("on")).toBe(true);
    expect(isOn("TRUE")).toBe(true);
    expect(isOn("1")).toBe(true);
    expect(isOn("off")).toBe(false);
    expect(isOn("")).toBe(false);
    expect(isOn(null)).toBe(false);
    expect(boolPair(setting({ key: "b", values: [["off", "Off"], ["on", "On"]] }))).toEqual(["on", "off"]);
    expect(boolPair(setting({ key: "b", values: [["0", "No"], ["1", "Yes"]] }))).toEqual(["1", "0"]);
    expect(boolPair(setting({ key: "b" }))).toEqual(["on", "off"]);
  });

  it("makes slider bounds from the catalogue's numbers, when it has two or more", () => {
    const s = setting({ key: "n", kind: "number", values: [["0.5", "0.5"], ["0.75", "0.75"], ["1", "1"]] });
    expect(numberBounds(s)).toEqual({ min: 0.5, max: 1, step: 0.25 });
    expect(numberBounds(setting({ key: "n", kind: "number", values: [["60", "60"]] }))).toBeNull();
    expect(numberBounds(setting({ key: "n", kind: "number" }))).toBeNull();
  });
});

describe("the preset diff count", () => {
  const catalogue = [
    setting({ key: "taa", default: "on" }),
    setting({ key: "frame_rate", default: "60" }),
    setting({ key: "gamma", default: null }),
  ];

  it("counts what the form shows against the defaults", () => {
    expect(presetDiffCount(catalogue, {})).toBe(0);
    expect(presetDiffCount(catalogue, { taa: "off" })).toBe(1);
    expect(presetDiffCount(catalogue, { taa: "off", frame_rate: "30" })).toBe(2);
    // a setting with no value and no default has nothing to differ from
    expect(presetDiffCount(catalogue, { gamma: "12" })).toBe(0);
    // keys the catalogue doesn't list are not counted
    expect(presetDiffCount(catalogue, { bogus: "1" })).toBe(0);
  });

  it("counts against a preset, a key it leaves out keeping its default", () => {
    expect(presetDiffCount(catalogue, {}, { taa: "off" })).toBe(1);
    expect(presetDiffCount(catalogue, { taa: "off" }, { taa: "off" })).toBe(0);
    expect(presetDiffCount(catalogue, { taa: "off", frame_rate: "30" }, { taa: "off" })).toBe(1);
  });

  it("counts the file's value as the current one", () => {
    const c = [setting({ key: "quality", value: "high", default: "low" })];
    // the file says high, the default is low
    expect(presetDiffCount(c, {})).toBe(1);
    expect(presetDiffCount(c, {}, { quality: "high" })).toBe(0);
    // a saved value wins over the file's
    expect(presetDiffCount(c, { quality: "low" }, { quality: "high" })).toBe(1);
  });
});

describe("grouping the catalogue", () => {
  it("keeps the catalogue's order and one entry per group", () => {
    const c = [
      setting({ key: "a", group: "Picture" }),
      setting({ key: "b", group: "Upscaling" }),
      setting({ key: "c", group: "Picture" }),
    ];
    const groups = byGroup(c);
    expect(groups.map(([g]) => g)).toEqual(["Picture", "Upscaling"]);
    expect(groups[0][1].map((s) => s.key)).toEqual(["a", "c"]);
    expect(byGroup([])).toEqual([]);
  });
});
