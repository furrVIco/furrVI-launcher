import { Lock, LogIn } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/primitives";
import { useAuth } from "@/stores/auth";
import { tr } from "@/lib/i18n";

/** The features a guest (no account) can't use: they live on FurrVI's account server. */
export type GuestFeature = "marketplace" | "multiplayer" | "account";

const TEXT: Record<GuestFeature, { title: string; body: string }> = {
  marketplace: {
    title: "The Marketplace needs an account",
    body: "Items, gifts and downloads are tied to your FurrVI account. Sign in or create one (it's free) to browse and install them.",
  },
  multiplayer: {
    title: "Multiplayer needs an account",
    body: "Squads, invites and friends go through your FurrVI account. Sign in or create one (it's free) to play together.",
  },
  account: {
    title: "You're using FurrVI as a guest",
    body: "Sign in or create an account (it's free) for the Marketplace, multiplayer, friends and a profile.",
  },
};

/** Whether the launcher runs without an account ("Continue as guest"). */
export const useGuest = () => useAuth((s) => s.status === "guest");

/** Stands in for a page or panel that needs an account, with the way to sign in. */
export function GuestLocked({ feature }: { feature: GuestFeature }) {
  const leaveGuest = useAuth((s) => s.leaveGuest);
  const t = TEXT[feature];
  return (
    <div className="flex min-h-[50vh] items-center justify-center">
      <Panel className="w-full max-w-[480px] text-center">
        <div className="mx-auto grid size-12 place-items-center rounded-full bg-white/[0.08] text-white/80 ring-1 ring-inset ring-white/[0.12]">
          <Lock className="size-5" aria-hidden />
        </div>
        <h2 className="mt-4 text-lg font-semibold text-white">{tr(t.title)}</h2>
        <p className="mt-2 text-sm leading-relaxed text-white/60">{tr(t.body)}</p>
        <Button variant="primary" className="mt-5" onClick={leaveGuest}>
          <LogIn className="h-4 w-4" aria-hidden /> {tr("Sign in or create an account")}
        </Button>
      </Panel>
    </div>
  );
}

/** The title bar's corner for a guest: in place of the friends button, the way to sign in. */
export function GuestCorner() {
  const leaveGuest = useAuth((s) => s.leaveGuest);
  return (
    <button
      type="button"
      onClick={leaveGuest}
      className="glass inline-flex h-11 cursor-pointer items-center gap-2 rounded-full px-4 text-sm font-medium text-white transition-colors hover:bg-white/[0.08]"
      title={tr("Sign in for the Marketplace, multiplayer and friends")}
    >
      <LogIn className="size-4" aria-hidden /> {tr("Sign in")}
    </button>
  );
}
