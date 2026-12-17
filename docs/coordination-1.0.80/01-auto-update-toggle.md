# 01 · Auto-update toggle (Settings → Updates)

Gates the automatic check (TierBuilds.tsx:470-498: 6 s after start, then every CHECK_EVERY_MS = 30 min, :451), both update dialogs (:500-533, :535-583) and the MID/HIGH auto-download (:479-486). The manual "Check for updates" buttons stay (:356-358, :602-604), as do the on-mount checks when the panels open (:348-350, :590-592).

## 1. Persisted key: new `src/lib/autoUpdate.ts`

localStorage key `furrvi.autoUpdate` ("on" / "off", default on), like `furrvi.theme` (themes.ts:59) and `furrvi.language` (i18n.ts:66); the listener set + `useSyncExternalStore` mirrors the accent store (controls.tsx:27-35).

```ts
// src/lib/autoUpdate.ts (new)
import { useSyncExternalStore } from "react";
const KEY = "furrvi.autoUpdate";
const listeners = new Set<() => void>();
let cached: boolean | null = null;
const read = () => { try { return localStorage.getItem(KEY) !== "off"; } catch { return true; } };
export const autoUpdateEnabled = () => (cached ??= read());
export const subscribeAutoUpdate = (l: () => void) => { listeners.add(l); return () => void listeners.delete(l); };
export function setAutoUpdate(on: boolean) {
  cached = on;
  try { localStorage.setItem(KEY, on ? "on" : "off"); } catch { /* this session only */ }
  listeners.forEach((l) => l());
}
export const useAutoUpdate = () => useSyncExternalStore(subscribeAutoUpdate, autoUpdateEnabled);
```

## 2. TierBuilds.tsx

Imports, after TierBuilds.tsx:14 (`Switch` is exported at controls.tsx:57):

```diff
  import { tr } from "@/lib/i18n";
+ import { setAutoUpdate, useAutoUpdate } from "@/lib/autoUpdate";
+ import { Switch } from "@/components/ui/controls";
```

BuildUpdatePrompt (:461): add `const autoUpdates = useAutoUpdate();` after :467, then:

```diff
@@ TierBuilds.tsx:470-498
   useEffect(() => {
+    if (!autoUpdates) return;
     ...
-  }, []);
+  }, [autoUpdates]);
@@ TierBuilds.tsx:498-500
   }, [autoUpdates]);
+  if (!autoUpdates) return null;
   const launcherRel = launcher && ...
```

LauncherUpdatePanel (:587): add `const autoUpdates = useAutoUpdate();` after :588; the row goes after the Installed / Latest KVs (:606-612), before :613:

```diff
@@ TierBuilds.tsx:612
       </div>
+      <div className="flex items-center justify-between gap-3 border-t border-white/[0.06] py-2">
+        <div className="text-[clamp(12px,1.25vh,13.5px)] text-muted">{tr("Check for updates automatically")}</div>
+        <Switch label={tr("Check for updates automatically")} checked={autoUpdates} onChange={setAutoUpdate} />
+      </div>
       {rel?.newer && (
```

Also wrap the paragraph at TierBuilds.tsx:620-622 in `{autoUpdates && …}`: :621 says checks run at start and every 30 minutes.

`Switch` (controls.tsx:57-77) hides its own label from sight (:71-74); the row text names it, as in Settings.tsx:180 and :221. The panel is mounted at Settings.tsx:310.

## 3. i18n

Append one line to src/locales/keys.txt (1068 lines today) and to each of the 9 tables (fr, es, ar, pt-BR, ckb, de, lb, it, ru): i18n.test.ts:13-20 requires equal line counts; a missing key falls back to English (i18n.ts:109).

```
Check for updates automatically
```

## 4. Vitest tests: new src/lib/autoUpdate.test.ts

Matched by vite.config.ts:13 (`src/**/*.test.ts`, node environment, so localStorage is stubbed):

```ts
import { beforeEach, describe, expect, it, vi } from "vitest";
const store = new Map<string, string>();
vi.stubGlobal("localStorage", { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) });
describe("auto update preference", () => {
  beforeEach(() => { store.clear(); vi.resetModules(); }); // the module caches its value
  it("defaults to on and persists off", async () => {
    const a = await import("@/lib/autoUpdate");
    expect(a.autoUpdateEnabled()).toBe(true); a.setAutoUpdate(false);
    expect(store.get("furrvi.autoUpdate")).toBe("off");
  });
  it("notifies subscribers until unsubscribed", async () => {
    const a = await import("@/lib/autoUpdate");
    const seen: boolean[] = [];
    const off = a.subscribeAutoUpdate(() => seen.push(a.autoUpdateEnabled()));
    a.setAutoUpdate(false); a.setAutoUpdate(true);
    off(); a.setAutoUpdate(false);
    expect(seen).toEqual([false, true]);
  });
});
```
