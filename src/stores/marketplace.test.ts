// The local .fvpack import (docs/coordination-1.0.80/03-local-fvpack-frontend.md): market_import starts the job,
// watch follows it, and a local re-enable goes through the job - never through market_install.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { useMarket } from "./marketplace";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@/lib/supabase", () => ({ supabase: null }));
vi.mock("@/lib/demo", () => ({ DEMO: false }));
vi.mock("@/services/api", () => ({ isTauri: true }));

const invokeMock = vi.mocked(invoke);
const calls = (cmd: string) => invokeMock.mock.calls.filter(([c]) => c === cmd);

/** Each command's answer; market_job's array is answered one entry per poll (the last one repeats), a function is called. */
function backend(answers: Record<string, unknown>) {
  invokeMock.mockImplementation(async (cmd: string) => {
    if (!(cmd in answers)) throw new Error(`unexpected command ${cmd}`);
    const a = answers[cmd];
    if (typeof a === "function") return (a as () => unknown)();
    if (cmd === "market_job" && Array.isArray(a)) return a.length > 1 ? a.shift() : a[0];
    return a;
  });
}

beforeEach(() => {
  // the store's sleep uses window.setTimeout; the node test environment has none
  vi.stubGlobal("window", globalThis);
  invokeMock.mockReset();
  useMarket.setState({ downloads: {}, local: {}, errors: {}, off: {}, adopted: {}, mods: [], items: [] });
});

afterEach(() => vi.unstubAllGlobals());

describe("local .fvpack import", () => {
  it("imports the picked file through market_import and follows its job", async () => {
    backend({
      market_import: "honda-civic",
      market_job: [{ step: "check", done: 1, total: 2 }, { step: "done" }],
      market_installed: [{ id: "honda-civic", version: "1.0", enabled: true, kind: "game", adopted: false, local: true, name: "Honda Civic" }],
    });
    await useMarket.getState().importPack("C:/packs/a.fvpack");
    expect(invokeMock).toHaveBeenCalledWith("market_import", { path: "C:/packs/a.fvpack" });
    const s = useMarket.getState();
    expect(s.downloads["honda-civic"]).toEqual({ state: "installed", version: "1.0" });
    expect(s.local["honda-civic"]?.name).toBe("Honda Civic");
    expect(s.errors["honda-civic"]).toBeUndefined();
  });

  it("keeps a failed job's message as the item's error and drops its download", async () => {
    backend({ market_import: "broken", market_job: { step: "error", message: "isn't the game file this item was made for" } });
    await useMarket.getState().importPack("C:/packs/b.fvpack");
    const s = useMarket.getState();
    expect(s.errors.broken).toBe("isn't the game file this item was made for");
    expect(s.downloads.broken).toBeUndefined();
  });

  it("passes a refused file up to the button", async () => {
    backend({
      market_import: () => {
        throw new Error("The download isn't a FurrVI pack.");
      },
    });
    await expect(useMarket.getState().importPack("C:/packs/c.txt")).rejects.toThrow("The download isn't a FurrVI pack.");
  });

  it("re-enables a local item by following the job, never through market_install", async () => {
    backend({
      market_set_enabled: "installing",
      market_job: [{ step: "patch", done: 1, total: 2 }, { step: "done" }],
      market_installed: [{ id: "local-a", version: "2.0", enabled: true, kind: "game", adopted: false, local: true }],
    });
    useMarket.setState({ local: { "local-a": { id: "local-a", name: "Local A", version: "2.0", kind: "game", sha256: "", size: 0 } }, off: { "local-a": true } });
    await useMarket.getState().setEnabled("local-a", true);
    expect(calls("market_install")).toHaveLength(0);
    expect(calls("market_job").length).toBeGreaterThan(0);
    expect(useMarket.getState().downloads["local-a"]).toEqual({ state: "installed", version: "2.0" });
  });

  it("starts a local re-enable with market_local_enable when the backend answers so", async () => {
    backend({ market_set_enabled: "local", market_local_enable: null, market_job: { step: "done" }, market_installed: [] });
    await useMarket.getState().setEnabled("local-b", true);
    expect(calls("market_local_enable")).toHaveLength(1);
    expect(calls("market_install")).toHaveLength(0);
  });

  it("fills local packs from market_installed", async () => {
    backend({
      market_installed: [
        { id: "local-c", version: "3.1", enabled: true, kind: "game", adopted: false, local: true, name: "Local C" },
        { id: "market-c", version: "1.0", enabled: true, kind: "game", adopted: false, local: false },
      ],
    });
    await useMarket.getState().loadInstalled();
    const s = useMarket.getState();
    expect(s.local["local-c"]).toMatchObject({ id: "local-c", name: "Local C", version: "3.1" });
    expect(s.local["market-c"]).toBeUndefined();
    expect(s.downloads["market-c"]).toEqual({ state: "installed", version: "1.0" });
  });
});
