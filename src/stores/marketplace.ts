// Marketplace state: the catalog (from Supabase), starred items, gifts and installs. In the launcher an item with a
// pack really installs: a signed URL of the private market-packs bucket (signed only for an account that owns the
// item), then src-tauri/src/market.rs downloads it and patches the game. The website's preview (DEMO) and items
// without a pack in a browser keep the simulated download.
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { isTauri } from "@/services/api";
import { fetchMarket, type MarketItem } from "@/lib/marketplace";
import { supabase } from "@/lib/supabase";
import { DEMO } from "@/lib/demo";

/** A gift waiting for me (supabase/migrations/20261207020000_market_gifts.sql) */
export interface MarketGift {
  id: number;
  itemId: string;
  note: string | null;
  sentAt: string;
  from: { id: string; username: string; displayName: string; avatarUrl: string | null };
}

/** A gift the FurrVI account sent */
export interface SentGift {
  id: number;
  itemId: string;
  status: "pending" | "accepted" | "declined";
  sentAt: string;
  to: { id: string; username: string; displayName: string };
}

/** What this account may install: the FurrVI account everything, anyone else the items they accepted as gifts. */
export interface MarketAccess {
  admin: boolean;
  owned: string[];
  gifts: MarketGift[];
  sent: SentGift[];
}

const NO_ACCESS: MarketAccess = { admin: false, owned: [], gifts: [], sent: [] };

// the website's preview: one item owned and a gift waiting, answered on the page only
const DEMO_ACCESS: MarketAccess = {
  admin: false,
  owned: ["fortnite-emotes"],
  gifts: [
    {
      id: 1,
      itemId: "porsche-911-gt3-rs",
      note: "Enjoy the GT3 RS!",
      sentAt: new Date().toISOString(),
      from: { id: "furrvi", username: "FurrVI", displayName: "FurrVI", avatarUrl: null },
    },
  ],
  sent: [],
};

/**
 * Counts this account's installed items in the catalog's download counts (count_market_download,
 * 20261210010000_market_downloads.sql). The server counts an account once per item, so asking again changes nothing:
 * `counted` only spares the calls, once per account and item each time the launcher runs.
 */
const counted = new Set<string>();
async function countDownloads(ids: string[]) {
  if (!supabase || !ids.length) return;
  const { data } = await supabase.auth.getSession();
  const uid = data.session?.user.id;
  if (!uid) return;
  for (const id of ids) {
    const key = `${uid}:${id}`;
    if (counted.has(key)) continue;
    counted.add(key);
    void supabase.rpc("count_market_download", { item: id });
  }
}

async function rpc<T>(fn: string, args?: Record<string, unknown>): Promise<T> {
  if (!supabase) throw new Error("Accounts are unavailable.");
  const { data, error } = await supabase.rpc(fn, args);
  if (error) throw error;
  return data as T;
}

/** A mod's setting (src-tauri/src/market_mods.rs Setting): kind key | choice | toggle | text | secret */
export interface ModSetting {
  id: string;
  label: string;
  hint: string;
  kind: "key" | "choice" | "toggle" | "text" | "secret";
  default: string;
  choices: { value: string; label: string }[];
  scope?: string | null;
}

/** An installed mod as the Mods page shows it (market.rs ModInfo) */
export interface InstalledMod {
  id: string;
  version: string;
  enabled: boolean;
  builds: string[];
  requires: string[];
  settings: ModSetting[];
  values: Record<string, string>;
  folder: string;
}

/** A .fvpack imported from this PC: no Supabase catalog row (lib/marketplace.ts:8-41). */
export interface LocalPack {
  id: string;
  name: string;
  version: string;
  kind: string;
  sha256: string;
  size: number;
}

export type Download =
  | { state: "downloading"; progress: number; mbps: number; cancellable?: boolean }
  | { state: "installing"; progress: number }
  | { state: "installed"; version: string };

const STARS = "furrvi.market.stars";
const INSTALLED = "furrvi.market.installed";
/** the last catalog fetched, shown while the next fetch runs (and if it fails) */
const CATALOG = "furrvi.market.catalog";
/** items found not to be in the game already, by the pack checked (market_detect) */
const ABSENT = "furrvi.market.absent";

function read<T>(key: string, fallback: T): T {
  try {
    const v = localStorage.getItem(key);
    return v ? (JSON.parse(v) as T) : fallback;
  } catch {
    return fallback;
  }
}
function write(key: string, v: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(v));
  } catch {
    /* storage off: kept for this session */
  }
}

interface MarketState {
  /** the catalog's items */
  items: MarketItem[];
  catalog: "idle" | "loading" | "ready" | "error";
  catalogError: string | null;
  /** fetches the catalog from Supabase */
  loadCatalog: () => Promise<void>;
  /** null until the first read; everything locked while it's null */
  access: MarketAccess | null;
  loadAccess: () => Promise<void>;
  /** the FurrVI account: sends an item to someone, by username */
  sendGift: (username: string, itemId: string, note: string) => Promise<void>;
  /** accepts (the item becomes mine) or declines a gift */
  respondGift: (id: number, accept: boolean) => Promise<void>;
  stars: string[];
  downloads: Record<string, Download>;
  /** the .fvpack files imported from this PC, by item id (a Marketplace item has no entry here) */
  local: Record<string, LocalPack>;
  /** imports a .fvpack the player picked: the backend installs it and the job's progress shows in downloads */
  importPack: (path: string) => Promise<void>;
  /** the item open in the detail view */
  open: string | null;
  setOpen: (id: string | null) => void;
  toggleStar: (id: string) => void;
  install: (id: string) => void;
  cancel: (id: string) => void;
  uninstall: (id: string) => void;
  /** the last install or remove that failed, by item */
  errors: Record<string, string>;
  /** reads which items are in the game (the launcher's record), replacing what the page thought */
  loadInstalled: () => Promise<void>;
  /** installed items turned off (a mod left out of Play; a game-file item taken out of the game) */
  off: Record<string, boolean>;
  /** turns an installed item off or on (on again for a game-file item installs it again) */
  setEnabled: (id: string, on: boolean) => Promise<void>;
  /** installed items found already in the game's files (not written by the launcher) */
  adopted: Record<string, boolean>;
  /** owned items with a pack that aren't installed: checks whether their bytes are in the game already (a game built
   * with them), and records each one that is as installed. An item found not to be in isn't checked again until its
   * pack changes. */
  detectOwned: () => Promise<void>;
  /** the installed mods, with their settings */
  mods: InstalledMod[];
  loadMods: () => Promise<void>;
  setModValue: (id: string, setting: string, value: string) => Promise<void>;
}

/** Installs patch the game for real here (the launcher, not the website's preview). */
export const REAL_INSTALLS = isTauri && !DEMO;

/** src-tauri/src/market.rs MarketJob */
interface MarketJob {
  item: string;
  step: "download" | "check" | "patch" | "done" | "error";
  message: string;
  done: number;
  total: number;
}

const sleep = (ms: number) => new Promise((r) => window.setTimeout(r, ms));
const busy = new Set<string>();
let detecting = false;
let importing = false;
const errorText = (e: unknown) => (e instanceof Error ? e.message : typeof e === "string" ? e : String(e));

/** Polls an install job to its end, putting the download's progress, then check/patch as installing. */
async function watch(id: string, put: (d: Download) => void) {
  let last = { at: performance.now(), done: 0 };
  for (;;) {
    await sleep(250);
    const j = await invoke<MarketJob | null>("market_job", { item: id });
    if (!j) throw new Error("The install stopped.");
    if (j.step === "error") throw new Error(j.message);
    if (j.step === "done") break;
    const frac = j.total > 0 ? Math.min(1, j.done / j.total) : 0;
    if (j.step === "download") {
      const now = performance.now();
      const mbps = ((j.done - last.done) / 1048576 / Math.max(0.001, (now - last.at) / 1000)) || 0;
      last = { at: now, done: j.done };
      put({ state: "downloading", progress: frac, mbps, cancellable: false });
    } else {
      put({ state: "installing", progress: j.step === "check" ? frac * 0.4 : 0.4 + frac * 0.6 });
    }
  }
}

const timers = new Map<string, number>();

function initialDownloads(): Record<string, Download> {
  const installed = read<Record<string, string>>(INSTALLED, {});
  return Object.fromEntries(Object.entries(installed).map(([id, version]) => [id, { state: "installed", version } as Download]));
}

function saveInstalled(d: Record<string, Download>) {
  write(INSTALLED, Object.fromEntries(Object.entries(d).flatMap(([id, x]) => (x.state === "installed" ? [[id, x.version]] : []))));
}

export const useMarket = create<MarketState>((set, get) => ({
  items: read<MarketItem[]>(CATALOG, []),
  catalog: "idle",
  catalogError: null,
  loadCatalog: async () => {
    if (get().catalog === "loading") return;
    set({ catalog: "loading", catalogError: null });
    try {
      const items = await fetchMarket();
      write(CATALOG, items);
      set({ items, catalog: "ready" });
    } catch (e) {
      set({ catalog: "error", catalogError: e instanceof Error ? e.message : String(e) });
    }
  },
  stars: read<string[]>(STARS, []),
  downloads: REAL_INSTALLS ? {} : initialDownloads(),
  local: {},
  importPack: async (path) => {
    if (!REAL_INSTALLS || importing) return;
    importing = true;
    try {
      const id = await invoke<string>("market_import", { path });
      const put = (d: Download) => set((s) => ({ downloads: { ...s.downloads, [id]: d } }));
      set((s) => {
        const errors = { ...s.errors };
        delete errors[id];
        return { errors };
      });
      put({ state: "installing", progress: 0 }); // a local import never downloads
      try {
        await watch(id, put);
        put({ state: "installed", version: get().local[id]?.version ?? "" }); // loadInstalled fills the version in
        await get().loadInstalled();
      } catch (e) {
        set((s) => {
          const downloads = { ...s.downloads };
          delete downloads[id];
          return { downloads, errors: { ...s.errors, [id]: errorText(e) } };
        });
      }
    } finally {
      importing = false;
    }
  },
  open: null,
  setOpen: (open) => set({ open }),
  access: null,
  loadAccess: async () => {
    if (DEMO) {
      if (!get().access) set({ access: DEMO_ACCESS });
      return;
    }
    const session = supabase ? (await supabase.auth.getSession()).data.session : null;
    if (!session) return set({ access: NO_ACCESS });
    try {
      const a = await rpc<MarketAccess>("market_state");
      set({ access: { admin: !!a.admin, owned: a.owned ?? [], gifts: a.gifts ?? [], sent: a.sent ?? [] } });
    } catch {
      // keep what we had (offline); with nothing read yet, everything stays locked
      if (!get().access) set({ access: NO_ACCESS });
    }
  },
  sendGift: async (username, itemId, note) => {
    await rpc("send_market_gift", { target: username.trim(), item: itemId, note: note.trim() || null });
    await get().loadAccess();
  },
  respondGift: async (id, accept) => {
    if (DEMO) {
      const a = get().access ?? DEMO_ACCESS;
      const g = a.gifts.find((x) => x.id === id);
      set({ access: { ...a, gifts: a.gifts.filter((x) => x.id !== id), owned: accept && g ? [...a.owned, g.itemId] : a.owned } });
      return;
    }
    await rpc("respond_market_gift", { gift_id: id, accept });
    await get().loadAccess();
  },
  toggleStar: (id) => {
    const s = new Set(get().stars);
    if (s.has(id)) s.delete(id);
    else s.add(id);
    const stars = [...s];
    write(STARS, stars);
    set({ stars });
  },
  errors: {},
  loadInstalled: async () => {
    if (!REAL_INSTALLS) return;
    try {
      const list = await invoke<
        { id: string; version: string; enabled?: boolean; kind?: string; adopted?: boolean; local?: boolean; name?: string; sha256?: string; size?: number }[]
      >("market_installed");
      set((s) => {
        const downloads: Record<string, Download> = {};
        const off: Record<string, boolean> = {};
        const adopted: Record<string, boolean> = {};
        const local: Record<string, LocalPack> = {};
        // keep installs in progress; everything else comes from the launcher's record
        for (const [id, d] of Object.entries(s.downloads)) if (d.state !== "installed") downloads[id] = d;
        for (const x of list) {
          if (!busy.has(x.id)) downloads[x.id] = { state: "installed", version: x.version };
          if (x.enabled === false) off[x.id] = true;
          if (x.adopted) adopted[x.id] = true;
          if (x.local) local[x.id] = { id: x.id, name: x.name ?? x.id, version: x.version, kind: x.kind ?? "", sha256: x.sha256 ?? "", size: x.size ?? 0 };
        }
        return { downloads, off, adopted, local };
      });
      // a pack imported from this PC isn't a Marketplace download: don't count it
      void countDownloads(list.filter((x) => !x.local).map((x) => x.id));
      if (list.some((x) => x.kind === "mod") || get().mods.length) await get().loadMods();
    } catch {
      /* keep what the page shows */
    }
  },
  install: (id) => {
    const item = get().items.find((m) => m.id === id);
    if (!item || timers.has(id) || busy.has(id) || !unlocked(get().access, id)) return;
    const put = (d: Download | null) =>
      set((s) => {
        const downloads = { ...s.downloads };
        if (d) downloads[id] = d;
        else delete downloads[id];
        return { downloads };
      });
    const fail = (msg: string) => set((s) => ({ errors: { ...s.errors, [id]: msg } }));
    set((s) => {
      const errors = { ...s.errors };
      delete errors[id];
      return { errors };
    });
    if (REAL_INSTALLS) {
      if (!item.pack) return fail("This item can't be downloaded yet.");
      const pack = item.pack;
      busy.add(id);
      put({ state: "downloading", progress: 0, mbps: 0, cancellable: false });
      void (async () => {
        try {
          if (!supabase) throw new Error("Accounts are unavailable.");
          const { data, error } = await supabase.storage.from("market-packs").createSignedUrl(pack.path, 600);
          if (error || !data?.signedUrl) throw new Error("The download isn't available to this account yet.");
          await invoke("market_install", { item: id, url: data.signedUrl, sha256: pack.sha256 });
          await watch(id, put);
          busy.delete(id);
          put({ state: "installed", version: item.version });
          await get().loadInstalled();
        } catch (e) {
          busy.delete(id);
          put(null);
          fail(errorText(e));
        }
      })();
      return;
    }
    put({ state: "downloading", progress: 0, mbps: 0 });
    // about 6 to 9 seconds a download, with a speed that wanders like a real one
    const step = () => {
      const cur = get().downloads[id];
      if (!cur) return stop();
      if (cur.state === "downloading") {
        const mbps = 38 + Math.random() * 34;
        const progress = Math.min(1, cur.progress + (mbps * 0.25) / item.sizeMb + 0.012);
        put(progress >= 1 ? { state: "installing", progress: 0 } : { state: "downloading", progress, mbps });
      } else if (cur.state === "installing") {
        const progress = cur.progress + 0.12;
        if (progress >= 1) {
          put({ state: "installed", version: item.version });
          saveInstalled(get().downloads);
          return stop();
        }
        put({ state: "installing", progress });
      }
    };
    const stop = () => {
      window.clearInterval(timers.get(id));
      timers.delete(id);
    };
    timers.set(id, window.setInterval(step, 250));
  },
  cancel: (id) => {
    window.clearInterval(timers.get(id));
    timers.delete(id);
    set((s) => {
      const downloads = { ...s.downloads };
      delete downloads[id];
      return { downloads };
    });
  },
  off: {},
  adopted: {},
  detectOwned: async () => {
    if (!REAL_INSTALLS || !supabase || detecting) return;
    detecting = true;
    let found = false;
    try {
      const absent = read<Record<string, string>>(ABSENT, {});
      for (const item of get().items) {
        const { access, downloads } = get();
        const pack = item.pack;
        if (!pack || item.category === "mods" || !unlocked(access, item.id)) continue;
        if (downloads[item.id] || busy.has(item.id) || absent[item.id] === pack.sha256) continue;
        try {
          const { data, error } = await supabase.storage.from("market-packs").createSignedUrl(pack.path, 600);
          if (error || !data?.signedUrl) continue;
          if (await invoke<boolean>("market_detect", { item: item.id, url: data.signedUrl, sha256: pack.sha256 })) found = true;
          else write(ABSENT, { ...read<Record<string, string>>(ABSENT, {}), [item.id]: pack.sha256 });
        } catch {
          /* offline or no game: tried again next time */
        }
      }
    } finally {
      detecting = false;
    }
    if (found) await get().loadInstalled();
  },
  mods: [],
  loadMods: async () => {
    if (!REAL_INSTALLS) return;
    try {
      set({ mods: await invoke<InstalledMod[]>("market_mods") });
    } catch {
      /* keep what the page shows */
    }
  },
  setModValue: async (id, setting, value) => {
    // shown at once; the launcher writes it into the mod's files at the next Play
    set((s) => ({ mods: s.mods.map((m) => (m.id === id ? { ...m, values: { ...m.values, [setting]: value } } : m)) }));
    if (!REAL_INSTALLS) return;
    try {
      await invoke("market_mod_set", { item: id, setting, value });
    } finally {
      await get().loadMods();
    }
  },
  setEnabled: async (id, on) => {
    set((s) => {
      const errors = { ...s.errors };
      delete errors[id];
      return { errors, off: { ...s.off, [id]: !on } };
    });
    if (!REAL_INSTALLS) return;
    try {
      const r = await invoke<string>("market_set_enabled", { item: id, enabled: on });
      // a game-file item comes back by installing it again
      if (r === "installing") {
        // a local pack turned off: the backend reinstalls it from the pack it kept
        await watch(id, (d) => set((s) => ({ downloads: { ...s.downloads, [id]: d } })));
      } else if (r === "local") {
        // the older answer for the same: start the reinstall, then follow it
        await invoke("market_local_enable", { item: id });
        await watch(id, (d) => set((s) => ({ downloads: { ...s.downloads, [id]: d } })));
      } else if (r === "download") get().install(id);
    } catch (e) {
      set((s) => {
        const downloads = { ...s.downloads };
        if (downloads[id]?.state === "installing") delete downloads[id];
        return { downloads, errors: { ...s.errors, [id]: errorText(e) } };
      });
    } finally {
      await get().loadInstalled();
    }
  },
  uninstall: (id) => {
    if (REAL_INSTALLS) {
      void invoke("market_remove", { item: id })
        .then(() => {
          set((s) => {
            const downloads = { ...s.downloads };
            delete downloads[id];
            const local = { ...s.local };
            delete local[id];
            return { downloads, local };
          });
          return get().loadInstalled();
        })
        .catch((e) => set((s) => ({ errors: { ...s.errors, [id]: errorText(e) } })));
      return;
    }
    set((s) => {
      const downloads = { ...s.downloads };
      delete downloads[id];
      saveInstalled(downloads);
      return { downloads };
    });
  },
}));

/** Whether this account may install an item. */
export function unlocked(access: MarketAccess | null, id: string): boolean {
  return !!access && (access.admin || access.owned.includes(id));
}

/** The same, as a hook. */
export const useUnlocked = (id: string) => useMarket((s) => unlocked(s.access, id));
