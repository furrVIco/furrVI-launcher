// Multiplayer, squad style (2026-12-10): Host (your squad: 2 to 4 players in all, each as Lucia or Jason; the leader
// picks the build, the limit and drops the spawn pin on the map, then starts everyone's game), Join (invites to you,
// friends' squads to ask into) and Servers (the server browser, for now the current page). Everything is the squad
// store (stores/squad.ts, Supabase + Realtime); the browser preview simulates a squad.
import { useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Check, ChevronDown, Crown, Gamepad2, Link2, Loader2, LogIn, LogOut, MapPin, Minus, MoreHorizontal, Plus, Search, Server, ShieldBan, ShieldCheck, UserMinus, UserPlus, Users, Wifi, WifiOff, X } from "lucide-react";
import { PageHeader, PageTabs } from "@/components/ui/primitives";
import { Button } from "@/components/ui/button";
import { Avatar, Popover } from "@/components/social/parts";
import { ServersView } from "@/components/multiplayer/ServersView";
import { LeonidaMap } from "@/components/multiplayer/LeonidaMap";
import { presenceLine, useSocial, type SocialProfile } from "@/stores/social";
import { myId, netIssue, savedTsInvite, useSquad, type IncomingInvite, type Spawn, type Squad, type SquadBrief, type SquadInvite, type SquadMember } from "@/stores/squad";
import { useApp } from "@/stores/app";
import { buildOptions, CHARACTERS, type BuildOption, type CharacterId } from "@/lib/mpPlay";
import { api, isTauri, openExternalUrl, type TailscaleStatus } from "@/services/api";
import { DEMO } from "@/lib/demo";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

type Tab = "host" | "join" | "servers";

const COLS: Record<number, string> = { 2: "@[700px]:grid-cols-2", 3: "@[700px]:grid-cols-3", 4: "@[700px]:grid-cols-4" };
const MAX_PLAYERS = 4;
/** z for "on the ground wherever the pin is" (the game finds the ground there) */
const GROUND_Z = -10000;
const portrait = (c: CharacterId) => `/assets/mp/characters/${c}.webp`;
const charName = (c: CharacterId) => CHARACTERS.find((x) => x.id === c)?.name ?? c;

/** My squad, or me alone as the leader of one that isn't made yet (it is, on the first invite or change). */
function useMySquad(): { squad: Squad; me: string; real: boolean } {
  const squad = useSquad((s) => s.squad);
  const socialMe = useSocial((s) => s.me);
  const me = myId() ?? "me";
  return useMemo(() => {
    if (squad) return { squad, me, real: true };
    const p: SocialProfile = socialMe ?? { id: me, username: "you", displayName: tr("You"), avatarUrl: null, banner: null, status: "launcher", activity: null, lastSeen: null, playtimeSeconds: 0, memberSince: "", friends: 0 };
    const alone: Squad = {
      id: "",
      leader: me,
      maxPlayers: MAX_PLAYERS,
      build: "max",
      buildLabel: "MAX",
      spawn: null,
      phase: "lobby",
      hostAddr: null,
      startedAt: null,
      members: [{ ...p, id: me, character: "lucia", ready: false, joinedAt: "" }],
      invites: [],
    };
    return { squad: alone, me, real: false };
  }, [squad, socialMe, me]);
}

export function MultiplayerSquad({ onOldPage }: { onOldPage?: () => void }) {
  const { squad, me, real } = useMySquad();
  const st = useSquad();
  const friends = useSocial((s) => s.friends);
  const iLead = squad.leader === me;
  const [tab, setTab] = useState<Tab>(iLead ? "host" : "join");
  // joining someone's squad (an invite, a request let in) takes you to it
  const leader = squad.leader;
  useEffect(() => setTab((t) => (t === "servers" ? t : leader === me ? "host" : "join")), [leader, me]);

  const invite = st.incoming[0] ?? null;
  const showSquad = (tab === "host" && iLead) || (tab === "join" && !iLead);
  const signedOut = !DEMO && !myId();

  return (
    <div className="@container">
      <PageHeader
        image="/assets/pages/tools.webp"
        eyebrow={tr("Multiplayer")}
        title={tr("Play together")}
        description={tr("Host a squad or join a friend's, and play in one Vice City. Everyone gets their own screen.")}
        right={
          <PageTabs<Tab>
            label="Multiplayer sections"
            tabs={[
              { id: "host", label: "Host", icon: Crown },
              { id: "join", label: st.incoming.length ? `Join · ${st.incoming.length}` : "Join", icon: LogIn },
              { id: "servers", label: "Servers", icon: Server },
            ]}
            value={tab}
            onChange={setTab}
          />
        }
      />

      {signedOut ? (
        <section className="glass rounded-[24px] p-6 text-[15px] text-soft">{tr("Sign in to play with friends.")}</section>
      ) : (
        <>
          <AnimatePresence>{invite && tab !== "join" && <InviteBanner key={invite.id} inv={invite} />}</AnimatePresence>
          {st.error && <p className="mb-4 rounded-2xl bg-bad/10 px-4 py-3 text-[13.5px] text-[#ffb0b0] ring-1 ring-inset ring-bad/30">{st.error}</p>}

          {tab === "servers" ? (
            <ServersView aside={<NetworkCard />} onDev={onOldPage} />
          ) : (
          <div className="grid gap-5 @[900px]:grid-cols-[minmax(0,1fr)_minmax(300px,380px)]">
            {tab === "host" && !iLead && (
              <ElsewhereCard name={squad.members.find((m) => m.id === squad.leader)?.displayName ?? ""} onShow={() => setTab("join")} onLeave={() => void st.leave()} />
            )}
            {tab === "join" && iLead && <JoinPanel incoming={st.incoming} hosting={st.hosting} />}
            {showSquad && <SquadCard squad={squad} me={me} real={real} friends={friends} />}

            <aside className="flex flex-col gap-5">
              <SpawnPanel squad={squad} canEdit={iLead && squad.phase === "lobby"} />
              <NetworkCard squad={squad} me={me} />
            </aside>
          </div>
          )}
        </>
      )}
    </div>
  );
}

// ---- the squad -------------------------------------------------------------------------------------------------

function SquadCard({ squad, me, real, friends }: { squad: Squad; me: string; real: boolean; friends: SocialProfile[] }) {
  const st = useSquad();
  const iLead = squad.leader === me;
  const mine = squad.members.find((m) => m.id === me);
  const invited = squad.invites.filter((i) => i.kind === "invite");
  const requests = squad.invites.filter((i) => i.kind === "request");
  const taken = squad.members.length + invited.length;
  const full = squad.members.length >= squad.maxPlayers;
  const inSquad = new Set([...squad.members.map((m) => m.id), ...invited.map((i) => i.profile.id)]);
  const ready = squad.members.filter((m) => m.ready).length;
  const leaderName = squad.members.find((m) => m.id === squad.leader)?.displayName ?? "";
  // no Tailscale, no game with the host: say so instead of showing "Ready" for a player who can't join
  const readyUp = () => {
    const issue = mine && !mine.ready ? netIssue(mine, false) : null;
    if (issue === "none" || issue === "off") {
      useApp.getState().toast({ kind: "error", title: tr(NET_TEXT[issue]), body: tr("Set it up in the Tailscale card on this page, then ready up.") });
      return;
    }
    if (issue === "reach") useApp.getState().toast({ kind: "info", title: tr("Your PC can't see {0}'s PC yet", leaderName), body: tr("Join the host's Tailscale (the Tailscale card on this page), or your game won't find theirs.") });
    void st.setMe({ ready: !mine?.ready });
  };
  const slots = taken < squad.maxPlayers ? taken + 1 : taken;

  return (
    <section className="glass self-start rounded-[24px] p-[clamp(18px,2.2vh,26px)]">
      <div className="flex items-center gap-3">
        <Users className="size-5 text-soft" aria-hidden />
        <h2 className="text-[19px] font-semibold tracking-[-0.015em] text-strong">{iLead ? tr("Your squad") : tr("{0}'s squad", leaderName)}</h2>
        <span className="rounded-full bg-ok/15 px-2.5 py-0.5 text-[13px] font-semibold tabular-nums text-ok ring-1 ring-inset ring-ok/30">
          {squad.members.length} / {squad.maxPlayers}
        </span>
        <div className="ml-auto flex items-center gap-2">
          <InviteButton friends={friends} inSquad={inSquad} full={full} onInvite={(p) => void st.invite(p.id)} />
          {real && squad.members.length > 1 && (
            <Button size="sm" variant="danger" onClick={() => void st.leave()} title={iLead ? tr("Someone else in the squad becomes its leader") : undefined}>
              <LogOut className="size-4" aria-hidden /> {tr("Leave")}
            </Button>
          )}
        </div>
      </div>

      {iLead && requests.length > 0 && (
        <div className="mt-4 flex flex-col gap-2">
          {requests.map((r) => (
            <div key={r.id} className="flex items-center gap-3 rounded-2xl bg-cyan-300/[0.06] px-3 py-2.5 ring-1 ring-inset ring-cyan-300/25">
              <Avatar p={r.profile} size={34} />
              <p className="min-w-0 flex-1 truncate text-[14px] text-strong">{tr("{0} wants to join", r.profile.displayName)}</p>
              <Button size="sm" variant="ghost" onClick={() => void st.answer(r.id, false)}>
                {tr("Decline")}
              </Button>
              <Button size="sm" variant="primary" onClick={() => void st.answer(r.id, true)} disabled={full}>
                {tr("Let in")}
              </Button>
            </div>
          ))}
        </div>
      )}

      <div className={cn("mt-5 grid grid-cols-2 gap-3", COLS[Math.min(Math.max(slots, 2), 4)])}>
        {squad.members.map((m) => (
          <MemberSlot key={m.id} m={m} leader={m.id === squad.leader} you={m.id === me} manage={iLead && m.id !== me} inGame={squad.phase === "ingame"} />
        ))}
        {invited.map((i) => (
          <InvitedSlot key={i.id} inv={i} canCancel={iLead || i.byUser === me} />
        ))}
        {taken < squad.maxPlayers && <EmptySlot friends={friends} inSquad={inSquad} onInvite={(p) => void st.invite(p.id)} />}
      </div>

      {/* what you play as, the build and the size; Start / Ready */}
      <div className="mt-5 flex flex-wrap items-center gap-2.5 border-t border-white/[0.08] pt-5">
        <CharacterChip value={mine?.character ?? "lucia"} onChange={(c) => void st.setMe({ character: c })} locked={squad.phase === "ingame"} />
        <BuildChip squad={squad} locked={!iLead || squad.phase === "ingame"} />
        {iLead && squad.phase === "lobby" && <LimitChip value={squad.maxPlayers} min={Math.max(2, squad.members.length)} onChange={(n) => void st.set({ maxPlayers: n })} />}
        <div className="ml-auto flex items-center gap-3">
          {st.starting ? (
            <span className="flex items-center gap-2 text-[14px] text-soft">
              <Loader2 className="size-4 animate-spin" aria-hidden /> {iLead ? tr("Starting everyone's game…") : tr("Starting your game…")}
            </span>
          ) : squad.phase === "ingame" ? (
            <InGame squad={squad} iLead={iLead} />
          ) : (
            <>
              <span className="text-[13px] tabular-nums text-muted">{tr("{0} of {1} ready", ready, squad.members.length)}</span>
              {iLead ? (
                <Button variant="primary" size="lg" onClick={() => void st.start()} title={squad.members.length < 2 ? tr("You can start alone too: friends join when they're in") : undefined}>
                  {tr("Start")}
                </Button>
              ) : (
                <Button variant={mine?.ready ? "secondary" : "primary"} size="lg" onClick={readyUp}>
                  {mine?.ready ? tr("Not ready") : tr("Ready up")}
                </Button>
              )}
            </>
          )}
        </div>
      </div>
    </section>
  );
}

const slotBox = "group relative flex flex-col overflow-hidden rounded-[18px] bg-white/[0.04] text-center ring-1 ring-inset ring-white/[0.09]";

function MemberSlot({ m, leader, you, manage, inGame }: { m: SquadMember; leader: boolean; you: boolean; manage: boolean; inGame: boolean }) {
  const offline = m.status === "offline";
  const issue = offline ? null : netIssue(m, leader);
  return (
    <motion.div layout initial={{ opacity: 0, scale: 0.96 }} animate={{ opacity: 1, scale: 1 }} className={cn(slotBox, m.ready && "ring-ok/30")}>
      {/* the character they play, with who they are on top */}
      <div className="relative aspect-[5/4] w-full bg-[#14161d]">
        <img src={portrait(m.character)} alt={charName(m.character)} className="absolute inset-0 size-full object-cover object-[50%_25%]" draggable={false} />
        <div className="absolute inset-x-0 bottom-0 h-1/3 bg-gradient-to-t from-[#0d0f14] to-transparent" />
        {leader && (
          <span className="absolute left-2.5 top-2.5 grid size-8 place-items-center rounded-full bg-black/45 backdrop-blur" title={tr("Squad leader")}>
            <Crown className="size-[17px] fill-amber-300 text-amber-300" aria-label={tr("Squad leader")} />
          </span>
        )}
        {manage && <PlayerMenu m={m} />}
      </div>
      <div className="px-3 pb-3.5 pt-2.5">
        <p className="truncate text-[15px] font-semibold text-strong">
          {m.displayName}
          {you && <span className="text-muted"> ({tr("you")})</span>}
        </p>
        <p className={cn("mt-1 flex items-center justify-center gap-1.5 text-[13px] font-medium", offline ? "text-muted" : inGame || m.ready ? "text-ok" : "text-muted")}>
          <span className={cn("size-2 rounded-full", offline ? "bg-white/20" : inGame || m.ready ? "bg-ok shadow-[0_0_8px_rgb(74_222_128/0.7)]" : "bg-white/30")} aria-hidden />
          {offline ? tr("Offline") : inGame ? (m.status === "playing" ? tr("In game") : tr("Joining")) : m.ready || leader ? (leader && !m.ready ? tr("Leader") : tr("Ready")) : tr("Not ready")}
        </p>
        {issue && (
          <p className="mt-1 flex items-center justify-center gap-1 text-[12px] font-medium text-warn" title={tr("They can't join the host's game until this is sorted (the Tailscale card on this page).")}>
            <WifiOff className="size-3 shrink-0" aria-hidden /> <span className="truncate">{tr(NET_SHORT[issue])}</span>
          </p>
        )}
      </div>
    </motion.div>
  );
}

/** The leader's ⋯ on another player: make leader, kick, ban (ban asks once more). */
function PlayerMenu({ m }: { m: SquadMember }) {
  const st = useSquad();
  const [open, setOpen] = useState(false);
  const [sure, setSure] = useState(false);
  const item = "flex w-full cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-left text-[14px] text-soft hover:bg-white/[0.07] hover:text-strong";
  const close = () => (setOpen(false), setSure(false));
  return (
    <div className="absolute right-2 top-2">
      <button
        type="button"
        onClick={() => setOpen(true)}
        aria-label={tr("Options for {0}", m.displayName)}
        className={cn(
          "grid size-8 cursor-pointer place-items-center rounded-full bg-black/45 text-white/90 backdrop-blur transition hover:bg-black/70",
          open ? "opacity-100" : "opacity-0 focus-visible:opacity-100 group-hover:opacity-100",
        )}
      >
        <MoreHorizontal className="size-4" aria-hidden />
      </button>
      <Popover open={open} onClose={close} float className="w-56 p-1.5">
        <button type="button" className={item} onClick={() => (void st.makeLeader(m.id), close())}>
          <Crown className="size-4" aria-hidden /> {tr("Make leader")}
        </button>
        <button type="button" className={item} onClick={() => (void st.kick(m.id, false), close())}>
          <UserMinus className="size-4" aria-hidden /> {tr("Kick")}
        </button>
        <button type="button" className={cn(item, "text-[#ff8f8f] hover:text-[#ffb0b0]")} onClick={() => (sure ? (void st.kick(m.id, true), close()) : setSure(true))}>
          <ShieldBan className="size-4" aria-hidden /> {sure ? tr("Click again to ban {0}", m.displayName) : tr("Ban")}
        </button>
      </Popover>
    </div>
  );
}

function InvitedSlot({ inv, canCancel }: { inv: SquadInvite; canCancel: boolean }) {
  const st = useSquad();
  return (
    <motion.div layout initial={{ opacity: 0, scale: 0.96 }} animate={{ opacity: 1, scale: 1 }} className={cn(slotBox, "items-center justify-center px-3 py-6")}>
      {canCancel && (
        <button
          type="button"
          onClick={() => void st.answer(inv.id, false)}
          title={tr("Take back the invite")}
          className="absolute right-2 top-2 grid size-7 cursor-pointer place-items-center rounded-full text-muted opacity-0 transition hover:bg-white/10 hover:text-strong group-hover:opacity-100"
        >
          <X className="size-4" aria-hidden />
        </button>
      )}
      <Avatar p={inv.profile} size={56} dot={false} className="opacity-60" />
      <p className="mt-3 max-w-full truncate text-[15px] font-semibold text-strong">{inv.profile.displayName}</p>
      <p className="mt-1 flex items-center gap-1.5 text-[13px] font-medium text-amber-300">
        <span className="size-2.5 rounded-full ring-[1.5px] ring-amber-300" aria-hidden /> {tr("Invited")}
      </p>
    </motion.div>
  );
}

function EmptySlot({ friends, inSquad, onInvite }: { friends: SocialProfile[]; inSquad: Set<string>; onInvite: (p: SocialProfile) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="relative">
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="flex h-full min-h-[236px] w-full cursor-pointer flex-col items-center justify-center gap-2 rounded-[18px] border-[1.5px] border-dashed border-white/15 text-muted transition hover:border-white/30 hover:bg-white/[0.03] hover:text-soft"
      >
        <Plus className="size-6" aria-hidden />
        <span className="text-[14px] font-medium">{tr("Invite a friend")}</span>
      </button>
      <Popover open={open} onClose={() => setOpen(false)} float className="w-72">
        <InviteList friends={friends} inSquad={inSquad} onInvite={(p) => (onInvite(p), setOpen(false))} />
      </Popover>
    </div>
  );
}

function InviteButton({ friends, inSquad, full, onInvite }: { friends: SocialProfile[]; inSquad: Set<string>; full: boolean; onInvite: (p: SocialProfile) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="relative">
      <Button size="sm" onClick={() => setOpen(true)} disabled={full}>
        <UserPlus className="size-4" aria-hidden /> {tr("Invite")}
      </Button>
      <Popover open={open} onClose={() => setOpen(false)} float className="w-72">
        <InviteList friends={friends} inSquad={inSquad} onInvite={(p) => (onInvite(p), setOpen(false))} />
      </Popover>
    </div>
  );
}

function InviteList({ friends, inSquad, onInvite }: { friends: SocialProfile[]; inSquad: Set<string>; onInvite: (p: SocialProfile) => void }) {
  const [q, setQ] = useState("");
  const list = friends.filter((f) => f.status !== "offline" && !inSquad.has(f.id) && f.displayName.toLowerCase().includes(q.toLowerCase()));
  return (
    <div className="p-2">
      <label className="mb-1 flex items-center gap-2 rounded-xl bg-white/[0.06] px-3 py-2 ring-1 ring-inset ring-white/10">
        <Search className="size-4 text-muted" aria-hidden />
        <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={tr("Search friends")} className="w-full bg-transparent text-[14px] text-strong outline-none placeholder:text-muted" autoFocus />
      </label>
      {list.length ? (
        list.map((f) => (
          <button key={f.id} type="button" onClick={() => onInvite(f)} className="flex w-full cursor-pointer items-center gap-3 rounded-xl px-2 py-2 text-left hover:bg-white/[0.07]">
            <Avatar p={f} size={34} />
            <span className="min-w-0 flex-1">
              <span className="block truncate text-[14px] font-medium text-strong">{f.displayName}</span>
              <span className="block truncate text-[12px] text-muted">{presenceLine(f)}</span>
            </span>
            <UserPlus className="size-4 text-soft" aria-hidden />
          </button>
        ))
      ) : (
        <p className="px-2 py-3 text-[13px] text-muted">{tr("No online friends to invite.")}</p>
      )}
    </div>
  );
}

// ---- the chips under the squad ---------------------------------------------------------------------------------

const chip = "flex h-11 cursor-pointer items-center gap-2.5 rounded-full bg-white/[0.06] pl-1.5 pr-3.5 text-[14px] ring-1 ring-inset ring-white/[0.1] hover:bg-white/[0.1] disabled:cursor-default disabled:hover:bg-white/[0.06]";

function CharacterChip({ value, onChange, locked }: { value: CharacterId; onChange: (c: CharacterId) => void; locked: boolean }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="relative">
      <button type="button" className={chip} onClick={() => setOpen(true)} disabled={locked}>
        <img src={portrait(value)} alt="" className="size-8 rounded-full object-cover object-[50%_20%]" />
        <span className="text-left leading-tight">
          <span className="block text-[11px] uppercase tracking-[0.1em] text-muted">{tr("Playing as")}</span>
          <span className="block font-medium text-strong">{charName(value)}</span>
        </span>
        {!locked && <ChevronDown className="size-4 text-muted" aria-hidden />}
      </button>
      <Popover open={open} onClose={() => setOpen(false)} float className="w-[300px] p-2">
        <div className="grid grid-cols-2 gap-2">
          {CHARACTERS.map((c) => (
            <button
              key={c.id}
              type="button"
              onClick={() => (onChange(c.id), setOpen(false))}
              className={cn(
                "group/c relative cursor-pointer overflow-hidden rounded-2xl ring-1 ring-inset transition",
                c.id === value ? "ring-2 ring-[rgb(236_72_153)]" : "ring-white/10 hover:ring-white/30",
              )}
            >
              <img src={portrait(c.id)} alt="" className="aspect-[4/5] w-full object-cover transition group-hover/c:scale-[1.03]" />
              <span className="absolute inset-x-0 bottom-0 flex items-center justify-center gap-1.5 bg-gradient-to-t from-black/85 to-transparent pb-2 pt-6 text-[14px] font-semibold text-white">
                {c.id === value && <Check className="size-4 text-ok" aria-hidden />} {c.name}
              </span>
            </button>
          ))}
        </div>
      </Popover>
    </div>
  );
}

function BuildChip({ squad, locked }: { squad: Squad; locked: boolean }) {
  const st = useSquad();
  const [open, setOpen] = useState(false);
  const [opts, setOpts] = useState<BuildOption[]>(DEMO ? [{ value: "max", label: "MAX" }, { value: "custom:astra", label: "ASTRA" }, { value: "custom:potato", label: "POTATO" }, { value: "high", label: "HIGH" }] : []);
  useEffect(() => {
    if (!DEMO && !locked) void buildOptions().then(setOpts);
  }, [locked]);
  return (
    <div className="relative">
      <button type="button" className={cn(chip, "pl-3.5")} onClick={() => setOpen(true)} disabled={locked} title={locked ? tr("The squad leader picks this") : undefined}>
        <Gamepad2 className="size-4 text-muted" aria-hidden />
        <span className="text-left leading-tight">
          <span className="block text-[11px] uppercase tracking-[0.1em] text-muted">{tr("Build")}</span>
          <span className="block font-medium text-strong">{squad.buildLabel}</span>
        </span>
        {!locked && <ChevronDown className="size-4 text-muted" aria-hidden />}
      </button>
      <Popover open={open} onClose={() => setOpen(false)} float className="w-56 p-1.5">
        {opts.map((o) => (
          <button
            key={o.value}
            type="button"
            onClick={() => (void st.set({ build: o.value, buildLabel: o.label }), setOpen(false))}
            className="flex w-full cursor-pointer items-center justify-between rounded-xl px-3 py-2 text-left text-[14px] text-soft hover:bg-white/[0.07] hover:text-strong"
          >
            {o.label}
            {o.value === squad.build && <Check className="size-4 text-ok" aria-hidden />}
          </button>
        ))}
      </Popover>
    </div>
  );
}

/** How many players the squad takes, the leader included: never below who's already in it. */
function LimitChip({ value, min, onChange }: { value: number; min: number; onChange: (n: number) => void }) {
  const step = "grid size-7 cursor-pointer place-items-center rounded-full text-soft hover:bg-white/10 hover:text-strong disabled:cursor-default disabled:opacity-30 disabled:hover:bg-transparent";
  return (
    <div className={cn(chip, "cursor-default gap-2 pl-3.5 pr-1.5 hover:bg-white/[0.06]")}>
      <Users className="size-4 text-muted" aria-hidden />
      <span className="text-left leading-tight">
        <span className="block text-[11px] uppercase tracking-[0.1em] text-muted">{tr("Players")}</span>
        <span className="block font-medium tabular-nums text-strong">{tr("Up to {0}", value)}</span>
      </span>
      <span className="ml-1 flex items-center">
        <button type="button" className={step} onClick={() => onChange(value - 1)} disabled={value <= min} aria-label={tr("Fewer players")}>
          <Minus className="size-4" aria-hidden />
        </button>
        <button type="button" className={step} onClick={() => onChange(value + 1)} disabled={value >= MAX_PLAYERS} aria-label={tr("More players")}>
          <Plus className="size-4" aria-hidden />
        </button>
      </span>
    </div>
  );
}

function InGame({ squad, iLead }: { squad: Squad; iLead: boolean }) {
  const st = useSquad();
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, []);
  const since = squad.startedAt ? Date.parse(squad.startedAt) : now;
  const s = Math.max(0, Math.floor((now - since) / 1000));
  return (
    <>
      <span className="flex items-center gap-2 text-[14px] font-medium text-cyan-300">
        <span className="size-2 animate-pulse rounded-full bg-cyan-300" aria-hidden />
        {tr("In game · {0}", `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`)}
      </span>
      {iLead ? (
        <Button variant="danger" size="md" onClick={() => void st.end()}>
          {tr("End session")}
        </Button>
      ) : (
        <Button variant="primary" size="md" onClick={() => void st.join()}>
          {tr("Join game")}
        </Button>
      )}
    </>
  );
}

// ---- the spawn point: the map, a pin the leader drops ---------------------------------------------------------

type Place = [string, string, number, number, number];
let placesCache: Promise<Place[]> | null = null;
const places = () => (placesCache ??= fetch("/assets/mp/locations.json").then((r) => r.json() as Promise<Place[]>).catch(() => []));

/** "Near Caribbean Cuisine" for a point within 400 m of a known place; otherwise "Map point". */
function nameFor(x: number, y: number, list: Place[]): string {
  let best: Place | null = null;
  let d = 400 * 400;
  for (const p of list) {
    const dd = (p[2] - x) ** 2 + (p[3] - y) ** 2;
    if (dd < d) (d = dd), (best = p);
  }
  return best ? tr("Near {0}", best[1]) : tr("Map point");
}

function SpawnPanel({ squad, canEdit }: { squad: Squad; canEdit: boolean }) {
  const st = useSquad();
  const [list, setList] = useState<Place[]>([]);
  const [q, setQ] = useState("");
  useEffect(() => void places().then(setList), []);
  const sp = squad.spawn;
  // the map centres on the pin when it first shows and when someone else moves it; your own drops keep your view
  const [focus, setFocus] = useState<[number, number] | null>(sp ? [sp.x, sp.y] : null);
  const own = useRef<string | null>(null);
  const key = sp ? `${sp.x},${sp.y}` : null;
  useEffect(() => {
    if (key && key !== own.current && sp) setFocus([sp.x, sp.y]);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  const setSpawn = (s: Spawn) => {
    own.current = `${s.x},${s.y}`;
    void st.set({ spawn: s });
  };
  const hits = q.trim().length > 1 ? list.filter((p) => p[1].toLowerCase().includes(q.trim().toLowerCase())).slice(0, 6) : [];

  return (
    <section className="glass overflow-hidden rounded-[24px]">
      <div className="flex items-start gap-3 p-[clamp(16px,2vh,20px)] pb-3">
        <MapPin className="mt-0.5 size-5 text-[rgb(236_72_153)]" aria-hidden />
        <div className="min-w-0 flex-1">
          <h3 className="text-[16px] font-semibold text-strong">{tr("Spawn point")}</h3>
          <p className="truncate text-[13px] text-muted">
            {sp ? sp.label || tr("Map point") : canEdit ? tr("Click the map to drop the pin") : tr("The leader hasn't picked one: the game's own spawn")}
          </p>
        </div>
        {canEdit && sp && (
          <button type="button" onClick={() => void st.set({ spawn: null })} className="cursor-pointer text-[12.5px] font-medium text-muted hover:text-strong">
            {tr("Clear")}
          </button>
        )}
      </div>
      {canEdit && (
        <div className="relative px-[clamp(16px,2vh,20px)] pb-3">
          <label className="flex items-center gap-2 rounded-xl bg-white/[0.06] px-3 py-2 ring-1 ring-inset ring-white/10">
            <Search className="size-4 text-muted" aria-hidden />
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={tr("Search a place")} className="w-full bg-transparent text-[14px] text-strong outline-none placeholder:text-muted" />
          </label>
          {hits.length > 0 && (
            <div className="absolute inset-x-[clamp(16px,2vh,20px)] top-full z-20 -mt-1.5 rounded-xl bg-[color-mix(in_srgb,var(--surface-1)_97%,transparent)] p-1 shadow-xl ring-1 ring-[var(--surface-line)] backdrop-blur-2xl">
              {hits.map((p) => (
                <button
                  key={`${p[0]}-${p[1]}`}
                  type="button"
                  onClick={() => (setSpawn({ x: p[2], y: p[3], z: p[4] + 0.5, label: p[1] }), setQ(""))}
                  className="flex w-full cursor-pointer flex-col rounded-lg px-3 py-1.5 text-left hover:bg-white/[0.08]"
                >
                  <span className="text-[13.5px] text-strong">{p[1]}</span>
                  <span className="text-[11.5px] text-muted">{p[0]}</span>
                </button>
              ))}
            </div>
          )}
        </div>
      )}
      <LeonidaMap
        className="h-[clamp(260px,38vh,420px)] w-full"
        markers={sp ? [{ x: sp.x, y: sp.y, tone: "spawn", label: sp.label ?? tr("Spawn point") }] : []}
        focus={focus}
        focusSpan={5000}
        onPick={canEdit ? (x, y) => setSpawn({ x, y, z: GROUND_Z, label: nameFor(x, y, list) }) : undefined}
      />
    </section>
  );
}

// ---- Join, banners, Servers, Tailscale ------------------------------------------------------------------------

function InviteBanner({ inv }: { inv: IncomingInvite }) {
  const st = useSquad();
  return (
    <motion.div
      initial={{ opacity: 0, y: -8 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -8 }}
      className="glass mb-4 flex flex-wrap items-center gap-4 rounded-[20px] p-4 pr-5 ring-1 ring-inset ring-cyan-300/30"
    >
      <Avatar p={inv.from} size={44} />
      <div className="min-w-0 flex-1">
        <p className="text-[15px] font-semibold text-strong">{tr("{0} invited you to their squad", inv.from.displayName)}</p>
        <p className="text-[13px] text-muted">{briefLine(inv.squad)}</p>
      </div>
      <Button variant="ghost" size="sm" onClick={() => void st.respond(inv.id, false)}>
        {tr("Decline")}
      </Button>
      <Button variant="primary" size="sm" onClick={() => void st.respond(inv.id, true)}>
        {tr("Join squad")}
      </Button>
    </motion.div>
  );
}

const briefLine = (b: SquadBrief) => [`${b.players} / ${b.maxPlayers}`, b.buildLabel, b.spawnLabel, b.phase === "ingame" ? tr("in game") : null].filter(Boolean).join(" · ");

function JoinPanel({ incoming, hosting }: { incoming: IncomingInvite[]; hosting: SquadBrief[] }) {
  const st = useSquad();
  return (
    <section className="glass self-start rounded-[24px] p-[clamp(18px,2.2vh,26px)]">
      <h2 className="text-[19px] font-semibold tracking-[-0.015em] text-strong">{tr("Invites")}</h2>
      {incoming.length ? (
        <div className="mt-3 flex flex-col gap-2">
          {incoming.map((inv) => (
            <div key={inv.id} className="flex flex-wrap items-center gap-4 rounded-[18px] bg-white/[0.04] p-4 ring-1 ring-inset ring-cyan-300/30">
              <Avatar p={inv.from} size={44} />
              <div className="min-w-0 flex-1">
                <p className="text-[15px] font-semibold text-strong">{tr("{0}'s squad", inv.squad.leader.displayName)}</p>
                <p className="text-[13px] text-muted">{briefLine(inv.squad)}</p>
              </div>
              <Button variant="ghost" size="sm" onClick={() => void st.respond(inv.id, false)}>
                {tr("Decline")}
              </Button>
              <Button variant="primary" size="sm" onClick={() => void st.respond(inv.id, true)} disabled={inv.squad.players >= inv.squad.maxPlayers}>
                {inv.squad.players >= inv.squad.maxPlayers ? tr("Full") : tr("Join squad")}
              </Button>
            </div>
          ))}
        </div>
      ) : (
        <p className="mt-2 text-[14px] text-muted">{tr("No invites right now. When a friend invites you, it shows here and as a notification.")}</p>
      )}

      <h2 className="mt-7 text-[19px] font-semibold tracking-[-0.015em] text-strong">{tr("Friends hosting")}</h2>
      {hosting.length ? (
        <div className="mt-3 flex flex-col gap-2">
          {hosting.map((h) => {
            const full = h.players >= h.maxPlayers;
            return (
              <div key={h.id} className="flex items-center gap-4 rounded-[18px] bg-white/[0.04] p-3.5 ring-1 ring-inset ring-white/[0.08]">
                <Avatar p={h.leader} size={40} />
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[15px] font-semibold text-strong">{tr("{0}'s squad", h.leader.displayName)}</p>
                  <p className="text-[13px] text-muted">{briefLine(h)}</p>
                </div>
                <Button size="sm" disabled={full || h.requested} onClick={() => void st.request(h.id)}>
                  {full ? tr("Full") : h.requested ? tr("Asked") : tr("Ask to join")}
                </Button>
              </div>
            );
          })}
        </div>
      ) : (
        <p className="mt-2 text-[14px] text-muted">{tr("None of your friends is hosting a squad right now.")}</p>
      )}
    </section>
  );
}

function ElsewhereCard({ name, onLeave, onShow }: { name: string; onLeave: () => void; onShow: () => void }) {
  return (
    <section className="glass flex flex-wrap items-center gap-4 self-start rounded-[24px] p-[clamp(18px,2.2vh,26px)]">
      <Users className="size-5 text-soft" aria-hidden />
      <p className="min-w-0 flex-1 text-[15px] text-strong">{tr("You're in {0}'s squad. Leave it to host your own.", name)}</p>
      <Button size="sm" onClick={onShow}>
        {tr("Show squad")}
      </Button>
      <Button variant="danger" size="sm" onClick={onLeave}>
        {tr("Leave")}
      </Button>
    </section>
  );
}

const TS_DOWNLOAD = "https://tailscale.com/download/windows";
const TS_MACHINES = "https://login.tailscale.com/admin/machines";
const NET_TEXT = { none: "Tailscale isn't installed", off: "Tailscale isn't connected", reach: "Not on the host's Tailscale yet" } as const;
// under a player's name, where there is room for two or three words
const NET_SHORT = { none: "No Tailscale", off: "Tailscale is off", reach: "Can't reach host" } as const;

/**
 * Tailscale for the squad: this PC's state with a button for the next step, and, in a squad, who can reach the
 * host. The leader keeps a share link for their PC here; the others get a button that opens it.
 */
function NetworkCard({ squad, me }: { squad?: Squad; me?: string }) {
  const [ts, setTs] = useState<TailscaleStatus | null>(null);
  const [copied, setCopied] = useState(false);
  const [busy, setBusy] = useState(false);
  const ok = !!ts?.connected;
  useEffect(() => {
    if (!isTauri) {
      setTs({ installed: true, connected: true, ip: "100.101.102.103", dnsName: "my-pc.tail1234.ts.net", firewall: true, warp: false, state: "Running", peersOnline: 3 });
      return;
    }
    const read = () => void api.mpTailscale().then(setTs).catch(() => undefined);
    read();
    // while it isn't connected the card is waiting for the player to install or sign in: look more often
    const t = window.setInterval(read, ok ? 30000 : 5000);
    return () => window.clearInterval(t);
  }, [ok]);
  const host = ts?.dnsName?.split(".")[0] ?? null;
  const copy = async () => {
    await navigator.clipboard.writeText(
      tr(
        "Play FurrVI multiplayer with me:\n1. Install Tailscale (tailscale.com/download) and sign in.\n2. In the FurrVI launcher, add me as a friend and accept my squad invite (your friends list, top right).\n3. In the squad, press “Join the host's Tailscale”, accept it in your browser, then Ready up.",
      ),
    );
    setCopied(true);
    window.setTimeout(() => setCopied(false), 2000);
  };
  const connect = async () => {
    setBusy(true);
    try {
      const r = await api.mpTailscaleConnect();
      if (r.url) await openExternalUrl(r.url);
      useApp.getState().toast({ kind: r.url ? "info" : "ok", title: tr("Tailscale"), body: tr(r.message) });
    } catch (e) {
      useApp.getState().toast({ kind: "error", title: tr("Tailscale"), body: String(e) });
    } finally {
      setBusy(false);
    }
  };
  const iLead = !!squad && squad.leader === me;
  const leader = squad?.members.find((m) => m.id === squad.leader);
  const mine = squad?.members.find((m) => m.id === me);
  const others = squad ? squad.members.filter((m) => m.id !== squad.leader) : [];
  return (
    <section className="glass rounded-[24px] p-[clamp(16px,2vh,22px)]">
      <div className="flex items-center gap-3">
        <span className={cn("grid size-10 place-items-center rounded-full ring-1 ring-inset", ok ? "bg-ok/15 text-ok ring-ok/30" : "bg-bad/10 text-[#ff8f8f] ring-bad/30")}>
          <ShieldCheck className="size-5" aria-hidden />
        </span>
        <div className="min-w-0">
          <p className="text-[15px] font-semibold text-strong">{!ts ? tr("Tailscale") : ok ? tr("Tailscale connected") : ts.installed ? tr("Tailscale isn't connected") : tr("Tailscale isn't installed")}</p>
          {ok && <p className="truncate text-[12.5px] text-muted">{tr("as {0} · {1} PCs online on your network", host ?? ts!.ip ?? "", ts!.peersOnline)}</p>}
          {ts && !ok && <p className="text-[12.5px] text-muted">{ts.installed ? tr("Sign in and switch it on to play.") : tr("Free, and takes a minute. This card notices when it's done.")}</p>}
        </div>
        {ok ? (
          <Wifi className="ml-auto size-4 text-ok" aria-hidden />
        ) : ts && !ts.installed ? (
          <Button size="sm" variant="primary" className="ml-auto shrink-0" onClick={() => void openExternalUrl(TS_DOWNLOAD)}>
            {tr("Get Tailscale")}
          </Button>
        ) : ts ? (
          <Button size="sm" variant="primary" className="ml-auto shrink-0" loading={busy} onClick={() => void connect()}>
            {tr("Connect")}
          </Button>
        ) : (
          <WifiOff className="ml-auto size-4 text-muted" aria-hidden />
        )}
      </div>
      <p className="mt-3 text-[13px] leading-relaxed text-soft">
        {tr("Your squad plays straight between your PCs over your private Tailscale network: no server to pay for, and your IP is never shown.")}
      </p>

      {/* a member: can this PC see the host's? */}
      {squad && !iLead && leader && mine && (
        <div className="mt-3 border-t border-white/[0.08] pt-3">
          <ReachRow name={tr("{0}'s PC (the host)", leader.displayName)} state={mine.net !== "ok" ? "wait" : mine.reach === false ? "no" : mine.reach ? "yes" : "wait"} />
          {mine.net === "ok" && mine.reach === false && (
            <>
              <p className="mt-2 text-[13px] leading-relaxed text-soft">{tr("Your PC isn't on {0}'s Tailscale yet. They share their PC with you once, and it stays.", leader.displayName)}</p>
              {squad.tsInvite ? (
                <Button size="sm" variant="primary" className="mt-2.5" onClick={() => void openExternalUrl(squad.tsInvite!)}>
                  <Link2 className="size-4" aria-hidden /> {tr("Join the host's Tailscale")}
                </Button>
              ) : (
                <p className="mt-1.5 text-[13px] text-muted">{tr("Ask {0} to add their Tailscale share link to the squad: a button to accept it shows up here.", leader.displayName)}</p>
              )}
            </>
          )}
        </div>
      )}

      {/* the leader: who can reach this PC, and the share link the others accept */}
      {squad && iLead && (
        <div className="mt-3 border-t border-white/[0.08] pt-3">
          {others.length > 0 && (
            <ul className="mb-3 flex flex-col gap-1.5">
              {others.map((m) => {
                const issue = netIssue(m, false);
                return (
                  <li key={m.id}>
                    <ReachRow name={m.displayName} state={issue ? "no" : m.net === "ok" && m.reach ? "yes" : "wait"} note={issue === "reach" ? tr("Not on your Tailscale yet") : issue ? tr(NET_TEXT[issue]) : undefined} />
                  </li>
                );
              })}
            </ul>
          )}
          <ShareLink value={squad.tsInvite ?? ""} needed={others.some((m) => netIssue(m, false) === "reach")} />
        </div>
      )}

      <button type="button" onClick={() => void copy()} className="mt-3 flex cursor-pointer items-center gap-2 text-[13px] font-medium text-cyan-300 hover:text-cyan-200">
        <Link2 className="size-4" aria-hidden /> {copied ? tr("Copied") : tr("Copy the setup guide for a friend")}
      </button>
    </section>
  );
}

function ReachRow({ name, state, note }: { name: string; state: "yes" | "no" | "wait"; note?: string }) {
  return (
    <div className="flex items-center gap-2 text-[13px]">
      <span className={cn("size-2 shrink-0 rounded-full", state === "yes" ? "bg-ok shadow-[0_0_8px_rgb(74_222_128/0.7)]" : state === "no" ? "bg-warn" : "bg-white/25")} aria-hidden />
      <span className="min-w-0 truncate font-medium text-strong">{name}</span>
      <span className={cn("ml-auto shrink-0", state === "yes" ? "text-ok" : state === "no" ? "text-warn" : "text-muted")}>{note ?? (state === "yes" ? tr("Connected") : state === "no" ? tr("Not connected") : tr("Checking…"))}</span>
    </div>
  );
}

/** The leader's Tailscale share link for this PC: pasted once, kept for the next squads, handed to the squad. */
function ShareLink({ value, needed }: { value: string; needed: boolean }) {
  const save = useSquad((s) => s.setTsInvite);
  const [open, setOpen] = useState(false);
  const [text, setText] = useState(value || savedTsInvite());
  useEffect(() => setText(value || savedTsInvite()), [value]);
  if (!open) {
    return (
      <div className="flex items-center gap-2 text-[13px]">
        <span className={cn("min-w-0 flex-1", value ? "text-soft" : needed ? "text-warn" : "text-muted")}>
          {value ? tr("Your Tailscale share link is in the squad.") : needed ? tr("Someone can't reach your PC: add your Tailscale share link.") : tr("Friends on another Tailscale account need your share link.")}
        </span>
        <Button size="sm" variant={value || !needed ? "secondary" : "primary"} className="shrink-0" onClick={() => setOpen(true)}>
          {value ? tr("Change") : tr("Add link")}
        </Button>
      </div>
    );
  }
  return (
    <div>
      <p className="text-[13px] leading-relaxed text-soft">
        {tr("In Tailscale's Machines page: your PC > Share > Copy invite link, with “Reusable” on. Paste it here: players who aren't on your network get a button to accept it. Only your squad sees it.")}
      </p>
      <button type="button" onClick={() => void openExternalUrl(TS_MACHINES)} className="mt-1.5 cursor-pointer text-[13px] font-medium text-cyan-300 hover:text-cyan-200">
        {tr("Open Tailscale's Machines page")}
      </button>
      <input
        value={text}
        onChange={(e) => setText(e.target.value)}
        placeholder="https://login.tailscale.com/admin/invite/…"
        spellCheck={false}
        aria-label={tr("Tailscale share link")}
        className="mt-2.5 h-10 w-full rounded-xl bg-white/[0.06] px-3 text-[13px] text-strong ring-1 ring-inset ring-white/[0.12] placeholder:text-muted focus:ring-cyan-300/60"
        style={{ outline: "none" }}
      />
      <div className="mt-2.5 flex items-center gap-2">
        <Button size="sm" variant="primary" onClick={() => void save(text).then(() => setOpen(false))}>
          {tr("Save")}
        </Button>
        <Button size="sm" variant="ghost" onClick={() => setOpen(false)}>
          {tr("Cancel")}
        </Button>
        {value && (
          <Button size="sm" variant="ghost" className="ml-auto" onClick={() => void save("").then(() => setOpen(false))}>
            {tr("Remove")}
          </Button>
        )}
      </div>
    </div>
  );
}
