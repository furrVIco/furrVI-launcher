// Starting a multiplayer game from a squad: the builds this PC can play, and "point the game at this server and
// start it". Same steps as the server browser's Play & connect (pages/Multiplayer.tsx), outside a component so the
// squad store can start a member's game by itself when the leader starts.
import { invoke } from "@tauri-apps/api/core";
import { api, isTauri } from "@/services/api";
import { useApp } from "@/stores/app";
import { useDarner } from "@/components/launcher/Darner";
import { EDITIONS, storeOf, type Edition } from "@/components/launcher/Astra";
import { useVodka } from "@/components/launcher/Vodka";
import { launchNow } from "@/components/launcher/GameControls";
import { tr } from "@/lib/i18n";
import type { CustomStatus } from "@/types/api";

export type BuildOption = { value: string; label: string };

export const CHARACTERS = [
  { id: "lucia", name: "Lucia", model: "cs_lucia" },
  { id: "jason", name: "Jason", model: "cs_jason" },
] as const;
export type CharacterId = (typeof CHARACTERS)[number]["id"];

/** The larp cards a squad can play (they load the FurrVI menu, and the multiplayer plugin with it). */
const LARP_EDITIONS: Edition[] = ["astra"];
const isEdition = (v: string): v is Edition => (LARP_EDITIONS as string[]).includes(v);

/** The larp card's info, asked once if the card hasn't been read yet. */
async function editionInfo(e: Edition) {
  const store = storeOf(e);
  if (!store.getState().info) await store.getState().refresh();
  return store.getState().info;
}

/** The builds this PC can play: "mid", "max", the larp card "astra", "vodka" and the ready custom builds ("custom:<id>"). */
export async function buildOptions(): Promise<BuildOption[]> {
  if (!useDarner.getState().info) await useDarner.getState().refresh();
  const darner = useDarner.getState().info;
  if (!useVodka.getState().info) await useVodka.getState().refresh();
  const vodka = useVodka.getState().info;
  const customs: CustomStatus[] = isTauri ? await api.customList().catch(() => []) : [];
  const o: BuildOption[] = [{ value: "mid", label: "MID" }];
  if (darner?.exeOk) o.push({ value: "max", label: "MAX" });
  for (const e of LARP_EDITIONS) if ((await editionInfo(e))?.exeOk) o.push({ value: e, label: EDITIONS[e].label });
  // VODKA is its own card, not an Astra Edition (astra::Edition::of must never receive "vodka")
  if (vodka?.exeOk) o.push({ value: "vodka", label: "VODKA" });
  for (const c of customs) if (c.state === "ready") o.push({ value: `custom:${c.build.id}`, label: c.build.name });
  return o;
}

/** The build this PC would play for a squad's pick: the same one, else one with the same name, else the Home pick. */
export function matchBuild(opts: BuildOption[], value: string, label: string): BuildOption {
  const larp = LARP_EDITIONS.find((e) => storeOf(e).getState().info?.prefs.selected);
  const home = useDarner.getState().info?.prefs.selected
    ? "max"
    : larp ?? (useVodka.getState().info?.prefs.selected ? "vodka" : useApp.getState().config?.selectedTier ?? "mid");
  return (
    opts.find((o) => o.value === value) ??
    opts.find((o) => o.label.toLowerCase() === label.toLowerCase()) ??
    opts.find((o) => o.value === home) ??
    opts[0]
  );
}

/**
 * Plays on a server: sets the player's name and character, points the game at addr and starts the build (or, with
 * the game already running, asks it to connect). Throws with a message to show.
 */
export async function playOn(addr: string, pick: BuildOption, name: string, character: CharacterId): Promise<void> {
  const build = pick.value;
  const ch = CHARACTERS.find((c) => c.id === character) ?? CHARACTERS[0];
  await api.mpProfileSet({ name, character: ch.id, model: ch.model });
  // the multiplayer plugin goes into the game from the launcher (nothing to install by hand); on a PC with the
  // multiplayer project this does nothing
  const how = await api.mpInstall(true);
  // the plugin loads with the FurrVI menu (ScriptHookVI comes with it); a PC with the multiplayer project stages its own
  if (how !== "dev" && !useApp.getState().config?.trainer.enabled) {
    throw new Error(tr("Multiplayer needs the Mod menu on (Mods page): the multiplayer plugin loads with it."));
  }
  await api.mpSetServer(addr);
  await api.mpAutoconnect(true);
  const app = useApp.getState();
  if (app.runtime?.running) return;
  const failed = async (err: unknown) => {
    await api.mpAutoconnect(false);
    throw err;
  };
  if (build === "max") {
    if (!app.config?.trainer.enabled) {
      await api.mpAutoconnect(false);
      throw new Error(tr("Multiplayer under MAX needs the Mod menu on (Mods page): the multiplayer plugin loads with it."));
    }
    await invoke("darner_launch").catch(failed);
    void useDarner.getState().refresh();
  } else if (isEdition(build)) {
    // ASTRA / POTATO: larp with the FurrVI menu (checked above), which loads the multiplayer plugin
    await invoke<string>("astra_launch", { edition: build }).catch(failed);
    void storeOf(build).getState().refresh();
  } else if (build === "vodka") {
    // VODKA is its own card, not an Astra Edition: it starts through its own command, with the same FurrVI menu
    await invoke("vodka_launch").catch(failed);
    void useVodka.getState().refresh();
  } else if (build.startsWith("custom:")) {
    const since = Date.now();
    app.setLaunching({ tier: "mid", since, custom: pick.label });
    await api.customLaunch(build.slice("custom:".length)).catch((err) => {
      if (useApp.getState().launching?.since === since) useApp.getState().setLaunching(null);
      return failed(err);
    });
    const cur = useApp.getState().launching;
    if (cur?.since === since) useApp.getState().setLaunching({ ...cur, started: true });
  } else {
    const tier = build as "mid" | "high";
    app.setLaunching({ tier, since: Date.now() });
    await launchNow(tier);
    if (!useApp.getState().launching) {
      await api.mpAutoconnect(false);
      throw new Error(tr("The game didn't start."));
    }
  }
  setTimeout(() => void useApp.getState().refreshRuntime(), 3000);
}

/** Starts this PC's server on its Tailscale address with the squad's limit and spawn; returns that address. */
export async function hostSquad(name: string, maxPlayers: number, spawn: { x: number; y: number; z: number; label: string | null } | null): Promise<string> {
  const ts = await api.mpTailscale();
  if (!ts.connected || !ts.ip) throw new Error(tr("Tailscale isn't connected on this PC: open it and sign in first."));
  await api.mpHostSet({ name, desc: "", maxPlayers, spawn: spawn ? [spawn.x, spawn.y, spawn.z, 0] : null, spawnLabel: spawn?.label ?? "" });
  await api.mpStart(0, 0, 0, false, false, true);
  return `${ts.ip}:7777`;
}
