import { useEffect, useRef, useState } from "react";
import type { LaunchPlan, MonitorResponse, OnScreen, PerfSample, Tier } from "@/types/api";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";

export function usePolling(fn: () => void | Promise<void>, ms: number, enabled = true) {
  const ref = useRef(fn);
  ref.current = fn;
  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    const tick = async () => {
      if (!alive) return;
      await ref.current();
    };
    void tick();
    const id = setInterval(tick, ms);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, [ms, enabled]);
}

/** The backend's launch plan for a tier, refreshed whenever the config changes. */
export function useLaunchPlan(tier: Tier): { plan: LaunchPlan | null; loading: boolean; refresh: () => void } {
  const plan = useApp((s) => s.plans[tier] ?? null);
  const config = useApp((s) => s.config);
  const refreshPlan = useApp((s) => s.refreshPlan);
  const running = useApp((s) => s.runtime?.running);
  const [loading, setLoading] = useState(false);
  const refresh = () => {
    setLoading(true);
    void refreshPlan(tier).finally(() => setLoading(false));
  };
  useEffect(() => {
    const t = setTimeout(refresh, plan ? 350 : 0);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tier, config, running]);
  return { plan, loading, refresh };
}

export interface MonitorState {
  path: string | null;
  source: string;
  exists: boolean;
  samples: PerfSample[];
  lines: string[];
  modified: string | null;
  onScreen: OnScreen | null;
}

/** Tails the tier's runtime log and accumulates parsed FPS samples. */
export function useMonitor(tier: Tier, enabled = true, keep = 120): MonitorState {
  const [state, setState] = useState<MonitorState>({ path: null, source: "", exists: false, samples: [], lines: [], modified: null, onScreen: null });
  const offset = useRef<number | null>(null);
  const path = useRef<string | null>(null);
  useEffect(() => {
    offset.current = null;
    path.current = null;
    setState({ path: null, source: "", exists: false, samples: [], lines: [], modified: null, onScreen: null });
  }, [tier]);
  usePolling(
    async () => {
      let r: MonitorResponse;
      try {
        const ref = await api.currentLogPath(tier);
        if (!ref) {
          setState((s) => ({ ...s, source: "no runtime log yet", exists: false, path: null }));
          return;
        }
        // Same file as before: continue from the last offset instead of re-reading the tail.
        const same = ref.path === path.current && offset.current != null;
        r = await api.monitor(tier, ref.path, same ? offset.current : null);
        r.source = ref.source;
      } catch {
        return;
      }
      const c = r.chunk;
      if (!c) {
        setState((s) => ({ ...s, source: r.source, exists: false, path: null }));
        return;
      }
      const fresh = c.path !== path.current;
      path.current = c.path;
      offset.current = c.offset;
      setState((s) => ({
        path: c.path,
        source: r.source,
        exists: c.exists,
        modified: c.modified,
        samples: (fresh ? c.samples : s.samples.concat(c.samples)).slice(-keep),
        lines: (fresh ? c.lines : s.lines.concat(c.lines)).slice(-60),
        onScreen: r.onScreen ?? null,
      }));
    },
    3000,
    enabled,
  );
  return state;
}
