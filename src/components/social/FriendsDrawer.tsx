import { useMemo, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { AtSign, Check, ChevronDown, ChevronRight, Copy, Gamepad2, Inbox, LogIn, LogOut, MoreHorizontal, PanelRightClose, Search, Settings2, UserMinus, UserPlus, UserRound, Users, X } from "lucide-react";
import { useApp } from "@/stores/app";
import { useAuth } from "@/stores/auth";
import { showSettingsTab } from "@/pages/Settings";
import { Callout } from "@/components/ui/primitives";
import { Button } from "@/components/ui/button";
import { Avatar, MenuItem, Popover, presenceTone } from "@/components/social/parts";
import { ago, isOnline, socialMessage, useSocial, type SocialProfile } from "@/stores/social";
import { myId, useSquad } from "@/stores/squad";
import { friendAction, friendActivity, myActivity, squadWorthShowing, type FriendActivity } from "@/lib/activity";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

/**
 * The friends panel on the right: me at the top, then two icon tabs: the friends list (online first) and adding a
 * friend, with the requests received and sent under the add form. ("requests" opens the add tab.)
 *
 * The friends tab is also the activity feed: squad invites to answer, players asking into my squad, my squad, and
 * for each friend what they are doing (in a squad, in a squad's game, playing) with Invite / Join on the row.
 */
/** squad invites to me, plus (as leader) the players asking to join: what the friends tab's badge counts */
export function useSquadWaiting(): number {
  return useSquad((s) => s.incoming.length + (s.squad && s.squad.leader === myId() ? s.squad.invites.filter((i) => i.kind === "request").length : 0));
}
/** Inline, so it wins over the app's global white focus outline: the field's ring shows focus instead. */
const NO_OUTLINE = { outline: "none" } as const;

export function FriendsDrawer() {
  const tab = useSocial((s) => s.drawer);
  const close = useSocial((s) => s.closeDrawer);
  const open = useSocial((s) => s.openDrawer);
  const incoming = useSocial((s) => s.incoming);
  const error = useSocial((s) => s.error);
  const waiting = useSquadWaiting();
  const view = tab === "friends" ? "friends" : "add";
  return (
    <AnimatePresence>
      {tab && (
        <>
          {/* a click beside the panel closes it */}
          <motion.div key="catch" className="fixed inset-0 z-40" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} onClick={close} />
          <motion.aside
            key="panel"
            role="dialog"
            aria-label={tr("Friends")}
            className="no-drag fixed right-3 top-3 z-50 flex max-h-[calc(100vh-24px)] w-[min(340px,calc(100vw-24px))] origin-top-right flex-col overflow-hidden rounded-[20px] bg-[color-mix(in_srgb,var(--surface-1)_94%,transparent)] shadow-[0_30px_80px_-30px_rgb(0_0_0/0.9)] ring-1 ring-[var(--surface-line)] backdrop-blur-2xl"
            // it grows from the title bar's friends button, only as tall as what it shows
            initial={{ opacity: 0, scale: 0.92, y: -8 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.92, y: -8 }}
            transition={{ type: "spring", stiffness: 520, damping: 36 }}
            onKeyDown={(e) => e.key === "Escape" && close()}
          >
            <header className="flex items-start gap-2 px-4 pb-4 pt-4">
              <MeMenu />
              <span className="flex-1" />
              <button type="button" onClick={close} aria-label={tr("Close")} title={tr("Close")} className="grid h-7 w-7 cursor-pointer place-items-center rounded-md text-white/60 transition hover:bg-white/[0.08] hover:text-white">
                <PanelRightClose className="h-4 w-4" />
              </button>
            </header>

            <nav className="mx-4 flex gap-1 rounded-xl bg-[var(--surface-0)]/60 p-1 ring-1 ring-[var(--surface-line)]">
              <TabButton on={view === "friends"} label={tr("Friends")} badge={waiting} onClick={() => open("friends")}>
                <Users className="h-[18px] w-[18px]" />
              </TabButton>
              <TabButton on={view === "add"} label={tr("Add friend")} badge={incoming.length} onClick={() => open("add")}>
                <UserPlus className="h-[18px] w-[18px]" />
              </TabButton>
            </nav>

            {error && (
              <div className="mx-4 mt-3">
                <Callout tone="bad">{tr(error)}</Callout>
              </div>
            )}
            <div className="mt-4 min-h-0 overflow-y-auto px-4 pb-4">{view === "friends" ? <FriendsList /> : <AddAndRequests />}</div>
          </motion.aside>
        </>
      )}
    </AnimatePresence>
  );
}

/** Me at the top of the panel; a click opens my profile, account settings and sign out. */
function MeMenu() {
  const me = useSocial((s) => s.me);
  const view = useSocial((s) => s.view);
  const close = useSocial((s) => s.closeDrawer);
  const go = useApp((s) => s.go);
  const signOut = useAuth((s) => s.signOut);
  const meta = useAuth((s) => s.session?.user.user_metadata) as { username?: string } | undefined;
  const squad = useSquad((s) => s.squad);
  const [open, setOpen] = useState(false);
  const self = me ?? { id: "me", displayName: meta?.username ?? "?", avatarUrl: null, status: "launcher" as const };
  return (
    <div className="relative min-w-0">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="menu"
        aria-expanded={open}
        className="flex min-w-0 cursor-pointer items-center gap-3 rounded-xl py-1 pl-1 pr-2 text-left transition-colors hover:bg-white/[0.05]"
      >
        <Avatar p={self} size={42} />
        <span className="min-w-0">
          <span className="flex items-center gap-1 truncate text-sm font-semibold text-white">
            {self.displayName}
            <ChevronDown className={cn("h-3.5 w-3.5 shrink-0 text-white/50 transition-transform", open && "rotate-180")} />
          </span>
          <span className={cn("block truncate text-xs", presenceTone(self.status))}>{me ? myActivity(me, squad) : tr("Online")}</span>
        </span>
      </button>
      <Popover open={open} onClose={() => setOpen(false)} className="left-0 right-auto top-[calc(100%+4px)] w-[220px]">
        {me && (
          <MenuItem icon={<UserRound className="h-4 w-4" />} onClick={() => (setOpen(false), view(me))}>
            {tr("My profile")}
          </MenuItem>
        )}
        <MenuItem
          icon={<Settings2 className="h-4 w-4" />}
          onClick={() => {
            setOpen(false);
            close();
            showSettingsTab("account");
            go("settings");
          }}
        >
          {tr("Account settings")}
        </MenuItem>
        <div className="my-1 h-px bg-white/[0.08]" />
        <MenuItem danger icon={<LogOut className="h-4 w-4" />} onClick={() => (setOpen(false), close(), void signOut())}>
          {tr("Sign out")}
        </MenuItem>
      </Popover>
    </div>
  );
}

function TabButton({ on, label, badge, onClick, children }: { on: boolean; label: string; badge?: number; onClick: () => void; children: React.ReactNode }) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-label={badge ? `${label}, ${badge}` : label}
      aria-pressed={on}
      title={label}
      className={cn("relative grid h-10 flex-1 cursor-pointer place-items-center rounded-lg transition-colors", on ? "bg-[var(--glass-tile)] text-white ring-1 ring-[var(--surface-line)]" : "text-white/55 hover:text-white")}
    >
      {children}
      {!!badge && <span className="absolute right-[calc(50%-22px)] top-0.5 grid h-[18px] min-w-[18px] place-items-center rounded-full bg-[var(--accent)] px-1 text-[11px] font-semibold leading-none text-white">{badge}</span>}
      {on && <span className="absolute -bottom-1 left-1/2 h-[2px] w-12 -translate-x-1/2 rounded-full bg-[var(--accent-hi)]" />}
    </button>
  );
}

function SearchBox({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return (
    <label className="mb-4 flex h-10 items-center gap-2.5 rounded-xl bg-white/[0.06] px-3.5 ring-1 ring-inset ring-white/[0.12] transition-shadow focus-within:ring-[color-mix(in_srgb,var(--accent-hi)_70%,transparent)]">
      <Search className="h-4 w-4 shrink-0 text-white/45" />
      <input value={value} onChange={(e) => onChange(e.target.value)} placeholder={tr("Search")} spellCheck={false} className="w-full bg-transparent text-sm text-white placeholder:text-muted" style={NO_OUTLINE} />
    </label>
  );
}

/** Opens the Multiplayer page (and closes the panel). */
function useOpenMultiplayer() {
  const go = useApp((s) => s.go);
  const close = useSocial((s) => s.closeDrawer);
  return () => (close(), go("multiplayer"));
}

const CARD = "rounded-xl bg-white/[0.04] ring-1 ring-inset ring-[var(--surface-line)]";

/** Squad invites to answer, players asking into my squad, and my squad: the top of the friends tab. */
function SquadNow() {
  const squad = useSquad((s) => s.squad);
  const incoming = useSquad((s) => s.incoming);
  const respond = useSquad((s) => s.respond);
  const answer = useSquad((s) => s.answer);
  const openMp = useOpenMultiplayer();
  const [busy, setBusy] = useState<number | null>(null);
  const me = myId();
  const requests = squad && squad.leader === me ? squad.invites.filter((i) => i.kind === "request") : [];
  const showSquad = !!squad && squadWorthShowing({ players: squad.members.length, phase: squad.phase });
  if (!incoming.length && !requests.length && !showSquad) return null;
  const act = async (id: number, f: () => Promise<void>, then?: () => void) => {
    setBusy(id);
    try {
      await f();
      then?.();
    } finally {
      setBusy(null);
    }
  };
  return (
    <section className="mb-4 flex flex-col gap-2" aria-label={tr("Squad")}>
      {incoming.map((inv) => {
        const full = inv.squad.players >= inv.squad.maxPlayers;
        return (
          <div key={`i${inv.id}`} className={cn(CARD, "flex items-center gap-3 bg-[color-mix(in_srgb,var(--accent)_14%,transparent)] px-3 py-2.5 ring-[color-mix(in_srgb,var(--accent-hi)_30%,transparent)]")}>
            <Avatar p={inv.from} size={38} />
            <span className="min-w-0 flex-1">
              <span className="block truncate text-sm font-semibold text-white">{tr("{0} invited you", inv.from.displayName)}</span>
              <span className="block truncate text-xs text-white/60">
                {inv.squad.phase === "ingame" ? tr("Squad game · {0} · {1}/{2}", inv.squad.buildLabel, inv.squad.players, inv.squad.maxPlayers) : tr("Squad · {0} · {1}/{2}", inv.squad.buildLabel, inv.squad.players, inv.squad.maxPlayers)}
              </span>
            </span>
            <Square label={full ? tr("The squad is full") : tr("Join the squad")} primary disabled={busy === inv.id || full} onClick={() => void act(inv.id, () => respond(inv.id, true), openMp)}>
              <Check className="h-4 w-4" strokeWidth={3} />
            </Square>
            <Square label={tr("Decline")} disabled={busy === inv.id} onClick={() => void act(inv.id, () => respond(inv.id, false))}>
              <X className="h-4 w-4" strokeWidth={3} />
            </Square>
          </div>
        );
      })}
      {requests.map((r) => (
        <div key={`r${r.id}`} className={cn(CARD, "flex items-center gap-3 px-3 py-2.5")}>
          <Avatar p={r.profile} size={38} />
          <span className="min-w-0 flex-1">
            <span className="block truncate text-sm font-semibold text-white">{r.profile.displayName}</span>
            <span className="block truncate text-xs text-white/60">{tr("Wants to join your squad")}</span>
          </span>
          <Square label={tr("Let them in")} primary disabled={busy === r.id || squad!.members.length >= squad!.maxPlayers} onClick={() => void act(r.id, () => answer(r.id, true))}>
            <Check className="h-4 w-4" strokeWidth={3} />
          </Square>
          <Square label={tr("Decline")} disabled={busy === r.id} onClick={() => void act(r.id, () => answer(r.id, false))}>
            <X className="h-4 w-4" strokeWidth={3} />
          </Square>
        </div>
      ))}
      {showSquad && squad && (
        <button type="button" onClick={openMp} className={cn(CARD, "group flex w-full cursor-pointer items-center gap-3 px-3 py-2.5 text-left transition-colors hover:bg-white/[0.07]")} style={NO_OUTLINE}>
          <span className="flex shrink-0 -space-x-2.5">
            {squad.members.slice(0, 4).map((m) => (
              <Avatar key={m.id} p={m} size={30} dot={false} className="rounded-full ring-2 ring-[#151a24]" />
            ))}
          </span>
          <span className="min-w-0 flex-1">
            <span className="block truncate text-sm font-semibold text-white">{tr("Your squad")}</span>
            <span className={cn("block truncate text-xs", squad.phase === "ingame" ? "text-cyan-300" : "text-white/60")}>
              {squad.phase === "ingame" ? tr("In game · {0} · {1}/{2}", squad.buildLabel, squad.members.length, squad.maxPlayers) : tr("In the lobby · {0}/{1}", squad.members.length, squad.maxPlayers)}
            </span>
          </span>
          <ChevronRight className="h-4 w-4 shrink-0 text-white/40 transition-colors group-hover:text-white" />
        </button>
      )}
    </section>
  );
}

function FriendsList() {
  const friends = useSocial((s) => s.friends);
  const openDrawer = useSocial((s) => s.openDrawer);
  const squad = useSquad((s) => s.squad);
  const friendSquads = useSquad((s) => s.friendSquads);
  const [q, setQ] = useState("");
  const shown = useMemo(() => {
    const k = q.trim().toLowerCase();
    return k ? friends.filter((f) => f.displayName.toLowerCase().includes(k) || f.username.toLowerCase().includes(k)) : friends;
  }, [friends, q]);
  const acts = useMemo(() => new Map(friends.map((f) => [f.id, friendActivity(f, squad, friendSquads)])), [friends, squad, friendSquads]);
  // my squad first, then friends in a squad, in game, in the launcher
  const rank = (p: SocialProfile) => (acts.get(p.id)?.mine ? 0 : acts.get(p.id)?.squad ? 1 : p.status === "playing" ? 2 : p.status === "launcher" ? 3 : 4);
  const on = shown.filter(isOnline).sort((a, b) => rank(a) - rank(b));
  const off = shown.filter((p) => !isOnline(p));
  if (friends.length === 0) {
    return (
      <div className="flex flex-col items-center rounded-2xl bg-white/[0.03] px-5 py-7 text-center ring-1 ring-inset ring-[var(--surface-line)]">
        <span className="grid h-14 w-14 place-items-center rounded-full bg-[color-mix(in_srgb,var(--accent)_22%,transparent)] text-[var(--accent-hi)] ring-1 ring-inset ring-[color-mix(in_srgb,var(--accent-hi)_35%,transparent)]">
          <Users className="h-6 w-6" />
        </span>
        <p className="mt-3 text-[15px] font-semibold text-white">{tr("No friends yet")}</p>
        <p className="mt-1 text-[13px] leading-snug text-white/55">{tr("Add friends by username to see when they're playing.")}</p>
        <Button variant="primary" size="sm" className="mt-4 !h-9 px-4" onClick={() => openDrawer("add")}>
          <UserPlus className="h-4 w-4" /> {tr("Add a friend")}
        </Button>
      </div>
    );
  }
  return (
    <>
      <SquadNow />
      <SearchBox value={q} onChange={setQ} />
      {on.length > 0 && (
        <Group label={tr("Online")} n={on.length}>
          {on.map((p) => (
            <FriendRow key={p.id} p={p} a={acts.get(p.id)!} />
          ))}
        </Group>
      )}
      {off.length > 0 && (
        <Group label={tr("Offline")} n={off.length}>
          {off.map((p) => (
            <FriendRow key={p.id} p={p} a={acts.get(p.id)!} />
          ))}
        </Group>
      )}
      {shown.length === 0 && <p className="py-6 text-center text-sm text-white/50">{tr("No friend matches “{0}”.", q)}</p>}
    </>
  );
}

function Group({ label, n, children }: { label: string; n: number; children: React.ReactNode }) {
  return (
    <section className="mb-3">
      <h3 className="label-micro pb-2 text-white/50">
        {label} <span className="text-white/30">{n}</span>
      </h3>
      <ul className="-mx-2">{children}</ul>
    </section>
  );
}

/** The pill on a friend's row: invite them to my squad, or ask to join theirs. */
const PILL = "flex h-7 shrink-0 items-center gap-1 rounded-full px-2.5 text-[12px] font-semibold transition-colors";

function FriendRow({ p, a }: { p: SocialProfile; a: FriendActivity }) {
  const view = useSocial((s) => s.view);
  const remove = useSocial((s) => s.remove);
  const squad = useSquad((s) => s.squad);
  const invite = useSquad((s) => s.invite);
  const request = useSquad((s) => s.request);
  const [menu, setMenu] = useState(false);
  const [busy, setBusy] = useState(false);
  const action = friendAction(p, a, squad);
  const full = !!squad && squad.members.length >= squad.maxPlayers;
  const alreadyInvited = !!squad?.invites.some((i) => i.kind === "invite" && i.profile.id === p.id);
  const run = (f: () => Promise<void>) => {
    setBusy(true);
    void f().finally(() => setBusy(false));
  };
  const tone = !isOnline(p) ? "text-muted" : a.mine ? "text-[var(--accent-hi)]" : a.squad ? "text-cyan-300" : presenceTone(p.status);
  return (
    <li className="group relative flex items-center gap-2.5 rounded-lg px-2 py-2 transition-colors hover:bg-white/[0.05]">
      <button type="button" className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 text-left" onClick={() => view(p)}>
        <Avatar p={p} size={40} />
        <span className="min-w-0">
          <span className={cn("block truncate text-sm font-semibold", isOnline(p) ? "text-white" : "text-white/80")}>{p.displayName}</span>
          <span className={cn("flex items-center gap-1 truncate text-xs", tone)} title={a.line}>
            {(a.mine || a.squad) && isOnline(p) && <Gamepad2 className="h-3 w-3 shrink-0" aria-hidden />}
            <span className="truncate">{a.line}</span>
          </span>
        </span>
      </button>
      {action === "invite" && (
        <button type="button" disabled={busy} onClick={() => run(() => invite(p.id))} title={tr("Invite {0} to your squad", p.displayName)} className={cn(PILL, "cursor-pointer bg-white/[0.1] text-white hover:bg-white/[0.18] disabled:opacity-50")} style={NO_OUTLINE}>
          <UserPlus className="h-3.5 w-3.5" aria-hidden /> {tr("Invite")}
        </button>
      )}
      {action === "join" && a.squad && (
        <button type="button" disabled={busy} onClick={() => run(() => request(a.squad!.id))} title={tr("Ask to join their squad")} className={cn(PILL, "cursor-pointer bg-white text-[#111] hover:bg-white/85 disabled:opacity-50")} style={NO_OUTLINE}>
          <LogIn className="h-3.5 w-3.5" aria-hidden /> {tr("Join")}
        </button>
      )}
      {(action === "invited" || action === "asked") && <span className={cn(PILL, "bg-white/[0.05] text-white/50")}>{action === "invited" ? tr("Invited") : tr("Asked")}</span>}
      <div className="relative">
        <button
          type="button"
          aria-label={tr("More")}
          onClick={() => setMenu((m) => !m)}
          className="grid h-7 w-7 cursor-pointer place-items-center rounded-md text-white/50 opacity-0 transition hover:bg-white/10 hover:text-white focus:opacity-100 group-hover:opacity-100"
        >
          <MoreHorizontal className="h-4 w-4" />
        </button>
        <Popover float open={menu} onClose={() => setMenu(false)} className="w-[180px]">
          <MenuItem icon={<UserRound className="h-4 w-4" />} onClick={() => (setMenu(false), view(p))}>
            {tr("View profile")}
          </MenuItem>
          {isOnline(p) && !a.mine && !alreadyInvited && !full && (
            <MenuItem icon={<UserPlus className="h-4 w-4" />} onClick={() => (setMenu(false), run(() => invite(p.id)))}>
              {tr("Invite to your squad")}
            </MenuItem>
          )}
          {a.theirs?.canAsk && !a.theirs.requested && a.theirs.players < a.theirs.maxPlayers && (
            <MenuItem icon={<LogIn className="h-4 w-4" />} onClick={() => (setMenu(false), run(() => request(a.theirs!.id)))}>
              {tr("Ask to join their squad")}
            </MenuItem>
          )}
          <MenuItem danger icon={<UserMinus className="h-4 w-4" />} onClick={() => (setMenu(false), p.friendshipId && void remove(p.friendshipId))}>
            {tr("Remove friend")}
          </MenuItem>
        </Popover>
      </div>
    </li>
  );
}

/** A square icon button: white for the main action (accept), grey for the other (decline, cancel). */
function Square({ label, primary, disabled, onClick, children }: { label: string; primary?: boolean; disabled?: boolean; onClick: () => void; children: React.ReactNode }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      disabled={disabled}
      onClick={onClick}
      className={cn(
        "grid h-9 w-9 shrink-0 cursor-pointer place-items-center rounded-lg transition disabled:opacity-50",
        primary ? "bg-white text-[#111] hover:bg-white/85" : "bg-white/[0.1] text-white hover:bg-white/[0.16]",
      )}
    >
      {children}
    </button>
  );
}

function AddAndRequests() {
  const send = useSocial((s) => s.sendRequest);
  const me = useSocial((s) => s.me);
  const incoming = useSocial((s) => s.incoming);
  const outgoing = useSocial((s) => s.outgoing);
  const respond = useSocial((s) => s.respond);
  const remove = useSocial((s) => s.remove);
  const view = useSocial((s) => s.view);
  const [name, setName] = useState("");
  const [sending, setSending] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState<number | null>(null);
  const valid = /^[A-Za-z0-9_]{3,20}$/.test(name.trim());
  const submit = async () => {
    if (!valid || sending) return;
    setSending(true);
    setResult(null);
    try {
      const r = await send(name);
      setResult({ ok: true, text: r === "accepted" ? tr("{0} had already asked you: you're friends now.", name.trim()) : tr("Request sent to {0}.", name.trim()) });
      setName("");
    } catch (e) {
      setResult({ ok: false, text: socialMessage(e) });
    } finally {
      setSending(false);
    }
  };
  const act = async (id: number, f: () => Promise<void>) => {
    setBusy(id);
    setResult(null);
    try {
      await f();
    } catch (e) {
      setResult({ ok: false, text: socialMessage(e) });
    } finally {
      setBusy(null);
    }
  };
  return (
    <>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <label className="flex h-11 items-center gap-2.5 rounded-xl bg-white/[0.06] pl-3.5 pr-1 ring-1 ring-inset ring-white/[0.12] transition-shadow focus-within:ring-[color-mix(in_srgb,var(--accent-hi)_70%,transparent)]">
          <AtSign className="h-4 w-4 shrink-0 text-white/45" />
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={tr("Username")}
            spellCheck={false}
            autoFocus
            maxLength={20}
            className="w-full bg-transparent text-sm text-white placeholder:text-muted" style={NO_OUTLINE}
          />
          <Button type="submit" variant="primary" size="sm" className="!h-9 shrink-0 rounded-lg px-3.5" loading={sending} disabled={!valid}>
            {tr("Add")}
          </Button>
        </label>
      </form>
      {result && <p className={cn("mt-2 text-[13px]", result.ok ? "text-ok" : "text-bad")}>{tr(result.text)}</p>}

      {incoming.length > 0 && (
        <div className="mt-6">
          <Group label={tr("Received")} n={incoming.length}>
            {incoming.map((p) => (
              <li key={p.friendshipId} className="flex items-center gap-3 rounded-lg px-2 py-2 hover:bg-white/[0.05]">
                <button type="button" className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 text-left" onClick={() => view(p)}>
                  <Avatar p={p} size={40} dot={false} />
                  <span className="min-w-0">
                    <span className="block truncate text-sm font-semibold text-white">{p.displayName}</span>
                    <span className="block truncate text-xs text-muted">@{p.username}</span>
                  </span>
                </button>
                <Square label={tr("Accept")} primary disabled={busy === p.friendshipId} onClick={() => act(p.friendshipId!, () => respond(p.friendshipId!, true))}>
                  <Check className="h-4 w-4" strokeWidth={3} />
                </Square>
                <Square label={tr("Decline")} disabled={busy === p.friendshipId} onClick={() => act(p.friendshipId!, () => respond(p.friendshipId!, false))}>
                  <X className="h-4 w-4" strokeWidth={3} />
                </Square>
              </li>
            ))}
          </Group>
        </div>
      )}
      {outgoing.length > 0 && (
        <div className={incoming.length ? "mt-2" : "mt-6"}>
          <Group label={tr("Sent")} n={outgoing.length}>
            {outgoing.map((p) => (
              <li key={p.friendshipId} className="flex items-center gap-3 rounded-lg px-2 py-2 hover:bg-white/[0.05]">
                <Avatar p={p} size={40} dot={false} />
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-sm font-semibold text-white">{p.displayName}</span>
                  <span className="block truncate text-xs text-muted">{p.sentAt ? tr("Sent {0}", ago(p.sentAt)) : "@" + p.username}</span>
                </span>
                <Square label={tr("Cancel request")} disabled={busy === p.friendshipId} onClick={() => act(p.friendshipId!, () => remove(p.friendshipId!))}>
                  <X className="h-4 w-4" strokeWidth={3} />
                </Square>
              </li>
            ))}
          </Group>
        </div>
      )}
      {incoming.length === 0 && outgoing.length === 0 && (
        <div className="mt-4 flex items-center gap-3 rounded-xl bg-white/[0.03] px-3.5 py-3 ring-1 ring-inset ring-[var(--surface-line)]">
          <Inbox className="h-4 w-4 shrink-0 text-white/40" />
          <span className="text-[13px] text-white/55">{tr("No pending requests")}</span>
        </div>
      )}
      {me && <ShareName username={me.username} />}
    </>
  );
}

/** "Your username" with Copy: what to send a friend so they can add you. */
function ShareName({ username }: { username: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="mt-4 flex items-center gap-3 rounded-xl bg-[color-mix(in_srgb,var(--accent)_12%,transparent)] px-3.5 py-3 ring-1 ring-inset ring-[color-mix(in_srgb,var(--accent-hi)_25%,transparent)]">
      <span className="min-w-0 flex-1">
        <span className="block text-[11px] uppercase tracking-[0.12em] text-white/50">{tr("Your username")}</span>
        <span className="selectable block truncate text-[15px] font-semibold text-white">@{username}</span>
      </span>
      <button
        type="button"
        onClick={() => void navigator.clipboard.writeText(username).then(() => (setCopied(true), setTimeout(() => setCopied(false), 1500)))}
        className="flex h-8 shrink-0 cursor-pointer items-center gap-1.5 rounded-lg bg-white/[0.08] px-2.5 text-[12px] font-medium text-white/85 transition-colors hover:bg-white/[0.14] hover:text-white"
        style={NO_OUTLINE}
      >
        {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
        {copied ? tr("Copied") : tr("Copy")}
      </button>
    </div>
  );
}
