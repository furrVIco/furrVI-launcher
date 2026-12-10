import { describe, expect, it } from "vitest";
import { friendAction, friendActivity, myActivity } from "@/lib/activity";
import type { SocialProfile } from "@/stores/social";
import type { FriendSquad, Squad, SquadBrief, SquadMember } from "@/stores/squad";

const p = (id: string, status: SocialProfile["status"], activity: string | null = null): SocialProfile => ({
  id,
  username: id,
  displayName: id.toUpperCase(),
  avatarUrl: null,
  banner: null,
  status,
  activity,
  lastSeen: null,
  playtimeSeconds: 0,
  memberSince: "2026-01-01",
  friends: 0,
});
const member = (x: SocialProfile): SquadMember => ({ ...x, character: "lucia", ready: false, joinedAt: "2026-12-10" });
const mine = (members: SocialProfile[], over: Partial<Squad> = {}): Squad => ({
  id: "s1",
  leader: "me",
  maxPlayers: 4,
  build: "max",
  buildLabel: "MAX",
  spawn: null,
  phase: "lobby",
  hostAddr: null,
  startedAt: null,
  members: members.map(member),
  invites: [],
  ...over,
});
const brief = (leader: SocialProfile, players: number, over: Partial<SquadBrief> = {}): SquadBrief => ({ id: "s2", leader, players, maxPlayers: 4, buildLabel: "MID", spawnLabel: null, phase: "lobby", canAsk: true, ...over });
const inSquad = (id: string, squad: SquadBrief): FriendSquad[] => [{ id, squad }];

describe("friends panel activity", () => {
  const me = p("me", "launcher");
  const kai = p("kai", "launcher");

  it("shows plain presence without a squad", () => {
    const a = friendActivity(p("a", "playing", "Playing GTA VI · MID"), null, []);
    expect(a.line).toBe("Playing GTA VI · MID");
    expect(friendAction(p("a", "playing"), a, null)).toBe("invite");
  });

  it("marks the players of my squad", () => {
    const lobby = mine([me, kai]);
    expect(friendActivity(kai, lobby, []).line).toBe("In your squad");
    expect(friendActivity(p("kai", "playing"), { ...lobby, phase: "ingame" }, []).line).toBe("In your squad · in game");
    expect(friendActivity(kai, { ...lobby, phase: "ingame" }, []).line).toBe("In your squad · joining");
    expect(friendAction(kai, friendActivity(kai, lobby, []), lobby)).toBeNull();
    expect(myActivity(me, lobby)).toBe("In a squad · 2/4");
    expect(myActivity(me, mine([me]))).toBe("In Launcher");
  });

  it("shows a friend's squad once it is worth showing, and offers to join it", () => {
    const solo = friendActivity(kai, null, inSquad("kai", brief(kai, 1)));
    expect(solo.line).toBe("In Launcher");
    expect(solo.squad).toBeNull();
    expect(friendAction(kai, solo, null)).toBe("invite");

    const duo = friendActivity(kai, null, inSquad("kai", brief(kai, 2)));
    expect(duo.line).toBe("In a squad · 2/4");
    expect(friendAction(kai, duo, null)).toBe("join");

    const game = friendActivity(kai, null, inSquad("kai", brief(p("rook", "playing"), 3, { phase: "ingame" })));
    expect(game.line).toBe("In ROOK's squad game · MID · 3/4");

    expect(friendAction(kai, friendActivity(kai, null, inSquad("kai", brief(kai, 2, { requested: true }))), null)).toBe("asked");
    expect(friendAction(kai, friendActivity(kai, null, inSquad("kai", brief(kai, 4))), null)).toBeNull();
    // led by someone who isn't my friend: I can't ask in, but I can still invite them to mine
    expect(friendAction(kai, friendActivity(kai, null, inSquad("kai", brief(p("x", "online"), 2, { canAsk: false }))), null)).toBe("invite");
  });

  it("never offers anything for a friend who is offline, and knows who is already invited", () => {
    const off = p("off", "offline");
    expect(friendAction(off, friendActivity(off, null, inSquad("off", brief(off, 2))), null)).toBeNull();
    const sq = mine([me], { invites: [{ id: 1, kind: "invite", byUser: "me", at: "", profile: kai }] });
    expect(friendAction(kai, friendActivity(kai, sq, []), sq)).toBe("invited");
    const full = mine([me, p("a", "online"), p("b", "online"), p("c", "online")]);
    expect(friendAction(kai, friendActivity(kai, full, []), full)).toBeNull();
  });
});
