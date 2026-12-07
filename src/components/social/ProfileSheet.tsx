import { useState } from "react";
import * as RDialog from "@radix-ui/react-dialog";
import { Check, Gamepad2, Pencil, UserMinus, UserPlus, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Avatar, presenceTone } from "@/components/social/parts";
import { bannerCss, playtime, presenceLine, socialMessage, useSocial, type SocialProfile } from "@/stores/social";
import { useApp } from "@/stores/app";
import { showSettingsTab } from "@/pages/Settings";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

/** A profile card over the launcher: mine (with Edit Profile) or someone else's (with what fits our friendship). */
export function ProfileSheet() {
  const p = useSocial((s) => s.viewing);
  const view = useSocial((s) => s.view);
  return (
    <RDialog.Root open={!!p} onOpenChange={(o) => !o && view(null)}>
      <RDialog.Portal>
        <RDialog.Overlay className="fixed inset-0 z-[55] bg-black/55 backdrop-blur-md" />
        <RDialog.Content className="fixed left-1/2 top-1/2 z-[56] w-[min(560px,92vw)] -translate-x-1/2 -translate-y-1/2 overflow-hidden rounded-[24px] bg-[#0b1220]/95 shadow-[0_40px_100px_-30px_rgb(0_0_0/0.9)] ring-1 ring-white/10 backdrop-blur-2xl">
          {p && <Profile p={p} />}
        </RDialog.Content>
      </RDialog.Portal>
    </RDialog.Root>
  );
}

function Profile({ p }: { p: SocialProfile }) {
  const me = useSocial((s) => s.me);
  const isMe = me?.id === p.id;
  const since = new Date(p.memberSince).toLocaleDateString(undefined, { month: "long", year: "numeric" });
  return (
    <>
      <div className="relative h-[140px]" style={{ background: bannerCss(p.banner) }}>
        <div className="absolute inset-0 bg-[radial-gradient(120%_90%_at_80%_0%,transparent,rgb(11_18_32/0.55))]" />
        <RDialog.Close asChild>
          <button type="button" aria-label={tr("Close")} className="absolute right-3 top-3 grid h-8 w-8 cursor-pointer place-items-center rounded-full bg-black/35 text-white backdrop-blur hover:bg-black/55">
            <X className="h-4 w-4" />
          </button>
        </RDialog.Close>
      </div>
      <div className="px-7 pb-7">
        <div className="-mt-12 flex items-end justify-between gap-4">
          <Avatar p={p} size={96} className="rounded-full ring-4 ring-[#0b1220]" />
          <Actions p={p} isMe={isMe} />
        </div>
        <RDialog.Title className="mt-3 text-2xl font-bold tracking-[-0.02em] text-white">{p.displayName}</RDialog.Title>
        <RDialog.Description className="mt-0.5 text-sm text-muted">
          <span className="selectable">@{p.username}</span>
          <span className="mx-2">·</span>
          <span className={presenceTone(p.status)}>{presenceLine(p)}</span>
        </RDialog.Description>
        <div className="mt-5 grid grid-cols-3 gap-2">
          <Stat label={tr("Playtime")} value={playtime(p.playtimeSeconds)} />
          <Stat label={tr("Friends")} value={String(p.friends)} />
          <Stat label={tr("Member since")} value={since} small />
        </div>
        {p.status === "playing" && (
          <div className="mt-4 flex items-center gap-3 rounded-2xl bg-cyan-300/[0.08] p-4 ring-1 ring-cyan-300/20">
            <span className="grid h-10 w-10 place-items-center rounded-xl bg-cyan-300/15 text-cyan-300">
              <Gamepad2 className="h-5 w-5" />
            </span>
            <div>
              <div className="text-[11px] font-semibold uppercase tracking-[0.14em] text-cyan-300">{tr("Currently playing")}</div>
              <div className="text-sm font-semibold text-white">{(p.activity ?? "Playing GTA VI").replace(/^Playing /, "")}</div>
            </div>
          </div>
        )}
      </div>
    </>
  );
}

function Stat({ label, value, small }: { label: string; value: string; small?: boolean }) {
  return (
    <div className="rounded-2xl bg-white/[0.04] px-4 py-3 ring-1 ring-white/[0.07]">
      <div className={cn("font-bold text-white", small ? "text-sm leading-6" : "text-lg")}>{value}</div>
      <div className="text-[11px] font-medium uppercase tracking-[0.12em] text-muted">{label}</div>
    </div>
  );
}

function Actions({ p, isMe }: { p: SocialProfile; isMe: boolean }) {
  const { friends, incoming, outgoing, sendRequest, respond, remove, view } = useSocial();
  const go = useApp((s) => s.go);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const run = async (f: () => Promise<unknown>) => {
    setBusy(true);
    setErr(null);
    try {
      await f();
    } catch (e) {
      setErr(socialMessage(e));
    } finally {
      setBusy(false);
    }
  };
  let body: React.ReactNode;
  if (isMe) {
    body = (
      <Button
        size="sm"
        onClick={() => {
          view(null);
          showSettingsTab("account");
          go("settings");
        }}
      >
        <Pencil className="h-3.5 w-3.5" /> {tr("Edit Profile")}
      </Button>
    );
  } else if (friends.some((f) => f.id === p.id)) {
    const id = friends.find((f) => f.id === p.id)!.friendshipId!;
    body = (
      <Button variant="ghost" size="sm" loading={busy} onClick={() => run(() => remove(id))}>
        <UserMinus className="h-3.5 w-3.5" /> {tr("Remove friend")}
      </Button>
    );
  } else if (incoming.some((f) => f.id === p.id)) {
    const id = incoming.find((f) => f.id === p.id)!.friendshipId!;
    body = (
      <>
        <Button variant="cyan" size="sm" loading={busy} onClick={() => run(() => respond(id, true))}>
          <Check className="h-3.5 w-3.5" /> {tr("Accept")}
        </Button>
        <Button variant="ghost" size="sm" disabled={busy} onClick={() => run(() => respond(id, false))}>
          {tr("Decline")}
        </Button>
      </>
    );
  } else if (outgoing.some((f) => f.id === p.id)) {
    body = <span className="text-sm text-muted">{tr("Request sent")}</span>;
  } else {
    body = (
      <Button variant="primary" size="sm" loading={busy} onClick={() => run(() => sendRequest(p.username))}>
        <UserPlus className="h-3.5 w-3.5" /> {tr("Add Friend")}
      </Button>
    );
  }
  return (
    <div className="flex flex-col items-end gap-1 pb-1">
      <div className="flex gap-2">{body}</div>
      {err && <span className="text-xs text-bad">{tr(err)}</span>}
    </div>
  );
}
