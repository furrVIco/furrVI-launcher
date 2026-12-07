import terms from "@/legal/terms.md?raw";
import privacy from "@/legal/privacy.md?raw";

/**
 * The Terms of Service and Privacy Policy shown when creating an account. Bump a version when its text changes in a
 * way users must agree to again: signed-in users whose accepted version is older are asked to accept the new one.
 * The accepted versions are stored on the account (user metadata, copied into public.profiles).
 */
export const TERMS_VERSION = "2026-12-06";
export const PRIVACY_VERSION = "2026-12-06";

export const LEGAL = {
  terms: { title: "Terms of Service", text: terms, version: TERMS_VERSION },
  privacy: { title: "Privacy Policy", text: privacy, version: PRIVACY_VERSION },
} as const;

export type LegalDoc = keyof typeof LEGAL;

/** What the account has accepted, from its user metadata. */
export function acceptedCurrent(meta: Record<string, unknown> | undefined): boolean {
  return meta?.terms_version === TERMS_VERSION && meta?.privacy_version === PRIVACY_VERSION;
}

/** The metadata that records accepting both documents now. */
export function acceptanceMeta() {
  return { terms_version: TERMS_VERSION, privacy_version: PRIVACY_VERSION, terms_accepted_at: new Date().toISOString() };
}
