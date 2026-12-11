import { create } from "zustand";
import type { AuthError, Session } from "@supabase/supabase-js";
import { AUTH_UNAVAILABLE, supabase } from "@/lib/supabase";
import { acceptanceMeta, acceptedCurrent } from "@/lib/legal";

/**
 * The launcher's account state. Signing in is required: until `status` is "in", App shows the sign-in screen
 * instead of setup and the launcher.
 *   loading      the saved session is being read
 *   out          no session: sign in or create an account
 *   terms        signed in, but the Terms of Service / Privacy Policy accepted are older than the current ones
 *   in           signed in with the current documents accepted
 *   unavailable  this build has no account server configured
 *   guest        no account, by choice ("Continue as guest"): the launcher works, but the Marketplace,
 *                multiplayer, friends and account settings ask to sign in (remembered on this computer)
 */
export type AuthStatus = "loading" | "out" | "terms" | "in" | "unavailable" | "guest";

interface AuthState {
  status: AuthStatus;
  session: Session | null;
  init: () => void;
  signIn: (email: string, password: string) => Promise<void>;
  /** Creates the account; resolves "confirm" when a code was emailed, "in" when signed in at once. */
  signUp: (email: string, password: string, username: string) => Promise<"confirm" | "in">;
  confirmSignUp: (email: string, code: string) => Promise<void>;
  resendSignUp: (email: string) => Promise<void>;
  sendResetCode: (email: string) => Promise<void>;
  resetPassword: (email: string, code: string, password: string) => Promise<void>;
  /** Whether nobody has this username yet (case-insensitive); null when the server can't say. */
  usernameAvailable: (name: string) => Promise<boolean | null>;
  acceptTerms: () => Promise<void>;
  /** Deletes the signed-in account for good, after checking its password again, and signs out. */
  deleteAccount: (password: string) => Promise<void>;
  /** Checks the current password, then sets the new one. */
  changePassword: (current: string, next: string) => Promise<void>;
  /** Asks for an email change: codes are emailed (to the new address, and to the old one with secure change on). */
  startEmailChange: (email: string) => Promise<void>;
  /** One code from the email change; "other" when the code sent to the other address is still needed. */
  confirmEmailChange: (email: string, code: string) => Promise<"done" | "other">;
  signOut: () => Promise<void>;
  /** Uses the launcher without an account; remembered until signing in. */
  continueAsGuest: () => void;
  /** Leaves guest mode for the sign-in screen. */
  leaveGuest: () => void;
}

const GUEST_KEY = "furrvi.guest";
function guestSaved(): boolean {
  try {
    return localStorage.getItem(GUEST_KEY) === "1";
  } catch {
    return false;
  }
}
function saveGuest(on: boolean) {
  try {
    if (on) localStorage.setItem(GUEST_KEY, "1");
    else localStorage.removeItem(GUEST_KEY);
  } catch {
    /* storage off: guest for this run only */
  }
}

const statusOf = (s: Session | null): AuthStatus => {
  if (!s) return guestSaved() ? "guest" : "out";
  // signed in: guest mode is over
  saveGuest(false);
  return acceptedCurrent(s.user.user_metadata) ? "in" : "terms";
};

/** Supabase's messages, in the launcher's words where they're unclear. */
export function authMessage(e: unknown): string {
  const err = e as Partial<AuthError> & { message?: string };
  const m = err?.message ?? String(e);
  const code = err?.code;
  if (code === "invalid_credentials") return "Wrong email or password.";
  if (code === "email_not_confirmed") return "Confirm your email first: enter the code we sent you.";
  if (code === "user_already_exists" || code === "email_exists") return "An account with this email already exists. Sign in instead.";
  if (code === "weak_password") return "Choose a stronger password (at least 8 characters, mixing letters and numbers).";
  if (code === "over_email_send_rate_limit" || code === "over_request_rate_limit") return "Too many tries. Wait a minute and try again.";
  if (code === "otp_expired" || /token has expired or is invalid/i.test(m)) return "That code is wrong or has expired. Ask for a new one.";
  // the profile trigger refuses a username that's taken (unique index) or malformed (check constraint)
  if (/database error saving new user/i.test(m)) return "That username is already taken, or this email address can't be used. Try another.";
  if (/failed to fetch|network/i.test(m)) return "Can't reach the FurrVI account server. Check your connection.";
  return m;
}

function need() {
  if (!supabase) throw new Error(AUTH_UNAVAILABLE ?? "Accounts are unavailable.");
  return supabase;
}

const check = <T extends { error: AuthError | null }>(r: T): T => {
  if (r.error) throw r.error;
  return r;
};

let started = false;

export const useAuth = create<AuthState>((set) => ({
  status: AUTH_UNAVAILABLE ? (guestSaved() ? "guest" : "unavailable") : "loading",
  session: null,

  init: () => {
    if (started || !supabase) return;
    started = true;
    // every change (sign in/out, token refresh, metadata update) comes through here; the saved session first
    supabase.auth.onAuthStateChange((_event, session) => set({ session, status: statusOf(session) }));
    void supabase.auth.getSession().then(({ data }) => set({ session: data.session, status: statusOf(data.session) }));
  },

  signIn: async (email, password) => {
    check(await need().auth.signInWithPassword({ email: email.trim(), password }));
  },

  signUp: async (email, password, username) => {
    const r = check(
      await need().auth.signUp({
        email: email.trim(),
        password,
        options: { data: { username: username.trim(), ...acceptanceMeta() } },
      }),
    );
    return r.data.session ? "in" : "confirm";
  },

  confirmSignUp: async (email, code) => {
    check(await need().auth.verifyOtp({ email: email.trim(), token: code.trim(), type: "email" }));
  },

  resendSignUp: async (email) => {
    check(await need().auth.resend({ type: "signup", email: email.trim() }));
  },

  sendResetCode: async (email) => {
    check(await need().auth.resetPasswordForEmail(email.trim()));
  },

  resetPassword: async (email, code, password) => {
    const sb = need();
    check(await sb.auth.verifyOtp({ email: email.trim(), token: code.trim(), type: "recovery" }));
    check(await sb.auth.updateUser({ password }));
  },

  usernameAvailable: async (name) => {
    if (!supabase) return null;
    // supabase/migrations/20261206010000_username_unique.sql; the unique index decides in the end either way
    const { data, error } = await supabase.rpc("username_available", { name: name.trim() });
    return error || typeof data !== "boolean" ? null : data;
  },

  acceptTerms: async () => {
    check(await need().auth.updateUser({ data: acceptanceMeta() }));
  },

  deleteAccount: async (password) => {
    const sb = need();
    const email = (await sb.auth.getSession()).data.session?.user.email;
    if (!email) throw new Error("Sign in again to delete your account.");
    // the password again, so an open launcher alone can't delete someone's account
    try {
      check(await sb.auth.signInWithPassword({ email, password }));
    } catch (e) {
      if ((e as { code?: string })?.code === "invalid_credentials") throw new Error("That password is wrong.");
      throw e;
    }
    // supabase/migrations/20261206020000_delete_account.sql: deletes auth.uid() only
    const { error } = await sb.rpc("delete_my_account");
    if (error) throw error;
    // the account and its sessions are gone on the server; drop the saved one here
    await sb.auth.signOut({ scope: "local" }).catch(() => undefined);
    set({ session: null, status: "out" });
  },

  changePassword: async (current, next) => {
    const sb = need();
    const email = (await sb.auth.getSession()).data.session?.user.email;
    if (!email) throw new Error("Sign in again to change your password.");
    try {
      check(await sb.auth.signInWithPassword({ email, password: current }));
    } catch (e) {
      if ((e as { code?: string })?.code === "invalid_credentials") throw new Error("Your current password is wrong.");
      throw e;
    }
    check(await sb.auth.updateUser({ password: next }));
  },

  startEmailChange: async (email) => {
    check(await need().auth.updateUser({ email: email.trim() }));
  },

  confirmEmailChange: async (email, code) => {
    const sb = need();
    const r = check(await sb.auth.verifyOtp({ email: email.trim(), token: code.trim(), type: "email_change" }));
    // with "Secure email change" on, both addresses get a code and the change waits for the second one
    const user = r.data.user ?? (await sb.auth.getUser()).data.user;
    return user?.new_email ? "other" : "done";
  },

  signOut: async () => {
    // "local": this computer only; the session is removed from storage even when offline
    await need().auth.signOut({ scope: "local" });
    set({ session: null, status: "out" });
  },

  continueAsGuest: () => {
    saveGuest(true);
    set({ session: null, status: "guest" });
  },

  leaveGuest: () => {
    saveGuest(false);
    set({ status: AUTH_UNAVAILABLE ? "unavailable" : "out" });
  },
}));
