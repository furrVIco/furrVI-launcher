import { createPortal } from "react-dom";
import { useAuth } from "@/stores/auth";
import { isOnline, useSocial, type SocialProfile } from "@/stores/social";
import { Avatar } from "@/components/social/parts";
import { FriendsDrawer } from "@/components/social/FriendsDrawer";
import { ProfileSheet } from "@/components/social/ProfileSheet";
import { tr } from "@/lib/i18n";

/**
 * One button in the window's top-right corner: my avatar (its dot says online / in game) and how many friends are
 * online, with one badge for requests and unread news. It opens the friends panel, whose header holds my profile,
 * account settings and sign out. The panel and the profile sheet live here too.
 */
export function SocialCorner() {
  const ready = useSocial((s) => s.ready);
  const me = useSocial((s) => s.me);
  const friends = useSocial((s) => s.friends);
  const incoming = useSocial((s) => s.incoming.length);
  // requests are counted once, by the requests themselves
  const unread = useSocial((s) => s.notices.filter((n) => !n.read && n.kind !== "request").length);
  const openDrawer = useSocial((s) => s.openDrawer);
  const meta = useAuth((s) => s.session?.user.user_metadata) as { username?: string } | undefined;
  if (!ready && !meta) return null;

  const online = friends.filter(isOnline).length;
  const badge = incoming + unread;
  const self: Pick<SocialProfile, "id" | "displayName" | "avatarUrl" | "status"> =
    me ?? { id: "me", displayName: meta?.username ?? "?", avatarUrl: null, status: "launcher" };
  return (
    <>
      <button
        type="button"
        className="glass relative flex h-11 cursor-pointer items-center gap-2.5 rounded-full pl-1 pr-4 text-white transition-colors hover:bg-white/[0.08]"
        onClick={() => openDrawer(incoming ? "add" : "friends")}
        title={tr("{0} · {1} friends online", self.displayName, online)}
        aria-label={badge ? tr("Friends and account, {0} new", badge) : tr("Friends and account")}
      >
        <Avatar p={self} size={36} />
        <span className="text-[13px] font-semibold tabular-nums">
          {online} <span className="font-medium text-white/50">{tr("online")}</span>
        </span>
        {badge > 0 && <span className="absolute -right-1 -top-1 grid h-5 min-w-5 place-items-center rounded-full bg-[var(--accent)] px-1 text-[11px] font-semibold text-white">{badge}</span>}
      </button>
      {createPortal(
        <>
          <FriendsDrawer />
          <ProfileSheet />
        </>,
        document.body,
      )}
    </>
  );
}