import { presenceLine, type SocialProfile } from "@/stores/social";
import type { FriendSquad, Squad, SquadBrief } from "@/stores/squad";
import { tr } from "@/lib/i18n";

/**
 * What a friend is doing, for the friends panel: their presence, plus the squad they are in (mine, or another one
 * the backend lists for my friends). A squad of one in its lobby isn't worth a line; a running game always is.
 */
export interface FriendActivity {
  line: string;
  /** in my squad */
  mine: boolean;
  /** the other squad they are in, when it is worth showing (two players or more, or in game) */
  squad: SquadBrief | null;
  /** their squad, whatever its size: what "ask to join" goes to */
  theirs: SquadBrief | null;
}

export const squadWorthShowing = (s: Pick<SquadBrief, "players" | "phase">) => s.players > 1 || s.phase === "ingame";

export function friendActivity(p: SocialProfile, squad: Squad | null, friendSquads: FriendSquad[], now = Date.now()): FriendActivity {
  const offline = p.status === "offline";
  if (squad?.members.some((m) => m.id === p.id)) {
    const line = offline ? presenceLine(p, now) : squad.phase === "ingame" ? (p.status === "playing" ? tr("In your squad · in game") : tr("In your squad · joining")) : tr("In your squad");
    return { line, mine: true, squad: null, theirs: null };
  }
  const theirs = friendSquads.find((f) => f.id === p.id)?.squad ?? null;
  if (offline || !theirs || !squadWorthShowing(theirs)) return { line: presenceLine(p, now), mine: false, squad: null, theirs: offline ? null : theirs };
  const count = `${theirs.players}/${theirs.maxPlayers}`;
  const whose = theirs.leader.id === p.id ? null : theirs.leader.displayName;
  const line =
    theirs.phase === "ingame"
      ? whose
        ? tr("In {0}'s squad game · {1} · {2}", whose, theirs.buildLabel, count)
        : tr("In a squad game · {0} · {1}", theirs.buildLabel, count)
      : whose
        ? tr("In {0}'s squad · {1}", whose, count)
        : tr("In a squad · {0}", count);
  return { line, mine: false, squad: theirs, theirs };
}

/** My own line at the top of the panel. */
export function myActivity(me: SocialProfile, squad: Squad | null, now = Date.now()): string {
  if (squad && squadWorthShowing({ players: squad.members.length, phase: squad.phase })) {
    const count = `${squad.members.length}/${squad.maxPlayers}`;
    return squad.phase === "ingame" ? tr("In a squad game · {0} · {1}", squad.buildLabel, count) : tr("In a squad · {0}", count);
  }
  return presenceLine(me, now);
}

/** What I can do about a friend from the panel. */
export type FriendAction = "invite" | "invited" | "join" | "asked" | null;
export function friendAction(p: SocialProfile, a: FriendActivity, squad: Squad | null): FriendAction {
  if (p.status === "offline" || a.mine) return null;
  // they are with others already: going to them comes first
  if (a.squad?.canAsk) return a.squad.requested ? "asked" : a.squad.players < a.squad.maxPlayers ? "join" : null;
  if (squad?.invites.some((i) => i.kind === "invite" && i.profile.id === p.id)) return "invited";
  if (squad && squad.members.length >= squad.maxPlayers) return null;
  return "invite";
}
