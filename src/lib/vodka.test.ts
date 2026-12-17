import { describe, expect, it } from "vitest";
import { newer, vodkaBadge, vodkaDir, versionParts } from "@/lib/vodka";

describe("version ordering", () => {
  it("reads versions as number tuples", () => {
    expect(versionParts("v1.2.10")).toEqual([1, 2, 10]);
    expect(versionParts("0.7.6")).toEqual([0, 7, 6]);
    expect(versionParts("0.7.6.0")).toEqual([0, 7, 6, 0]);
    expect(versionParts("1.0-beta")).toEqual([1, 0, 0]);
  });

  it("compares by number, not by text", () => {
    // 10 > 9 as numbers, though "10" < "9" as text
    expect(newer("v1.2.10", "1.2.9")).toBe(true);
    expect(newer("1.2.9", "1.2.10")).toBe(false);
    expect(newer("0.7.6", "0.7.6")).toBe(false);
    expect(newer("0.7.5", "0.7.6")).toBe(false);
    expect(newer("1.0", "0.9.9")).toBe(true);
    // a missing part counts as 0
    expect(newer("1.2", "1.2.0")).toBe(false);
    expect(newer("1.2.1", "1.2")).toBe(true);
  });
});

describe("the card's badge", () => {
  it("is not-downloaded without a build", () => {
    expect(vodkaBadge(null, "0.7.6")).toBe("not-downloaded");
    expect(vodkaBadge(undefined, null)).toBe("not-downloaded");
    expect(vodkaBadge("", "0.7.6")).toBe("not-downloaded");
  });

  it("is update only when the latest is newer", () => {
    expect(vodkaBadge("0.7.6", "v0.7.7")).toBe("update");
    expect(vodkaBadge("0.7.6", "0.7.6")).toBe("up-to-date");
    expect(vodkaBadge("0.7.7", "0.7.6")).toBe("up-to-date");
    // the latest is not known yet (the menu was never opened): an installed build is assumed current
    expect(vodkaBadge("0.7.6", null)).toBe("up-to-date");
  });
});

describe("VODKA's build folder", () => {
  it("prefers the builds folder from Settings → Paths", () => {
    expect(vodkaDir("D:\\builds", "C:\\Users\\me\\AppData\\Local")).toBe("D:\\builds\\vodka");
    // a trailing separator is not doubled
    expect(vodkaDir("D:\\builds\\", "C:\\Users\\me\\AppData\\Local")).toBe("D:\\builds\\vodka");
    expect(vodkaDir("D:/builds/", null)).toBe("D:/builds\\vodka");
  });

  it("falls back to %LOCALAPPDATA%\\FurrVI\\vodka", () => {
    expect(vodkaDir(null, "C:\\Users\\me\\AppData\\Local")).toBe("C:\\Users\\me\\AppData\\Local\\FurrVI\\vodka");
    expect(vodkaDir("  ", "C:\\Users\\me\\AppData\\Local\\")).toBe("C:\\Users\\me\\AppData\\Local\\FurrVI\\vodka");
    expect(vodkaDir(undefined, "C:\\Users\\me\\AppData\\Local")).toBe("C:\\Users\\me\\AppData\\Local\\FurrVI\\vodka");
  });

  it("is null when neither folder is known", () => {
    expect(vodkaDir(null, null)).toBeNull();
    expect(vodkaDir("", "")).toBeNull();
    expect(vodkaDir(undefined, undefined)).toBeNull();
  });
});
