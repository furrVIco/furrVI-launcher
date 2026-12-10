import { create } from "zustand";
import type { RealtimeChannel } from "@supabase/supabase-js";
import { supabase } from "@/lib/supabase";
import { DEMO } from "@/lib/demo";
import { useApp } from "@/stores/app";
import { useAuth } from "@/stores/auth";
import { socialMessage, useSocial, type SocialProfile } from "@/stores/social";
import { buildOptions, hostSquad, matchBuild, playOn, type CharacterId } from "@/lib/mpPlay";
import { api, isTauri } from "@/services/api";
import { tr } from "@/lib/i18n";

/**
 * Squads (supabase/migrations/20261210020000_squads.sql): my squad, invites to me and friends' squads to ask into.
 * The launcher reads squad_state() when signed in, again whenever its squad_signals row changes (Realtime: anything
 * in my squad, or an invite to me) and every 20 s as a fallback. When the leader starts, every member who is ready
 * starts their own game pointed at the leader's server. The browser preview simulates a squad instead.
 *
 * Tailscale (…30000_squad_network.sql): while in a squad each launcher reports how its Tailscale stands and whether
 * it lists the leader's PC, so the lobby shows who isn't set up; the leader's share link for their PC rides along.
 * A backend from before that migration leaves these fields out: everything here treats them as optional.
 */
/** a player's Tailscale: not installed, not connected, connected ("unknown": their launcher hasn't said) */
export type Net = "unknown" | "none" | "off" | "ok";
export type SquadMember = SocialProfile & { character: CharacterId; ready: boolean; joinedAt: string; net?: Net; reach?: boolean | null };
export type SquadInvite = { id: number; kind: "invite" | "request"; byUser: string; at: string; profile: SocialProfile };
export type Spawn = { x: number; y: number; z: number; label: string | null };
export interface Squad {
  id: string;
  leader: string;
  maxPlayers: number;
  build: string;
  buildLabel: string;
  spawn: Spawn | null;
  phase: "lobby" | "ingame";
  hostAddr: string | null;
  startedAt: string | null;
  /** the leader's PC on Tailscale (100.x), once their launcher has said */
  leaderIp?: string | null;
  /** the leader's Tailscale share link for their PC */
  tsInvite?: string | null;
  members: SquadMember[];
  invites: SquadInvite[];
}
export type SquadBrief = {
  id: string;
  leader: SocialProfile;
  players: number;
  maxPlayers: number;
  buildLabel: string;
  spawnLabel: string | null;
  phase: "lobby" | "ingame";
  requested?: boolean;
  /** I may ask to join (its leader is a friend of mine) */
  canAsk?: boolean;
};
/** the squad a friend is in (not mine) */
export type FriendSquad = { id: string; squad: SquadBrief };
export type IncomingInvite = { id: number; at: string; from: SocialProfile; squad: SquadBrief };
export type SquadPatch = { maxPlayers?: number; build?: string; buildLabel?: string; spawn?: Spawn | null; tsInvite?: string | null };
export type MePatch = { character?: CharacterId; ready?: boolean };

interface SquadState {
  /** the first read is done */
  ready: boolean;
  error: string | null;
  squad: Squad | null;
  incoming: IncomingInvite[];
  hosting: SquadBrief[];
  /** which squad each friend is in */
  friendSquads: FriendSquad[];
  /** starting games: the leader's server and everyone's launch */
  starting: boolean;
  refresh: () => Promise<void>;
  invite: (userId: string) => Promise<void>;
  respond: (inviteId: number, accept: boolean) => Promise<void>;
  request: (squadId: string) => Promise<void>;
  /** the leader answers a request; also takes back an invite */
  answer: (inviteId: number, accept: boolean) => Promise<void>;
  leave: () => Promise<void>;
  kick: (userId: string, ban: boolean) => Promise<void>;
  makeLeader: (userId: string) => Promise<void>;
  set: (patch: SquadPatch) => Promise<void>;
  setMe: (patch: MePatch) => Promise<void>;
  /** leader: host and start everyone's game */
  start: () => Promise<void>;
  /** leader: end the session (server off, back to the lobby) */
  end: () => Promise<void>;
  /** a member: join the running session (when not ready at the start, or after closing the game) */
  join: () => Promise<void>;
  /** leader: the Tailscale share link for this PC ("" takes it away); kept on this PC for the next squad too */
  setTsInvite: (url: string) => Promise<void>;
}

/** What stops a player joining the host over Tailscale, or null. */
export function netIssue(m: Pick<SquadMember, "net" | "reach">, isLeader: boolean): "none" | "off" | "reach" | null {
  if (m.net === "none" || m.net === "off") return m.net;
  return !isLeader && m.net === "ok" && m.reach === false ? "reach" : null;
}
const TS_LINK = /^https:\/\/login\.tailscale\.com\/[A-Za-z0-9/_?=&%.-]{1,200}$/;
const TS_SAVED = "furrvi.ts.invite";
export const savedTsInvite = () => localStorage.getItem(TS_SAVED) ?? "";

export function myId(): string | null {
  if (DEMO) return "me";
  return useAuth.getState().session?.user.id ?? null;
}

function sb() {
  if (!supabase) throw new Error("Accounts are unavailable.");
  return supabase;
}
async function rpc<T>(fn: string, args?: Record<string, unknown>): Promise<T> {
  const { data, error } = await sb().rpc(fn, args);
  if (error) throw error;
  return data as T;
}
const toast = (kind: "ok" | "error" | "info", title: string, body?: string) => useApp.getState().toast({ kind, title, body });
const fail = (title: string) => (e: unknown) => toast("error", title, socialMessage(e));

// the session this PC last joined (so reopening the launcher during a session doesn't start the game again)
const JOINED = "furrvi.squad.joined";
const joinedKey = (s: Squad) => `${s.id}:${s.startedAt}`;

export const useSquad = create<SquadState>((set, get) => {
  /** runs a call, then reads again; errors become a toast */
  const act = (title: string, f: () => Promise<unknown>) => async () => {
    try {
      await f();
    } catch (e) {
      fail(title)(e);
    } finally {
      await get().refresh();
    }
  };
  const meName = () => useSocial.getState().me?.displayName ?? "Player";

  const launchInto = async (s: Squad, me: SquadMember) => {
    if (!s.hostAddr) return;
    localStorage.setItem(JOINED, joinedKey(s));
    const opts = await buildOptions();
    const pick = matchBuild(opts, s.build, s.buildLabel);
    if (pick.value !== s.build) toast("info", tr("You don't have {0}", s.buildLabel), tr("Playing {0} instead.", pick.label));
    await playOn(s.hostAddr, pick, meName(), me.character);
    toast("ok", tr("Joining the squad"), tr("You join by yourself once you're in the world (take a step)."));
  };

  return {
    ready: false,
    error: null,
    squad: null,
    incoming: [],
    hosting: [],
    friendSquads: [],
    starting: false,

    refresh: async () => {
      if (DEMO) return;
      const uid = myId();
      if (!supabase || !uid) return;
      try {
        const st = await rpc<{ squad: Squad | null; incoming: IncomingInvite[]; hosting: SquadBrief[]; friends?: FriendSquad[] }>("squad_state");
        const first = !get().ready;
        const before = get().incoming.map((i) => i.id);
        set({ ready: true, error: null, squad: st.squad, incoming: st.incoming ?? [], hosting: st.hosting ?? [], friendSquads: st.friends ?? [] });
        void syncNet();
        // a new invite (not the ones already there at sign-in): tell me wherever I am in the launcher
        if (!first) {
          for (const i of st.incoming ?? []) {
            if (!before.includes(i.id)) toast("info", tr("{0} invited you to their squad", i.from.displayName), tr("Answer in your friends list (top right) or on the Multiplayer page."));
          }
        }
        // the leader started: a ready member's game starts by itself, once per session
        const s = st.squad;
        const mine = s?.members.find((m) => m.id === uid);
        if (s && mine && s.leader !== uid && s.phase === "ingame" && s.hostAddr && mine.ready && localStorage.getItem(JOINED) !== joinedKey(s)) {
          void launchInto(s, mine).catch(fail(tr("Couldn't join the squad's game")));
        }
      } catch (e) {
        set({ ready: true, error: socialMessage(e) });
      }
    },

    invite: (userId) => (DEMO ? demo.invite(userId) : act(tr("Couldn't invite"), () => rpc("squad_invite", { target: userId }))()),
    respond: (id, accept) => (DEMO ? demo.respond(id, accept) : act(tr("Couldn't answer the invite"), () => rpc("squad_respond", { invite_id: id, accept }))()),
    request: (squadId) => (DEMO ? demo.request(squadId) : act(tr("Couldn't ask to join"), () => rpc("squad_request", { squad: squadId }))()),
    answer: (id, accept) => (DEMO ? demo.answer(id, accept) : act(tr("Couldn't answer"), () => rpc("squad_answer", { invite_id: id, accept }))()),
    leave: () =>
      DEMO
        ? demo.leave()
        : act(tr("Couldn't leave the squad"), async () => {
            const s = get().squad;
            if (s?.leader === myId() && s.phase === "ingame") await api.mpStop().catch(() => undefined);
            await rpc("squad_leave");
          })(),
    kick: (userId, ban) => (DEMO ? demo.kick(userId, ban) : act(ban ? tr("Couldn't ban") : tr("Couldn't kick"), () => rpc("squad_kick", { target: userId, ban }))()),
    makeLeader: (userId) =>
      DEMO
        ? demo.makeLeader(userId)
        : act(tr("Couldn't change the leader"), async () => {
            if (get().squad?.phase === "ingame") await api.mpStop().catch(() => undefined);
            await rpc("squad_make_leader", { target: userId });
          })(),
    set: (patch) => {
      // shown at once; the read after the call confirms it
      const s = get().squad;
      if (s) set({ squad: { ...s, ...patch, spawn: patch.spawn !== undefined ? patch.spawn : s.spawn } });
      return DEMO ? Promise.resolve() : act(tr("Couldn't change the squad"), () => rpc("squad_set", { patch }))();
    },
    setMe: (patch) => {
      const s = get().squad;
      const uid = myId();
      if (s) set({ squad: { ...s, members: s.members.map((m) => (m.id === uid ? { ...m, ...patch } : m)) } });
      return DEMO ? Promise.resolve() : act(tr("Couldn't change that"), () => rpc("squad_set_me", { patch }))();
    },

    start: async () => {
      if (DEMO) return demo.start();
      const s = get().squad;
      const uid = myId();
      const me = s?.members.find((m) => m.id === uid);
      if (!s || !me || s.leader !== uid) return;
      set({ starting: true });
      try {
        const addr = await hostSquad(tr("{0}'s squad", meName()), s.maxPlayers, s.spawn);
        await rpc("squad_start", { addr });
        await get().refresh();
        const now = get().squad;
        if (now) await launchInto(now, me);
      } catch (e) {
        fail(tr("Couldn't start"))(e);
        await get().refresh();
      } finally {
        set({ starting: false });
      }
    },
    end: () =>
      DEMO
        ? demo.end()
        : act(tr("Couldn't end the session"), async () => {
            await api.mpStop().catch(() => undefined);
            await rpc("squad_start", { addr: null });
          })(),
    join: async () => {
      if (DEMO) return;
      const s = get().squad;
      const me = s?.members.find((m) => m.id === myId());
      if (!s || !me) return;
      set({ starting: true });
      try {
        await launchInto(s, me);
      } catch (e) {
        fail(tr("Couldn't join the squad's game"))(e);
      } finally {
        set({ starting: false });
      }
    },
    setTsInvite: async (url) => {
      const link = url.trim();
      if (link && !TS_LINK.test(link)) {
        toast("error", tr("That isn't a Tailscale share link"), tr("It starts with https://login.tailscale.com/"));
        return;
      }
      localStorage.setItem(TS_SAVED, link);
      const s = get().squad;
      if (s) set({ squad: { ...s, tsInvite: link || null } });
      if (DEMO) return;
      invitePushed = `${s?.id}|${link}`;
      await act(tr("Couldn't save the link"), () => rpc("squad_set", { patch: { tsInvite: link || null } }))();
    },
  };
});

// ---- Tailscale: what this PC tells the squad ------------------------------------------------------------------

let netSent = "";
let netBusy = false;
let invitePushed = "";

/**
 * Tells the squad how this PC's Tailscale stands (and whether it lists the leader's PC) when that changed, and, as
 * leader, puts my saved share link into a squad that doesn't have it yet. Each state is sent once.
 */
async function syncNet() {
  if (DEMO || !isTauri || netBusy) return;
  const uid = myId();
  const s = useSquad.getState().squad;
  if (!uid || !s || !s.members.some((m) => m.id === uid)) {
    netSent = "";
    return;
  }
  netBusy = true;
  try {
    const iLead = s.leader === uid;
    const ts = await api.mpTailscale();
    const net: Net = !ts.installed ? "none" : ts.connected && ts.ip ? "ok" : "off";
    const tsIp = net === "ok" ? ts.ip : null;
    const reach = net === "ok" && !iLead && s.leaderIp ? await api.mpReach(s.leaderIp).catch(() => null) : null;
    const key = `${s.id}|${s.leader}|${net}|${tsIp}|${reach}`;
    if (key !== netSent) {
      netSent = key;
      await rpc("squad_set_me", { patch: { net, tsIp, reach } });
    }
    const saved = savedTsInvite();
    if (iLead && saved && (s.tsInvite ?? "") !== saved && invitePushed !== `${s.id}|${saved}`) {
      invitePushed = `${s.id}|${saved}`;
      await rpc("squad_set", { patch: { tsInvite: saved } });
    }
  } catch {
    // offline, or Tailscale didn't answer: tried again at the next read
  } finally {
    netBusy = false;
  }
}

// ---- wiring: reads while signed in, Realtime nudges, a fallback timer ------------------------------------------

let wired = false;
let channel: RealtimeChannel | null = null;
let timer: number | null = null;
let soon: number | null = null;
let netTimer: number | null = null;

function refreshSoon() {
  if (soon) window.clearTimeout(soon);
  soon = window.setTimeout(() => void useSquad.getState().refresh(), 150);
}

function startSquad(uid: string) {
  void useSquad.getState().refresh();
  channel = sb()
    .channel(`squad-signal:${uid}`)
    .on("postgres_changes", { event: "*", schema: "public", table: "squad_signals", filter: `user_id=eq.${uid}` }, refreshSoon)
    .subscribe();
  timer = window.setInterval(() => void useSquad.getState().refresh(), 20000);
  netTimer = window.setInterval(() => void syncNet(), 15000);
}

function stopSquad() {
  if (channel) void sb().removeChannel(channel);
  channel = null;
  if (timer) window.clearInterval(timer);
  timer = null;
  if (netTimer) window.clearInterval(netTimer);
  netTimer = null;
  netSent = "";
  useSquad.setState({ ready: false, error: null, squad: null, incoming: [], hosting: [], friendSquads: [] });
}

/** Starts the squad reads when signed in, and stops them on sign-out. Call once at start-up. */
export function initSquad() {
  if (wired) return;
  wired = true;
  if (DEMO) {
    demo.init();
    return;
  }
  if (!supabase) return;
  let on: string | null = null;
  const apply = () => {
    const uid = useAuth.getState().status === "in" ? (useAuth.getState().session?.user.id ?? null) : null;
    if (uid !== on) {
      if (on) stopSquad();
      on = uid;
      if (uid) startSquad(uid);
    }
  };
  useAuth.subscribe(apply);
  apply();
  window.addEventListener("focus", () => on && void useSquad.getState().refresh());
}

// ---- the browser preview: a simulated squad ---------------------------------------------------------------------

const demo = (() => {
  const timers: number[] = [];
  const later = (f: () => void, ms: number) => void timers.push(window.setTimeout(f, ms));
  const st = () => useSquad.getState();
  const put = (s: Partial<SquadState>) => useSquad.setState(s);
  const friend = (id: string) => useSocial.getState().friends.find((f) => f.id === id)!;
  const me = (): SocialProfile => ({ ...(useSocial.getState().me ?? friend("a")), id: "me" });
  const member = (p: SocialProfile, character: CharacterId, ready: boolean, net: Net = "ok", reach: boolean | null = true): SquadMember => ({ ...p, character, ready, joinedAt: new Date().toISOString(), net, reach });
  const mapSquad = (f: (s: Squad) => Squad) => {
    const s = st().squad;
    if (s) put({ squad: f(s) });
  };
  const brief = (p: SocialProfile, players: number, maxPlayers: number, buildLabel: string, spawnLabel: string): SquadBrief => ({
    id: `sq-${p.id}`,
    leader: p,
    players,
    maxPlayers,
    buildLabel,
    spawnLabel,
    phase: "lobby",
  });
  const base = (leader: string, members: SquadMember[]): Squad => ({
    id: `sq-${leader}`,
    leader,
    maxPlayers: 4,
    build: "max",
    buildLabel: "MAX",
    spawn: { x: -1376.3, y: 439.4, z: 2.9, label: "Caribbean Cuisine" },
    phase: "lobby",
    hostAddr: null,
    startedAt: null,
    leaderIp: "100.101.102.103",
    tsInvite: leader === "me" ? savedTsInvite() || null : "https://login.tailscale.com/admin/invite/demo",
    members,
    invites: [],
  });
  let inviteSeq = 100;

  return {
    init() {
      const go = () => {
        if (!useSocial.getState().friends.length) return window.setTimeout(go, 200);
        put({
          ready: true,
          squad: base("me", [member(me(), "lucia", false), member(friend("a"), "jason", true)]),
          hosting: [brief(friend("d"), 1, 3, "MAX", "Ocean Beach pier")],
          friendSquads: [
            { id: "d", squad: { ...brief(friend("d"), 1, 3, "MAX", "Ocean Beach pier"), canAsk: true } },
            { id: "b", squad: { ...brief(friend("b"), 2, 4, "MAX", "Ocean Beach pier"), phase: "ingame", canAsk: true } },
          ],
        });
        // Lumen is invited and joins; then kai invites you to theirs
        const lumen = friend("c");
        mapSquad((s) => ({ ...s, invites: [{ id: 1, kind: "invite", byUser: "me", at: new Date().toISOString(), profile: lumen }] }));
        later(() => mapSquad((s) => ({ ...s, invites: [], members: [...s.members, member(lumen, "lucia", false, "ok", false)] })), 3000);
        later(() => put({ incoming: [{ id: 2, at: new Date().toISOString(), from: friend("b"), squad: brief(friend("b"), 2, 4, "MAX", "Ocean Beach pier") }] }), 6000);
        return undefined;
      };
      go();
    },
    async invite(id: string) {
      const s = st().squad;
      if (!s || s.members.length >= s.maxPlayers || s.invites.some((i) => i.profile.id === id)) return;
      const p = friend(id);
      const inv: SquadInvite = { id: ++inviteSeq, kind: "invite", byUser: "me", at: new Date().toISOString(), profile: p };
      mapSquad((x) => ({ ...x, invites: [...x.invites, inv] }));
      later(() => mapSquad((x) => ({ ...x, invites: x.invites.filter((i) => i.id !== inv.id), members: x.members.length < x.maxPlayers ? [...x.members, member(p, "jason", true)] : x.members })), 3500);
    },
    async respond(id: number, accept: boolean) {
      const inv = st().incoming.find((i) => i.id === id);
      put({ incoming: st().incoming.filter((i) => i.id !== id) });
      if (!accept || !inv) return;
      const mine = st().squad?.members.find((m) => m.id === "me");
      put({ squad: { ...base(inv.from.id, [member(inv.from, "jason", true), member(friend("d"), "lucia", true), member(me(), mine?.character ?? "lucia", false, "ok", false)]), spawn: { x: -2100, y: -1180, z: -10000, label: "Ocean Beach pier" } } });
    },
    async request(squadId: string) {
      put({
        hosting: st().hosting.map((h) => (h.id === squadId ? { ...h, requested: true } : h)),
        friendSquads: st().friendSquads.map((f) => (f.squad.id === squadId ? { ...f, squad: { ...f.squad, requested: true } } : f)),
      });
    },
    async answer(id: number, _accept: boolean) {
      mapSquad((s) => ({ ...s, invites: s.invites.filter((i) => i.id !== id) }));
    },
    async leave() {
      put({ squad: base("me", [member(me(), st().squad?.members.find((m) => m.id === "me")?.character ?? "lucia", false)]) });
    },
    async kick(id: string, _ban: boolean) {
      mapSquad((s) => ({ ...s, members: s.members.filter((m) => m.id !== id) }));
    },
    async makeLeader(id: string) {
      mapSquad((s) => ({ ...s, leader: id }));
    },
    async start() {
      put({ starting: true });
      await new Promise((r) => setTimeout(r, 2000));
      mapSquad((s) => ({ ...s, phase: "ingame", startedAt: new Date().toISOString(), hostAddr: "100.101.102.103:7777", members: s.members.map((m) => ({ ...m, ready: true })) }));
      put({ starting: false });
    },
    async end() {
      mapSquad((s) => ({ ...s, phase: "lobby", startedAt: null, hostAddr: null, members: s.members.map((m) => ({ ...m, ready: false })) }));
    },
  };
})();
