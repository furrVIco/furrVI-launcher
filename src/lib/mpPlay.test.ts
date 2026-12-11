import { beforeEach, describe, expect, it, vi } from "vitest";

// The squad's build list and Play for the larp cards (ASTRA / POTATO), with the launcher's backend stubbed.
const invoke = vi.fn();
const larp: Record<string, { exeOk: boolean; prefs: { selected: boolean } } | null> = { astra: null, potato: null };
const refreshes: string[] = [];

vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock("@/services/api", () => ({
  isTauri: true,
  api: {
    customList: async () => [],
    mpProfileSet: async () => undefined,
    mpInstall: async () => "installed",
    mpSetServer: async () => undefined,
    mpAutoconnect: async () => undefined,
  },
}));
vi.mock("@/stores/app", () => ({
  useApp: { getState: () => ({ hardware: null, config: { selectedTier: "mid", trainer: { enabled: true } }, runtime: { running: false }, refreshRuntime: async () => undefined }) },
}));
vi.mock("@/components/launcher/Darner", () => ({ useDarner: { getState: () => ({ info: { exeOk: false, prefs: { selected: false } }, refresh: async () => undefined }) } }));
vi.mock("@/components/launcher/GameControls", () => ({ launchNow: async () => undefined }));
vi.mock("@/components/launcher/Astra", () => ({
  EDITIONS: { astra: { label: "ASTRA" }, potato: { label: "POTATO" } },
  storeOf: (e: string) => ({
    getState: () => ({
      info: larp[e],
      refresh: async () => {
        refreshes.push(e);
        larp[e] ??= { exeOk: false, prefs: { selected: false } };
      },
    }),
  }),
}));

const { buildOptions, matchBuild, playOn } = await import("./mpPlay");

beforeEach(() => {
  invoke.mockReset().mockResolvedValue("log");
  refreshes.length = 0;
  larp.astra = null;
  larp.potato = null;
});

describe("larp cards in multiplayer", () => {
  it("lists ASTRA when it is installed, reading the card first", async () => {
    larp.astra = { exeOk: true, prefs: { selected: false } };
    const o = await buildOptions();
    expect(o).toContainEqual({ value: "astra", label: "ASTRA" });
    // POTATO wasn't read yet: asked, and not installed
    expect(refreshes).toEqual(["potato"]);
    expect(o.some((x) => x.value === "potato")).toBe(false);
  });

  it("leaves ASTRA out when its larp.exe is missing", async () => {
    larp.astra = { exeOk: false, prefs: { selected: false } };
    expect((await buildOptions()).some((x) => x.value === "astra")).toBe(false);
  });

  it("falls back to the ASTRA picked on Home", async () => {
    larp.astra = { exeOk: true, prefs: { selected: true } };
    const o = await buildOptions();
    expect(matchBuild(o, "custom:nope", "Nope").value).toBe("astra");
  });

  it("starts ASTRA with the card's own launch", async () => {
    larp.astra = { exeOk: true, prefs: { selected: false } };
    await playOn("100.64.0.1:7777", { value: "astra", label: "ASTRA" }, "furr", "lucia");
    expect(invoke).toHaveBeenCalledWith("astra_launch", { edition: "astra" });
  });
});
