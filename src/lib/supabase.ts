import { createClient, type SupabaseClient } from "@supabase/supabase-js";
import { invoke } from "@tauri-apps/api/core";

/**
 * The launcher's Supabase client (accounts). Built from two PUBLIC values, read at build time from `.env.local`
 * (never committed; see docs/ACCOUNTS.md):
 *   VITE_SUPABASE_URL              https://<project>.supabase.co
 *   VITE_SUPABASE_PUBLISHABLE_KEY  sb_publishable_... (or the legacy "anon" key)
 * Both end up inside the setup/exe and anyone can read them: that is by design. What protects the data is Row Level
 * Security in the database (supabase/migrations). A secret / service_role key must NEVER be put here: the check
 * below refuses to start with one, so a mistake can't ship.
 */
const url = (import.meta.env.VITE_SUPABASE_URL as string | undefined)?.trim() ?? "";
const key = ((import.meta.env.VITE_SUPABASE_PUBLISHABLE_KEY ?? import.meta.env.VITE_SUPABASE_ANON_KEY) as string | undefined)?.trim() ?? "";

/** Whether a key is one only a server may hold (a secret key, or a legacy JWT with the service_role role). */
export function isServerKey(k: string): boolean {
  if (k.startsWith("sb_secret_")) return true;
  const parts = k.split(".");
  if (parts.length !== 3) return false;
  try {
    const payload = JSON.parse(atob(parts[1].replace(/-/g, "+").replace(/_/g, "/")));
    return payload?.role === "service_role";
  } catch {
    return false;
  }
}

if (key && isServerKey(key)) {
  throw new Error("FurrVI: a Supabase SECRET / service_role key was built into the launcher. Use the publishable (anon) key.");
}

/** Why accounts can't work in this build, or null when they can. */
export const AUTH_UNAVAILABLE: string | null = !url || !key ? "This copy of FurrVI was built without its account server." : null;

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * Where the session (access + refresh token) is kept. In the launcher: a DPAPI-encrypted file beside its settings
 * (src-tauri/src/session.rs), which launcher updates and reinstalls keep as they keep the settings. In the browser
 * preview: local storage. A session only in local storage (from before) is read once and then moved to the file.
 */
const sessionStorage = isTauri
  ? {
      getItem: async (k: string): Promise<string | null> => {
        const saved = await invoke<string | null>("session_get", { key: k }).catch(() => null);
        return saved ?? window.localStorage.getItem(k);
      },
      setItem: async (k: string, v: string) => {
        await invoke("session_set", { key: k, value: v });
        window.localStorage.removeItem(k);
      },
      removeItem: async (k: string) => {
        window.localStorage.removeItem(k);
        await invoke("session_clear", { key: k });
      },
    }
  : undefined;

/** Signed in once, the session is kept and refreshed by itself: the sign-in screen shows again only after signing out. */
export const supabase: SupabaseClient | null = AUTH_UNAVAILABLE
  ? null
  : createClient(url, key, {
      auth: {
        persistSession: true,
        autoRefreshToken: true,
        // a desktop app: no redirect URLs to read; email links are replaced by 6-digit codes typed in the launcher
        detectSessionInUrl: false,
        storageKey: "furrvi-auth",
        storage: sessionStorage,
      },
    });
