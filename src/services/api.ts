import { invoke } from "@tauri-apps/api/core";
import type { LauncherUpdate,
  BuildSettings,
  RunInfo,
  RunReport,
  ChatBridgeStatus,
  SaveBackup,
  AppConfig,
  Bootstrap,
  DependencyCheck,
  HardwareSummary,
  InstallCheck,
  KeyChange,
  LaunchPlan,
  LaunchSnapshot,
  LayoutInfo,
  MonitorResponse,
  RuntimeStatus,
  SyncResult,
  Tier,
  TrainerStatus,
  NipPreview,
  SmoothMotionProfile,
  SaveLocation,
  SaveImportResult,
  SaveInspection,
  SaveEditorState,
  SaveEditRequest,
  SaveEditResult,
  SaveStatPage,
  GarageCatalog,
  SavePlace,
  CustomStatus,
  CustomTools,
  ShaderJob,
  ShaderTarget,
  DlssUnlockStatus,
  StallReport,
  LosslessStatus,
  TierBuildStatus,
  TierRelease,
} from "@/types/api";
import { previewInvoke } from "./preview";

import { tr } from "@/lib/i18n";
/** True inside the Tauri window. Outside it (plain browser) the UI runs on preview data. */
export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri) return previewInvoke<T>(cmd, args);
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e));
  }
}

export const api = {
  bootstrap: () => call<Bootstrap>("bootstrap"),
  layout: () => call<LayoutInfo>("get_layout"),
  detectHardware: (force = false) => call<HardwareSummary>("detect_hardware", { force }),
  validateInstall: (path: string) => call<InstallCheck>("validate_install", { path }),
  autoDetectInstall: () => call<InstallCheck | null>("auto_detect_install"),
  dependencies: () => call<DependencyCheck[]>("check_dependencies"),
  saveConfig: (config: AppConfig) => call<AppConfig>("save_config", { config }),
  launchPlan: (tier: Tier) => call<LaunchPlan>("launch_plan", { tier }),
  launch: (tier: Tier) => call<LaunchSnapshot>("launch_game", { tier }),
  status: () => call<RuntimeStatus>("launch_status"),
  closeGame: (confirmed: boolean) => call<string[]>("close_game", { confirmed }),
  restartGame: (confirmed: boolean, tier: Tier) => call<LaunchSnapshot | null>("restart_game", { confirmed, tier }),
  trainerStatus: () => call<TrainerStatus>("trainer_status"),
  trainerSetKey: (key: string) => call<KeyChange>("trainer_set_key", { key }),
  trainerSync: (confirmed: boolean) => call<SyncResult>("trainer_sync", { confirmed }),
  monitor: (tier: Tier, path: string | null, offset: number | null) =>
    call<MonitorResponse>("monitor_poll", { tier, path, offset }),
  currentLogPath: (tier: Tier) => call<{ path: string; source: string } | null>("current_log_path", { tier }),
  openPath: (path: string) => call<void>("open_path", { path }),
  nvpiPath: () => (isTauri ? call<string | null>("nvidia_profile_inspector_path") : Promise.resolve(null)),
  setNvpiPath: (path: string) => call<void>("set_nvidia_profile_inspector_path", { path }),
  openNvpi: (path: string) => (isTauri ? call<void>("open_nvidia_profile_inspector", { path }) : Promise.resolve()),
  smoothMotionStatus: () => call<SmoothMotionProfile[]>("nvidia_smooth_motion_status"),
  nvpiApplyPreset: (on: boolean, builds?: string[]) => call<SmoothMotionProfile[]>("nvpi_apply_preset", { on, builds }),
  nvpiPreviewImport: (path: string, targets?: string[]) => call<NipPreview>("nvpi_preview_import", { path, targets: targets ?? null }),
  nvpiImportProfile: (path: string, targets?: string[]) => call<SmoothMotionProfile[]>("nvpi_import_profile", { path, targets: targets ?? null }),
  isElevated: () => call<boolean>("is_elevated"),
  logsFolder: (tier: Tier) => call<string>("logs_folder", { tier }),
  getAutostart: () => call<{ enabled: boolean; currentExe: boolean }>("get_autostart"),
  setAutostart: (enabled: boolean) => call<{ enabled: boolean; currentExe: boolean }>("set_autostart", { enabled }),
  savesList: () => call<SaveLocation[]>("saves_list"),
  savesImport: (source: string, target: string) => call<SaveImportResult>("saves_import", { source, target }),
  savesBackups: () => call<SaveBackup[]>("saves_backups"),
  savesBackup: (target: string) => call<string>("saves_backup", { target }),
  savesCopySlot: (source: string, slot: string, target: string) => call<SaveImportResult>("saves_copy_slot", { source, slot, target }),
  savesRemoveSlot: (target: string, slot: string) => call<string>("saves_remove_slot", { target, slot }),
  savesInspect: (location: string, slot: string) => call<SaveInspection>("saves_inspect", { location, slot }),
  saveEditorOpen: (location: string, slot: string) => call<SaveEditorState>("saves_editor_open", { location, slot }),
  saveEditorSection: (location: string, slot: string, section: string) => call<string>("saves_editor_section", { location, slot, section }),
  saveEditorStats: (location: string, slot: string, query: string, owner: number | null) => call<SaveStatPage>("saves_editor_stats", { location, slot, query, owner }),
  saveEditorPlaces: (location: string) => call<SavePlace[]>("saves_editor_places", { location }),
  saveEditorApply: (location: string, slot: string, edits: SaveEditRequest) => call<SaveEditResult>("saves_editor_apply", { location, slot, edits }),
  saveGarageCatalog: () => call<GarageCatalog>("saves_garage_catalog"),
  savesRestore: (backup: string, target: string) => call<SaveImportResult>("saves_restore", { backup, target }),
  customList: () => call<CustomStatus[]>("custom_list"),
  tierBuilds: () => call<TierBuildStatus[]>("tier_builds"),
  tierBuildCheck: (tier: Tier) => call<TierRelease>("tier_build_check", { tier }),
  tierBuildInstall: (tier: Tier) => call<TierBuildStatus>("tier_build_install", { tier }),
  /** players: MID / HIGH downloaded or updated by themselves (the tiers it started) */
  tierBuildsAuto: () => call<Tier[]>("tier_builds_auto"),
  tierBuildDelete: (tier: Tier, confirmed: boolean) => call<TierBuildStatus>("tier_build_delete", { tier, confirmed }),
  tierBuildLocate: (tier: Tier, path: string) => call<TierBuildStatus>("tier_build_locate", { tier, path }),
  presetRead: (path: string) => call<string>("preset_read", { path }),
  launcherUpdateCheck: () => call<LauncherUpdate>("launcher_update_check"),
  launcherUpdateInstall: () => call<void>("launcher_update_install"),
  presetWrite: (path: string, text: string) => call<void>("preset_write", { path, text }),
  customAdd: (url: string, parent: string | null, name?: string, installTools = false) => call<CustomStatus>("custom_add", { url, parent, name: name ?? null, installTools }),
  customTools: () => call<CustomTools>("custom_tools"),
  customReady: (dir: string) => call<boolean>("custom_ready", { dir }),
  shaderTargets: () => call<ShaderTarget[]>("shader_targets"),
  shaderJobs: () => call<[string, ShaderJob][]>("shader_jobs"),
  smoothMotionSetUpDirect: (builds?: string[]) => call<SmoothMotionProfile[]>("smooth_motion_set_up_direct", { builds }),
  configGet: () => call<AppConfig>("config_get"),
  shaderStart: (key: string, jobs?: number, allPipelines = false) => call<void>("shader_start", { key, jobs: jobs ?? null, allPipelines }),
  shaderStop: (key: string) => call<void>("shader_stop", { key }),
  customSettings: (id: string) => call<BuildSettings>("custom_settings", { id }),
  customSaveSettings: (id: string, values: Record<string, string>) => call<void>("custom_save_settings", { id, values }),
  customRebuild: (id: string, installTools = false) => call<void>("custom_rebuild", { id, installTools }),
  /** deletes the build's folder and its saves folder (deleteFiles false: only takes it off the list) */
  customRemove: (id: string, deleteFiles = true) => call<string>("custom_remove", { id, deleteFiles }),
  customRename: (id: string, name: string) => call<void>("custom_rename", { id, name }),
  customLaunch: (id: string) => call<string>("custom_launch", { id }),
  customStallStatus: () => call<StallReport>("custom_stall_status"),
  losslessStatus: () => call<LosslessStatus>("lossless_status"),
  runsList: () => call<RunInfo[]>("runs_list"),
  runReport: (path: string) => call<RunReport>("run_report", { path }),
  saveReportHtml: (path: string, html: string) => call<string>("save_report_html", { path, html }),
  chatBridgeStatus: () => call<ChatBridgeStatus>("chat_bridge_status"),
  twitchChannelGet: () => call<string | null>("twitch_channel_get"),
  twitchChannelSet: (channel: string) => call<string | null>("twitch_channel_set", { channel }),
  voteDelayGet: () => call<number>("vote_delay_get"),
  voteDelaySet: (secs: number) => call<number>("vote_delay_set", { secs }),
  losslessValidate: (path: string) => call<void>("lossless_validate", { path }),
  losslessWriteProfiles: () => call<LosslessStatus>("lossless_write_profiles"),
  losslessStart: () => call<string>("lossless_start"),
  dlssUnlockStatus: () => call<DlssUnlockStatus>("dlss_unlock_status"),
  dlssUnlockInstall: (source: string) => call<DlssUnlockStatus>("dlss_unlock_install", { source }),
  dlssUnlockRemove: () => call<DlssUnlockStatus>("dlss_unlock_remove"),
  // multiplayer (dev only: shown where FurrVI-mp exists)
  mpStatus: () => call<MpStatus>("mp_status"),
  mpStart: (bots: number, loss: number, jitter: number, follow = false, idle = false, tailscaleHost = false) =>
    call<void>("mp_start", { bots, loss, jitter, follow, idle, tailscaleHost }),
  mpTailscale: () => call<TailscaleStatus>("mp_tailscale"),
  mpFirewall: (on: boolean) => call<boolean>("mp_firewall", { on }),
  mpTailscaleConnect: () => call<{ url: string | null; message: string }>("mp_tailscale_connect"),
  mpTailscaleOpen: () => call<void>("mp_tailscale_open"),
  mpSetServer: (addr: string) => call<string>("mp_set_server", { addr }),
  mpPing: (addr: string) => call<string>("mp_ping", { addr }),
  /** Whether this PC's Tailscale sees that machine (a 100.x address) as online. */
  mpReach: (addr: string) => call<boolean>("mp_reach", { addr }),
  mpBrowse: () => call<ServerEntry[]>("mp_browse"),
  mpQuery: (addr: string) => call<ServerEntry | null>("mp_query", { addr }),
  mpProfileGet: () => call<MpProfile>("mp_profile_get"),
  mpProfileSet: (profile: MpProfile) => call<MpProfile>("mp_profile_set", { profile }),
  mpCharacters: () => call<MpCharacter[]>("mp_characters"),
  mpPortrait: (model: string) => call<string | null>("mp_portrait", { model }),
  mpHostGet: () => call<HostSettings>("mp_host_get"),
  mpHostSet: (settings: HostSettings) => call<HostSettings>("mp_host_set", { settings }),
  mpStop: () => call<void>("mp_stop"),
  mpOpenLogs: () => call<void>("mp_open_logs"),
  mpAutoconnect: (on: boolean) => call<void>("mp_autoconnect", { on }),
  /** Puts the multiplayer plugin the launcher carries into the game (or takes it out): "dev" | "installed" | "removed". */
  mpInstall: (on: boolean) => call<string>("mp_install", { on }),
};

/** Multiplayer (dev only): the local relay server, its bots, and what the game reports. */
export type MpStatus = {
  available: boolean;
  /** FurrVI-mp is on this PC: the test tools (bots, recordings) */
  dev: boolean;
  /** this launcher carries multiplayer: it puts it into the game when a squad plays */
  bundled: boolean;
  /** the game has the multiplayer plugin now */
  installed: boolean;
  /** a server can be started here (FurrVI-mp's, or the one the launcher carries) */
  canHost: boolean;
  /** what the game connects to next ("ip:port"); null = 127.0.0.1:7777 */
  gameServer: string | null;
  serverBuilt: boolean;
  processes: number;
  bind: string;
  recording: boolean;
  recordingSamples: number;
  recordingPath: string;
  onlineLine: string | null;
  serverLog: string[];
  botLog: string[];
  gameLog: string[];
};

/** A server's own answer to the browser's INFO question (names and pings, never addresses). */
export type ServerInfo = {
  name: string;
  desc: string;
  players: { id: number; name: string; ping: number }[];
  max: number;
  spawn: [number, number, number, number] | null;
  uptime: number;
  proto: number;
  build: number;
};

/** A server found on the Tailscale network (or the test server on this PC). */
export type ServerEntry = {
  /** "100.x.y.z:7777" (tailnet only) or "127.0.0.1:7777" */
  address: string;
  /** the machine's Tailscale name */
  host: string;
  dnsName: string | null;
  own: boolean;
  local: boolean;
  pingMs: number;
  info: ServerInfo;
};

export type MpProfile = { name: string; character: string; model: string };
export type MpCharacter = { slug: string; name: string; model: string; story: boolean; portrait: boolean };
export type HostSettings = {
  name: string;
  desc: string;
  maxPlayers: number;
  /** [x, y, z, heading]; z = -10000 = on the ground there */
  spawn: [number, number, number, number] | null;
  spawnLabel: string;
};

/** Tailscale on this PC (multiplayer over the tailnet). */
export type TailscaleStatus = {
  installed: boolean;
  connected: boolean;
  ip: string | null;
  dnsName: string | null;
  firewall: boolean;
  warp: boolean;
  /** Tailscale's state: Running, NeedsLogin, Stopped, NeedsMachineAuth, Starting, NoState, NoService; "" = not installed */
  state: string;
  peersOnline: number;
};

export async function openExternalUrl(url: string): Promise<void> {
  if (!isTauri) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  await call<void>("open_external_url", { url });
}

export async function pickFolder(title: string, defaultPath?: string): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: true, multiple: false, title, defaultPath });
  return typeof r === "string" ? r : null;
}

export async function pickNvpiExecutable(): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const result = await open({
    title: tr("Locate NVIDIA Profile Inspector"),
    multiple: false,
    filters: [{ name: tr("NVIDIA Profile Inspector"), extensions: ["exe"] }],
  });
  return typeof result === "string" ? result : null;
}

export async function pickNipFile(): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const result = await open({
    title: tr("Import an NVIDIA profile"),
    multiple: false,
    filters: [{ name: tr("NVIDIA Profile Inspector export"), extensions: ["nip"] }],
  });
  return typeof result === "string" ? result : null;
}

/** A graphics preset (.json) to import. */
export async function pickPresetFile(): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const result = await open({ title: tr("Import a graphics preset"), multiple: false, filters: [{ name: tr("FurrVI graphics preset"), extensions: ["json"] }] });
  return typeof result === "string" ? result : null;
}

/** A .fvpack (a car pack, a mod) to import from this PC. */
export async function pickFvpackFile(): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const result = await open({ title: tr("Import a .fvpack"), multiple: false, filters: [{ name: tr("FurrVI pack"), extensions: ["fvpack"] }] });
  return typeof result === "string" ? result : null;
}

/** A picture for a custom theme (Settings → Themes → Upload image). */
export async function pickImageFile(): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const result = await open({ title: tr("Pick a picture for your theme"), multiple: false, filters: [{ name: tr("Pictures"), extensions: ["png", "jpg", "jpeg", "webp", "gif", "bmp"] }] });
  return typeof result === "string" ? result : null;
}

/** The bytes of a picture the dialog picked (the launcher reads it, not the webview). */
export async function readImageBytes(path: string): Promise<ArrayBuffer> {
  return call<ArrayBuffer>("read_image_bytes", { path });
}

/** Where to save an exported graphics preset. */
export async function pickPresetSavePath(defaultName: string): Promise<string | null> {
  if (!isTauri) return null;
  const { save } = await import("@tauri-apps/plugin-dialog");
  const result = await save({ title: tr("Export graphics preset"), defaultPath: defaultName, filters: [{ name: tr("FurrVI graphics preset"), extensions: ["json"] }] });
  return typeof result === "string" ? result : null;
}

export async function windowAction(action: "minimize" | "maximize" | "close") {
  if (!isTauri) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const w = getCurrentWindow();
  if (action === "minimize") await w.minimize();
  else if (action === "maximize") await w.toggleMaximize();
  else await w.close();
}

export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

/**
 * Sizes the window to the screen it opens on: 1732×1040 (the size the launcher was designed at), but never more than
 * 92% of the screen's free area (or less than the 960×720 minimum), centred. Run once at start-up, while the window is still see-through around the loading box,
 * so the change isn't seen.
 */
export async function fitWindowToScreen() {
  if (!isTauri) return;
  const { getCurrentWindow, LogicalSize } = await import("@tauri-apps/api/window");
  const w = getCurrentWindow();
  const width = Math.round(Math.max(960, Math.min(1732, window.screen.availWidth * 0.92)));
  const height = Math.round(Math.max(720, Math.min(1040, window.screen.availHeight * 0.92)));
  await w.setSize(new LogicalSize(width, height)).catch(() => {});
  await w.center().catch(() => {});
}

/** The window's Windows shadow: off while the window is see-through around the loading box (it would outline the
 * whole invisible window), on once the launcher fills it. */
export async function setWindowShadow(on: boolean) {
  if (!isTauri) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  await getCurrentWindow().setShadow(on).catch(() => {});
}
