// Whether the launcher checks for updates by itself (Settings → Updates): kept in the window's storage like
// the theme and the language, read by the components that run the automatic check and the update dialogs.
import { useSyncExternalStore } from "react";

const KEY = "furrvi.autoUpdate";
const listeners = new Set<() => void>();
let cached: boolean | null = null;
const read = () => {
  try {
    return localStorage.getItem(KEY) !== "off";
  } catch {
    return true;
  }
};

export const autoUpdateEnabled = () => (cached ??= read());

export const subscribeAutoUpdate = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};

export function setAutoUpdate(on: boolean) {
  cached = on;
  try {
    localStorage.setItem(KEY, on ? "on" : "off");
  } catch {
    /* this session only */
  }
  listeners.forEach((l) => l());
}

export const useAutoUpdate = () => useSyncExternalStore(subscribeAutoUpdate, autoUpdateEnabled);
