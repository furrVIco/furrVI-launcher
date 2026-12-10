// The Mods page's catalog. The FurrVI Trainer reaches the game when the Mod menu switch is on (every launch stages
// it), and the chaos mod and its chat voting are part of the shipped trainer. The others are upcoming. They can be picked now and the pick is kept in this browser profile
// (localStorage `furrvi-mods`), but nothing loads them yet: no launcher script, config field or backend command knows
// about them, and the page says so.
//
// What the trainer already does (its menu, the object spooner, the spawn and invincibility keys in the package's
// viper.toml) is not listed again as a separate mod, so there is no vehicle spawner here.
import type { ReactNode } from "react";
import { Camera, CloudSun, Gamepad2, MessagesSquare, TrafficCone, type LucideIcon } from "lucide-react";

export type ModId = "trainer" | "chaos" | "chat" | "photo" | "weather" | "traffic";

/** What a card in the Mods row shows: a mod of this catalog, or an installed Marketplace item. */
export interface CardInfo {
  id: string;
  /** shown in capitals on the card */
  name: string;
  /** a short kind, after the name, like the tier cards' "Performance" */
  kind: string;
  description: string;
  icon: LucideIcon;
  /** the art's two tones (dark to darker) and a soft light, used while no picture is at /assets/mods/<id>.webp */
  tones: [string, string, string];
  /** the card's own art in place of /assets/mods/<id>.webp (a Marketplace item's cover) */
  art?: ReactNode;
}

export interface ModInfo extends CardInfo {
  id: ModId;
  /** shown in capitals on the card */
  name: string;
  /** a short kind, after the name, like the tier cards' "Performance" */
  kind: string;
  description: string;
  /** the longer text in the detail panel under the row */
  details: string;
  /** "installed": the trainer itself; "trainer": built into the shipped trainer (on with it); "soon": picked only, not loaded yet */
  status: "installed" | "trainer" | "soon";
  icon: LucideIcon;
  /** the art's two tones (dark to darker) and a soft light, used while no picture is at /assets/mods/<id>.webp */
  tones: [string, string, string];
}

export const MODS: ModInfo[] = [
  {
    id: "trainer",
    name: "FurrVI Trainer",
    kind: "Built in",
    description: "FurrVI's in-game menu and object spooner.",
    details: "FurrVI's own in-game menu, with the object spooner. With the Mod menu switch on, every launch (MID, HIGH, MAX, ASTRA and custom builds) stages it into the game package; the menu stays closed until you press its key.",
    status: "installed",
    icon: Gamepad2,
    tones: ["#3a1670", "#140a26", "154 60 255"],
  },
  {
    id: "chat",
    name: "Chat Control",
    kind: "Streaming",
    description: "Your stream chat votes on what happens next.",
    details: "Chat votes on the trainer's chaos effects (Chaos menu, in game). The trainer reads Twitch chat itself; Rumble chat reaches it through FurrVI while the game runs (set them below). Votes are messages like 1, 2, 3 or #2.",
    status: "trainer",
    icon: MessagesSquare,
    tones: ["#26236a", "#0d0c24", "129 140 248"],
  },
  {
    id: "photo",
    name: "Photo Mode",
    kind: "Camera",
    description: "Pause, fly a free camera and hide the HUD for the shot.",
    details: "Freeze the moment, fly a free camera around the scene and hide the HUD, then take the shot.",
    status: "soon",
    icon: Camera,
    tones: ["#0f4250", "#06161c", "34 211 238"],
  },
  {
    id: "weather",
    name: "Weather & Time",
    kind: "World",
    description: "Pick the weather and the hour, or freeze the clock.",
    details: "Set the weather and the time of day yourself, or stop the clock at golden hour and keep it there.",
    status: "soon",
    icon: CloudSun,
    tones: ["#5a3112", "#1c0f06", "251 146 60"],
  },
  {
    id: "traffic",
    name: "Traffic Density",
    kind: "World",
    description: "From empty streets to rush hour, for cars and crowds alike.",
    details: "Turn the cars and the people on the streets up or down, from a quiet empty city to rush hour.",
    status: "soon",
    icon: TrafficCone,
    tones: ["#561a26", "#1c070c", "255 107 107"],
  },
];

/** the picture for a mod's card; the card falls back to its gradient and icon when there is none */
export const modArt = (id: string) => `/assets/mods/${id}.webp`;

export const STORAGE_KEY = "furrvi-mods";

/** mods that can't be deselected: the trainer, which both tiers load on every launch */
export const ALWAYS_ON: ReadonlySet<ModId> = new Set(MODS.filter((m) => m.status === "installed").map((m) => m.id));

const KNOWN = new Set<string>(MODS.map((m) => m.id));

/** The saved pick (known ids only), always with the always-on mods. Storage may be missing, blocked or hold junk. */
export function loadSelection(): Set<ModId> {
  const out = new Set<ModId>(ALWAYS_ON);
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    const ids: unknown = raw ? JSON.parse(raw) : [];
    if (Array.isArray(ids)) for (const id of ids) if (typeof id === "string" && KNOWN.has(id)) out.add(id as ModId);
  } catch {
    /* nothing saved, or storage unavailable: start from the always-on mods */
  }
  return out;
}

export function saveSelection(selected: ReadonlySet<ModId>) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(MODS.filter((m) => selected.has(m.id)).map((m) => m.id)));
  } catch {
    /* storage unavailable: the pick lasts until the page closes */
  }
}
