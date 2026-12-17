// The auto-update preference: on unless the stored value is "off", persisted, and pushed to subscribers.
import { beforeEach, describe, expect, it, vi } from "vitest";

const store = new Map<string, string>();
vi.stubGlobal("localStorage", {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
});

describe("auto update preference", () => {
  beforeEach(() => {
    store.clear();
    vi.resetModules(); // the module caches its value
  });

  it("defaults to on and persists off", async () => {
    const a = await import("@/lib/autoUpdate");
    expect(a.autoUpdateEnabled()).toBe(true);
    a.setAutoUpdate(false);
    expect(store.get("furrvi.autoUpdate")).toBe("off");
  });

  it("notifies subscribers until unsubscribed", async () => {
    const a = await import("@/lib/autoUpdate");
    const seen: boolean[] = [];
    const off = a.subscribeAutoUpdate(() => seen.push(a.autoUpdateEnabled()));
    a.setAutoUpdate(false);
    a.setAutoUpdate(true);
    off();
    a.setAutoUpdate(false);
    expect(seen).toEqual([false, true]);
  });
});
