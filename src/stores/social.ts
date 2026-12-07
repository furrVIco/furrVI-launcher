import { create } from "zustand";
import { supabase } from "@/lib/supabase";
import { DEMO } from "@/lib/demo";
import { useApp } from "@/stores/app";
import { useAuth } from "@/stores/auth";
import { tr } from "@/lib/i18n";

/**
 * Friends, friend requests and presence (supabase/migrations/20261206030000_social.sql). While signed in, the
 * launcher sends a heartbeat every minute (in the launcher / playing GTA VI) and reads everyone's state every 30 s;
 * what changed between two reads becomes a notification (a request, an accepted request, a friend starting a game).
 */
export type Presence = "offline" | "online" | "launcher" | "playing";

export interface SocialProfile {
  id: string;
  username: string;
  displayName: string;
  avatarUrl: string | null;
  banner: string | null;
  status: Presence;
  activity: string | null;
  lastSeen: string | null;
  playtimeSeconds: number;
  memberSince: string;
  friends: number;
  /** the friendship or request this row comes from */
  friendshipId?: number;
  since?: string | null;
  sentAt?: string;
}

export interface SocialNotice {
  id: string;
  kind: "request" | "accepted" | "joined";
  title: string;
  body: string;
  at: number;
  userId: string;
  read: boolean;
}

export type DrawerTab = "friends" | "requests" | "add";

interface SocialState {
  /** the first read is done */
  ready: boolean;
  /** the last read failed (offline, or the social tables aren't set up yet) */
  error: string | null;
  me: SocialProfile | null;
  friends: SocialProfile[];
  incoming: SocialProfile[];
  outgoing: SocialProfile[];
  notices: SocialNotice[];
  drawer: DrawerTab | null;
  /** the profile sheet: a profile, or null when closed */
  viewing: SocialProfile | null;

  refresh: () => Promise<void>;
  sendRequest: (username: string) => Promise<"sent" | "accepted">;
  respond: (friendshipId: number, accept: boolean) => Promise<void>;
  remove: (friendshipId: number) => Promise<void>;
  updateProfile: (p: { displayName?: string; avatarUrl?: string; banner?: string }) => Promise<void>;
  uploadAvatar: (file: File) => Promise<void>;
  changeUsername: (name: string) => Promise<void>;
  openDrawer: (tab?: DrawerTab) => void;
  closeDrawer: () => void;
  view: (p: SocialProfile | null) => void;
  readNotices: () => void;
  clearNotices: () => void;
}

/** "That username is already taken." from `raise exception 'FURRVI: …'`; anything else as it came */
export function socialMessage(e: unknown): string {
  const m = (e as { message?: string })?.message ?? String(e);
  const ours = /FURRVI: (.*)$/.exec(m);
  if (ours) return ours[1];
  if (/failed to fetch|network/i.test(m)) return "Can't reach the FurrVI account server. Check your connection.";
  if (/could not find the function|schema cache/i.test(m)) return "Friends aren't set up on the account server yet.";
  return m;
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

export const BANNERS: { id: string; label: string; css: string }[] = [
  { id: "vice", label: "Vice", css: "linear-gradient(120deg,#0b1d3a 0%,#1c4f7a 45%,#e0457b 100%)" },
  { id: "dusk", label: "Dusk", css: "linear-gradient(120deg,#1a1033 0%,#5b2a86 50%,#f29e4c 100%)" },
  { id: "ocean", label: "Ocean", css: "linear-gradient(120deg,#04151f 0%,#0b4f6c 50%,#22d3ee 100%)" },
  { id: "neon", label: "Neon", css: "linear-gradient(120deg,#07070d 0%,#1e1b4b 40%,#14b8a6 100%)" },
  { id: "sunset", label: "Sunset", css: "linear-gradient(120deg,#2a0f1c 0%,#9f1239 45%,#fbbf24 100%)" },
  { id: "night", label: "Night", css: "linear-gradient(120deg,#05070c 0%,#111827 55%,#334155 100%)" },
];
export const bannerCss = (id: string | null | undefined) => (BANNERS.find((b) => b.id === id) ?? BANNERS[0]).css;

export const isOnline = (p: SocialProfile) => p.status !== "offline";

/** "Playing GTA VI · MID", "In Launcher", "Last online 2h ago" */
export function presenceLine(p: SocialProfile, now = Date.now()): string {
  if (p.status === "playing") return p.activity ?? tr("Playing GTA VI");
  if (p.status === "launcher") return tr("In Launcher");
  if (p.status === "online") return tr("Online");
  return p.lastSeen ? tr("Last online {0}", ago(p.lastSeen, now)) : tr("Offline");
}

export function ago(iso: string, now = Date.now()): string {
  const s = Math.max(0, (now - new Date(iso).getTime()) / 1000);
  if (s < 90) return tr("just now");
  if (s < 3600) return tr("{0}m ago", Math.round(s / 60));
  if (s < 86400) return tr("{0}h ago", Math.round(s / 3600));
  return tr("{0}d ago", Math.round(s / 86400));
}

export function playtime(seconds: number): string {
  const h = seconds / 3600;
  if (h >= 10) return `${Math.round(h)}h`;
  if (h >= 1) return `${h.toFixed(1)}h`;
  return `${Math.round(seconds / 60)}m`;
}

/** What I'm doing now, for the heartbeat. */
function myPresence(): { status: Presence; activity: string } {
  const runtime = useApp.getState().runtime;
  if (runtime?.running) {
    const tier = runtime.processes.find((p) => p.tier)?.tier ?? runtime.launch?.tier;
    return { status: "playing", activity: tier ? `Playing GTA VI · ${String(tier).toUpperCase()}` : "Playing GTA VI" };
  }
  return { status: "launcher", activity: "In Launcher" };
}

let noticeId = 1;

export const useSocial = create<SocialState>((set, get) => ({
  ready: false,
  error: null,
  me: null,
  friends: [],
  incoming: [],
  outgoing: [],
  notices: [],
  drawer: null,
  viewing: null,

  refresh: async () => {
    if (DEMO) return;
    try {
      const next = await rpc<{ me: SocialProfile | null; friends: SocialProfile[]; incoming: SocialProfile[]; outgoing: SocialProfile[] }>("social_state");
      const prev = get();
      if (prev.ready) notify(prev, next);
      set({ ...next, ready: true, error: null, viewing: refreshViewing(prev.viewing, next) });
    } catch (e) {
      set({ error: socialMessage(e), ready: true });
    }
  },

  sendRequest: async (username) => {
    const r = await rpc<"sent" | "accepted">("send_friend_request", { target: username.trim() });
    await get().refresh();
    return r;
  },

  respond: async (friendshipId, accept) => {
    await rpc("respond_friend_request", { request_id: friendshipId, accept });
    await get().refresh();
  },

  remove: async (friendshipId) => {
    await rpc("remove_friendship", { friendship_id: friendshipId });
    await get().refresh();
  },

  updateProfile: async ({ displayName, avatarUrl, banner }) => {
    await rpc("update_profile", { new_display_name: displayName ?? null, new_avatar_url: avatarUrl ?? null, new_banner: banner ?? null });
    await get().refresh();
  },

  uploadAvatar: async (file) => {
    const client = sb();
    const uid = (await client.auth.getSession()).data.session?.user.id;
    if (!uid) throw new Error("Sign in again to change your picture.");
    if (!/^image\/(png|jpeg|webp)$/.test(file.type)) throw new Error("Use a PNG, JPG or WebP picture.");
    const blob = await squareAvatar(file);
    const path = `${uid}/avatar-${Date.now()}.webp`;
    const up = await client.storage.from("avatars").upload(path, blob, { contentType: "image/webp", upsert: false, cacheControl: "3600" });
    if (up.error) throw up.error;
    const url = client.storage.from("avatars").getPublicUrl(path).data.publicUrl;
    await get().updateProfile({ avatarUrl: url });
    // the older pictures aren't used any more
    const listed = await client.storage.from("avatars").list(uid);
    const old = (listed.data ?? []).map((o) => `${uid}/${o.name}`).filter((p) => p !== path);
    if (old.length) await client.storage.from("avatars").remove(old);
  },

  changeUsername: async (name) => {
    await rpc("change_username", { new_username: name.trim() });
    // the session carries the username in its metadata: read it again
    await sb().auth.refreshSession().catch(() => undefined);
    await get().refresh();
  },

  openDrawer: (tab = "friends") => set({ drawer: tab }),
  // what was listed in the drawer has been seen
  closeDrawer: () => set((s) => ({ drawer: null, notices: s.notices.map((n) => (n.read ? n : { ...n, read: true })) })),
  view: (p) => set({ viewing: p }),
  readNotices: () => set((s) => ({ notices: s.notices.map((n) => (n.read ? n : { ...n, read: true })) })),
  clearNotices: () => set({ notices: [] }),
}));

/** keeps the open profile sheet in step with the new read */
function refreshViewing(v: SocialProfile | null, next: { me: SocialProfile | null; friends: SocialProfile[]; incoming: SocialProfile[]; outgoing: SocialProfile[] }) {
  if (!v) return null;
  if (next.me?.id === v.id) return next.me;
  return [...next.friends, ...next.incoming, ...next.outgoing].find((p) => p.id === v.id) ?? v;
}

/** What changed since the last read, as notifications and toasts. */
function notify(prev: SocialState, next: { friends: SocialProfile[]; incoming: SocialProfile[]; outgoing: SocialProfile[] }) {
  const out: Omit<SocialNotice, "id" | "at" | "read">[] = [];
  const had = new Set(prev.incoming.map((p) => p.friendshipId));
  for (const p of next.incoming) {
    if (!had.has(p.friendshipId)) out.push({ kind: "request", title: tr("Friend request"), body: tr("{0} sent you a friend request", p.displayName), userId: p.id });
  }
  const sent = new Set(prev.outgoing.map((p) => p.id));
  const before = new Map(prev.friends.map((p) => [p.id, p]));
  for (const p of next.friends) {
    const was = before.get(p.id);
    if (!was && sent.has(p.id)) out.push({ kind: "accepted", title: tr("Request accepted"), body: tr("{0} is now your friend", p.displayName), userId: p.id });
    if (was && was.status !== "playing" && p.status === "playing") {
      out.push({ kind: "joined", title: tr("Friend joined"), body: tr("{0} is now {1}", p.displayName, (p.activity ?? "Playing GTA VI").replace(/^Playing/, "playing")), userId: p.id });
    }
  }
  if (!out.length) return;
  const now = Date.now();
  const added = out.map((n) => ({ ...n, id: `n${noticeId++}`, at: now, read: false }));
  useSocial.setState((s) => ({ notices: [...added.reverse(), ...s.notices].slice(0, 30) }));
  const toast = useApp.getState().toast;
  for (const n of out) toast({ kind: "info", title: n.title, body: n.body });
}

/** a 256 px square WebP from the middle of the picture */
async function squareAvatar(file: File): Promise<Blob> {
  const bmp = await createImageBitmap(file);
  const side = Math.min(bmp.width, bmp.height);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 256;
  canvas.getContext("2d")!.drawImage(bmp, (bmp.width - side) / 2, (bmp.height - side) / 2, side, side, 0, 0, 256, 256);
  bmp.close();
  return await new Promise<Blob>((ok, bad) => canvas.toBlob((b) => (b ? ok(b) : bad(new Error("Could not read that picture."))), "image/webp", 0.9));
}

// ---- running while signed in ------------------------------------------------------------------------------------

let timers: number[] = [];
let lastBeat = "";

async function beat(force = false) {
  const p = myPresence();
  const key = `${p.status}|${p.activity}`;
  if (!force && key === lastBeat) return;
  lastBeat = key;
  try {
    await rpc("heartbeat", { new_status: p.status, new_activity: p.activity });
  } catch {
    lastBeat = "";
  }
}

function startSocial() {
  stopSocial();
  void beat(true).then(() => useSocial.getState().refresh());
  timers = [
    window.setInterval(() => void beat(true), 60_000),
    window.setInterval(() => void useSocial.getState().refresh(), 30_000),
  ];
}

function stopSocial() {
  timers.forEach((t) => window.clearInterval(t));
  timers = [];
  lastBeat = "";
  useSocial.setState({ ready: false, error: null, me: null, friends: [], incoming: [], outgoing: [], notices: [], drawer: null, viewing: null });
}

let wired = false;

/** Starts the heartbeat and reads when signed in, and stops them on sign-out. Call once at start-up. */
export function initSocial() {
  if (wired) return;
  wired = true;
  if (DEMO) {
    useSocial.setState(demoState());
    return;
  }
  if (!supabase) return;
  let on = false;
  const apply = () => {
    const want = useAuth.getState().status === "in";
    if (want !== on) {
      on = want;
      if (on) startSocial();
      else stopSocial();
    }
  };
  useAuth.subscribe(apply);
  apply();
  // starting or closing a game: tell friends now rather than at the next minute
  useApp.subscribe((s, p) => {
    if (on && s.runtime?.running !== p.runtime?.running) void beat().then(() => useSocial.getState().refresh());
  });
  window.addEventListener("focus", () => on && void useSocial.getState().refresh());
  // best effort: shown offline at once when the window closes (otherwise after 150 s without a heartbeat)
  window.addEventListener("beforeunload", () => {
    if (on) void rpc("heartbeat", { new_status: "offline", new_activity: null });
  });
}

// ---- the website preview: made-up friends ---------------------------------------------------------------------

function demoState(): Partial<SocialState> {
  const now = Date.now();
  const iso = (msAgo: number) => new Date(now - msAgo).toISOString();
  const mk = (id: string, displayName: string, status: Presence, activity: string | null, seen: number, hours: number, banner = "vice"): SocialProfile => ({
    id,
    username: displayName.toLowerCase().replace(/[^a-z0-9_]/g, ""),
    displayName,
    avatarUrl: null,
    banner,
    status,
    activity,
    lastSeen: iso(seen),
    playtimeSeconds: hours * 3600,
    memberSince: iso(86400000 * (40 + hours)),
    friends: 8 + (hours % 20),
  });
  let n = 1;
  const f = (p: SocialProfile) => ({ ...p, friendshipId: n++, since: iso(86400000 * 12) });
  return {
    ready: true,
    me: mk("me", "Furr", "launcher", "In Launcher", 0, 142, "ocean"),
    friends: [
      f(mk("a", "TrustNo1", "playing", "Playing GTA VI · ASTRA", 20000, 318, "dusk")),
      f(mk("b", "kai", "playing", "Playing GTA VI · MID", 50000, 96, "neon")),
      f(mk("c", "Lumen", "launcher", "In Launcher", 30000, 44, "sunset")),
      f(mk("d", "vicegirl", "online", null, 40000, 12)),
      f(mk("e", "Rook", "offline", null, 2 * 3600000, 210, "night")),
      f(mk("f", "Mara", "offline", null, 26 * 3600000, 77)),
      f(mk("g", "deltaV", "offline", null, 5 * 86400000, 5, "dusk")),
    ],
    incoming: [
      { ...mk("h", "ghostline", "online", null, 10000, 30), friendshipId: n++, sentAt: iso(600000) },
      { ...mk("i", "NeonNomad", "offline", null, 7200000, 61, "neon"), friendshipId: n++, sentAt: iso(7200000) },
    ],
    outgoing: [{ ...mk("j", "OceanDrive", "offline", null, 86400000, 3, "ocean"), friendshipId: n++, sentAt: iso(86400000) }],
    notices: [
      { id: "d1", kind: "request", title: "Friend request", body: "ghostline sent you a friend request", at: now - 600000, userId: "h", read: false },
      { id: "d2", kind: "joined", title: "Friend joined", body: "TrustNo1 is now playing GTA VI · ASTRA", at: now - 20000, userId: "a", read: false },
    ],
  };
}
