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
 */
export type AuthStatus = "loading" | "out" | "terms" | "in" | "unavailable";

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
  acceptTerms: () => Promise<void>;
  signOut: () => Promise<void>;
}

const statusOf = (s: Session | null): AuthStatus => (!s ? "out" : acceptedCurrent(s.user.user_metadata) ? "in" : "terms");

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
  if (/database error saving new user/i.test(m)) return "That username is taken or not allowed. Try another.";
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
  status: AUTH_UNAVAILABLE ? "unavailable" : "loading",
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

  acceptTerms: async () => {
    check(await need().auth.updateUser({ data: acceptanceMeta() }));
  },

  signOut: async () => {
    // "local": this computer only; the session is removed from storage even when offline
    await need().auth.signOut({ scope: "local" });
    set({ session: null, status: "out" });
  },
}));
