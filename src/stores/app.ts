import { create } from "zustand";
import type {
  AppConfig,
  Bootstrap,
  DependencyCheck,
  HardwareSummary,
  LaunchPlan,
  RuntimeStatus,
  Tier,
  TrainerStatus,
} from "@/types/api";
import { api } from "@/services/api";

import { tr } from "@/lib/i18n";
/**
 * A launch in progress, for the launching overlay. MID and HIGH are followed through the tier launcher's
 * status; a custom build (`custom`: its name) has no tier launcher, so `started` says its launch call
 * returned and the game process says the rest.
 */
export interface Launching {
  tier: Tier;
  since: number;
  custom?: string;
  started?: boolean;
  /** Shaders pre-compiled as the launch's first step ("Pre-compile and play"). */
  shaders?: { state: "running" | "done" | "failed" | "skipped"; count: number; pct: number | null; note?: string; pipelines?: boolean };
}

export type Screen = "home" | "graphics" | "hardware" | "keybinds" | "modmenu" | "marketplace" | "saves" | "tools" | "runs" | "multiplayer" | "settings";
export type Phase = "splash" | "onboarding" | "app";

export interface Toast {
  id: number;
  kind: "ok" | "warn" | "error" | "info";
  title: string;
  body?: string;
}

interface State {
  phase: Phase;
  screen: Screen;
  boot: Bootstrap | null;
  config: AppConfig | null;
  hardware: HardwareSummary | null;
  deps: DependencyCheck[];
  runtime: RuntimeStatus | null;
  trainer: TrainerStatus | null;
  plans: Partial<Record<Tier, LaunchPlan>>;
  toasts: Toast[];
  saving: boolean;
  /** Set when PLAY starts a launch; drives the launching overlay. */
  launching: Launching | null;
  /** The art behind the whole window: each page names its own (PageHeader, Home). */
  backdrop: string;
  setBackdrop: (src: string) => void;
  setLaunching: (l: Launching | null) => void;

  setPhase: (p: Phase) => void;
  go: (s: Screen) => void;
  setBoot: (b: Bootstrap) => void;
  setHardware: (h: HardwareSummary) => void;
  setDeps: (d: DependencyCheck[]) => void;
  /** Apply a change to the config and persist it (debounced). */
  update: (fn: (c: AppConfig) => void) => void;
  saveNow: () => Promise<void>;
  refreshRuntime: () => Promise<void>;
  refreshTrainer: () => Promise<void>;
  refreshPlan: (tier: Tier) => Promise<LaunchPlan | null>;
  toast: (t: Omit<Toast, "id">) => void;
  dismiss: (id: number) => void;
}

let saveTimer: ReturnType<typeof setTimeout> | null = null;
let toastId = 1;

export const useApp = create<State>((set, get) => ({
  phase: "splash",
  screen: "home",
  boot: null,
  config: null,
  hardware: null,
  deps: [],
  runtime: null,
  trainer: null,
  plans: {},
  toasts: [],
  saving: false,
  launching: null,
  setLaunching: (launching) => set({ launching }),
  backdrop: "/assets/hero-bg.webp",
  setBackdrop: (backdrop) => set({ backdrop }),

  setPhase: (phase) => set({ phase }),
  go: (screen) => {
    set({ screen });
    const c = get().config;
    if (c && c.app.lastScreen !== screen) get().update((x) => void (x.app.lastScreen = screen));
  },
  setBoot: (boot) => set({ boot, config: boot.config }),
  setHardware: (hardware) => set({ hardware }),
  setDeps: (deps) => set({ deps }),

  update: (fn) => {
    const cur = get().config;
    if (!cur) return;
    const next = structuredClone(cur);
    fn(next);
    set({ config: next, plans: {} });
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => void get().saveNow(), 250);
  },

  saveNow: async () => {
    const c = get().config;
    if (!c) return;
    set({ saving: true });
    try {
      const saved = await api.saveConfig(c);
      // Keep local edits made while saving; adopt backend-owned fields.
      set((s) => ({ config: s.config ? { ...s.config, lastLaunch: saved.lastLaunch } : saved }));
    } catch (e) {
      get().toast({ kind: "error", title: tr("Settings not saved"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      set({ saving: false });
    }
  },

  refreshRuntime: async () => {
    try {
      set({ runtime: await api.status() });
    } catch {
      /* transient; the next poll retries */
    }
  },

  refreshTrainer: async () => {
    try {
      set({ trainer: await api.trainerStatus() });
    } catch (e) {
      get().toast({ kind: "error", title: tr("Trainer status unavailable"), body: String(e instanceof Error ? e.message : e) });
    }
  },

  refreshPlan: async (tier) => {
    try {
      if (saveTimer) {
        clearTimeout(saveTimer);
        saveTimer = null;
        await get().saveNow();
      }
      const p = await api.launchPlan(tier);
      set((s) => ({ plans: { ...s.plans, [tier]: p } }));
      return p;
    } catch (e) {
      get().toast({ kind: "error", title: tr("Could not check the launch"), body: String(e instanceof Error ? e.message : e) });
      return null;
    }
  },

  toast: (t) => {
    const id = toastId++;
    set((s) => ({ toasts: [...s.toasts.slice(-3), { ...t, id }] }));
    setTimeout(() => get().dismiss(id), t.kind === "error" ? 9000 : 4500);
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
}));
