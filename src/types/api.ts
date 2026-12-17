// Mirrors the Rust types serialized by src-tauri (camelCase). Keep in sync with
// src-tauri/src/{config,hardware,launcher,trainer,monitoring,commands}.

export type Tier = "mid" | "high";
export type Resolution = "720p" | "1080p" | "1440p" | "custom";
export type ConsoleProfile = "series-s" | "series-x";
export type WindowMode = "windowed" | "borderless" | "fullscreen";
export type Upscaler =
  | "fsr-off"
  | "fsr-quality"
  | "fsr-balanced"
  | "fsr-performance"
  | "dlss-quality"
  | "dlss-balanced"
  | "dlss-performance"
  | "dlss-off";
export type AmbientMode = "Constant" | "Estimate" | "Off";
export type BakeSources = "Off" | "Count" | "Upload";

export interface GraphicsSettings {
  resolution: Resolution;
  /** "WIDTHxHEIGHT", used when resolution is "custom" */
  customResolution: string;
  windowMode: WindowMode;
  console: ConsoleProfile;
  upscaler: Upscaler;
  frameGeneration: boolean;
  smoothMotion: boolean;
  rayTracing: boolean;
  ambientMode: AmbientMode;
  ambientFloor: number;
  ambientStrength: number;
  bakeSources: BakeSources;
  framesInFlight: number;
  fsrQuality: number;
  fsrSharpen: number;
  mouseLook: boolean;
  mouseSensitivity: number;
}

export type TuningMode = "auto" | "manual";
export type CcdPlacement = "far" | "off";
export interface RebarWindows {
  mb: number;
  pct: number;
}

export interface HardwareOverrides {
  mode: TuningMode;
  textureRoomPercentMid: number | null;
  textureRoomPercentHigh: number | null;
  ccd: CcdPlacement | null;
  laneCore: boolean | null;
  rebarWindows: RebarWindows | null;
  cardStepsMb: number | null;
  assumeRtx: boolean | null;
}

export type Theme = "night" | "midnight" | "obsidian" | "arctic" | "gold" | "vice" | "emerald" | "crimson" | "luxembourg" | "frost" | "black" | "og";
export type StartupBehavior = "home" | "last-screen";
export type MinimizeBehavior = "stay-open" | "minimize-on-launch";

/** settings.xml name → value, and VICTORY_* → value ("" switches it off) */
export interface AdvancedSettings {
  game: Record<string, string>;
  env: Record<string, string>;
}

export interface AppConfig {
  version: number;
  onboardingComplete: boolean;
  paths: { gtaRoot: string | null; packageDir: string | null; furrviDir: string | null; buildsDir: string | null; midBuild?: string | null; highBuild?: string | null };
  selectedTier: Tier;
  graphics: { mid: GraphicsSettings; high: GraphicsSettings; custom: GraphicsSettings };
  hardwareOverrides: HardwareOverrides;
  trainer: { fpsCounter: boolean; enabled: boolean; onStart: StartCommands };
  app: {
    theme: Theme;
    startup: StartupBehavior;
    minimize: MinimizeBehavior;
    lastScreen: string | null;
    /** Home cards hidden with Archive ("high", "max", "astra", "potato") */
    archived?: string[];
    /** themes made from the player's own pictures */
    customThemes?: { id: string; name: string }[];
    /** the custom theme in use (null: a built-in theme) */
    customTheme?: string | null;
    reduceMotion: boolean;
    /** "en", "fr", "es", "ar", "pt-BR", "ckb", "de", "lb", "it" or "ru"; empty until chosen (English) */
    language: string;
    /** Discord Rich Presence switched off */
    discordPresenceOff?: boolean;
  };
  lossless: LosslessPrefs;
  chatBridge: ChatBridgePrefs;
  /** the player's keyboard binds per build: action id → virtual-key code */
  keybinds: { mid: Record<string, number>; high: Record<string, number> };
  /** the game's settings.xml values and the host's switches per build, beyond the basic settings (only what was changed) */
  advanced?: { mid: AdvancedSettings; high: AdvancedSettings; custom?: AdvancedSettings };
  lastLaunch: {
    tier: Tier;
    at: string;
    summary: string;
    runDir: string | null;
    logPath: string | null;
  } | null;
}

export interface LoadOutcome {
  status: "fresh" | "loaded" | "migrated" | "recovered-from-corrupt";
  message: string | null;
}

export interface FileCheck {
  label: string;
  path: string;
  present: boolean;
}

export interface PackageValidation {
  path: string;
  valid: boolean;
  files: FileCheck[];
  message: string;
}

export interface LayoutInfo {
  gtaRoot: string;
  furrviDir: string;
  packageDir: string;
  midLauncher: string;
  highLauncher: string;
  runsDir: string;
  package: PackageValidation;
}

export interface Manifest {
  schema: number;
  product: string;
  version: string;
  channel: string;
  releasedAt: string;
  components: Record<string, { label: string; [k: string]: unknown }>;
  updates: { enabled: boolean; feed: string | null; note: string };
}

export interface Bootstrap {
  config: AppConfig;
  load: LoadOutcome;
  configPath: string;
  logsDir: string;
  appVersion: string;
  manifest: Manifest;
  detectedRoot: string | null;
  layout: LayoutInfo;
}

export type GpuVendor = "nvidia" | "amd" | "intel" | "other";
export type RebarStatus = "enabled" | "not-reported" | "unknown";

export interface GpuInfo {
  name: string;
  vendor: GpuVendor;
  vendorId: number;
  deviceId: number;
  dedicatedVramMb: number | null;
  isRtx: boolean;
  rtxGeneration: number | null;
  d3d12: boolean | null;
  highestShaderModel: string | null;
  shaderModel66: boolean | null;
  meshShaders: boolean | null;
  resizableBar: RebarStatus;
  driverVersion: string | null;
}

export interface CpuInfo {
  name: string;
  vendor: string;
  logicalCores: number | null;
  physicalCores: number | null;
  avx2: boolean | null;
  l3Caches: number | null;
  ccdCount: number | null;
  ccdSource: string | null;
  dualCcdRyzen: boolean;
}

export interface HardwareReport {
  gpu: GpuInfo | null;
  gpus: GpuInfo[];
  cpu: CpuInfo;
  memory: { installedMb: number | null; visibleMb: number | null; availableMb: number | null; speedMts?: number | null; ratedMts?: number | null };
  os: { name: string; build: number | null; x64: boolean | null; /** Wine version on Linux */ wine?: string };
  detectedAt: string;
  errors: string[];
}

export type CheckStatus = "pass" | "warn" | "fail" | "unknown";
export interface RequirementCheck {
  id: string;
  label: string;
  status: CheckStatus;
  detail: string;
}

export interface Capabilities {
  rtx: boolean;
  rtxSource: string;
  highAllowed: boolean;
  dlss: boolean;
  smoothMotion: boolean;
  meetsMinimum: boolean;
  /** running on Linux through Wine / Proton */
  linux?: boolean;
}

export interface Recommendation {
  tier: Tier;
  reasons: string[];
  warnings: string[];
}

export interface AutoTuning {
  textureRoomPercentMid: number;
  textureRoomPercentHigh: number;
  textureReason: string;
  ccd: CcdPlacement;
  ccdReason: string;
  laneCore: boolean;
  laneCoreReason: string;
  rebarWindows: RebarWindows;
  rebarReason: string;
  cardStepsMb: number;
  cardStepsReason: string;
}

export interface HardwareSummary {
  report: HardwareReport;
  requirements: RequirementCheck[];
  capabilities: Capabilities;
  recommendation: Recommendation;
  auto: AutoTuning;
}

export interface InstallCheck {
  root: string | null;
  package: PackageValidation;
  midLauncher: boolean;
  highLauncher: boolean;
  furrviDir: boolean;
}

export interface DependencyCheck {
  id: string;
  label: string;
  path: string;
  ok: boolean;
  requiredFor: string;
}

export type ApplyStatus = "applied" | "fixed" | "no-effect" | "unsupported" | "driver";

export interface SmoothMotionProfile {
  tier: Tier;
  executable: string;
  profileName: string | null;
  state: "ready" | "missing-profile" | "incomplete" | "unavailable";
  smoothMotionEnabled: boolean | null;
  dx12Allowed: boolean | null;
  debugBarsDisabled: boolean | null;
  note: string;
}

/** a setting in a player's NVIDIA Profile Inspector export */
export interface NipSetting {
  id: number;
  label: string | null;
  value: string;
  valueType: string;
}
export interface NipProfile {
  sourceName: string;
  name: string;
  executable: string;
  tier: string;
  settings: NipSetting[];
}
/** what an imported .nip would change; `foreign` names other programs it was made for */
export interface NipPreview {
  profiles: NipProfile[];
  foreign: string[];
}

export interface SettingApplication {
  key: string;
  label: string;
  requested: string;
  effective: string;
  status: ApplyStatus;
  via: string | null;
  matches: boolean;
  note: string;
}

export interface PreflightCheck {
  id: string;
  label: string;
  ok: boolean;
  blocking: boolean;
  detail: string;
}

export interface LaunchPlan {
  tier: Tier;
  script: string;
  program: string;
  args: string[];
  env: { name: string; value: string }[];
  cwd: string;
  launcherCommand: string;
  gameCommand: string | null;
  settings: SettingApplication[];
  checks: PreflightCheck[];
  ready: boolean;
  blockers: string[];
  runPrefix: string | null;
  runsDir: string;
}

export interface LaunchSnapshot {
  tier: Tier;
  pid: number;
  startedAt: string;
  running: boolean;
  exitCode: number | null;
  captureLog: string;
  runDir: string | null;
  tail: string[];
}

export interface GameProcess {
  pid: number;
  name: string;
  path: string | null;
  tier: Tier | null;
}

export interface RuntimeStatus {
  launch: LaunchSnapshot | null;
  processes: GameProcess[];
  running: boolean;
}

export interface TrainerFileState {
  path: string;
  present: boolean;
  size: number | null;
  sha256: string | null;
  modified: string | null;
}

export interface TrainerStatus {
  distAsi: TrainerFileState;
  distDll: TrainerFileState;
  packageAsi: TrainerFileState;
  packageDll: TrainerFileState;
  asiInSync: boolean;
  dllInSync: boolean;
  viper: TrainerFileState;
  viperMarkers: [string, boolean][];
  viperBackups: string[];
  menuKey: string;
  menuKeySource: string;
  bindings: { action: string; key: string }[];
  syncScript: TrainerFileState;
  viperExePresent: boolean;
  toggleAvailable: boolean;
  toggleReason: string;
  state: "staged" | "out-of-sync" | "missing";
}

export interface KeyChange {
  key: string;
  file: string;
  backup: string | null;
  conflicts: string[];
}

export interface SyncResult {
  ok: boolean;
  exitCode: number | null;
  output: string;
  command: string;
}

export interface PerfSample {
  at: string | null;
  fps: number;
  frameMs: number;
  preparingMs: number | null;
  gpuWaitMs: number | null;
  copyBackMs: number | null;
  draws: number | null;
}

export interface PerfSummary {
  samples: number;
  latestFps: number | null;
  latestFrameMs: number | null;
  medianFps: number | null;
  minFps: number | null;
  maxFps: number | null;
}

export interface MonitorChunk {
  path: string;
  exists: boolean;
  offset: number;
  size: number;
  samples: PerfSample[];
  lines: string[];
  modified: string | null;
}

export interface StartCommands {
  enabled: boolean;
  delaySecs: number;
  god: boolean;
  neverWanted: boolean;
  clearWeather: boolean;
  hour: number | null;
}

export interface ChatBridgePrefs {
  /** kept for older settings; always on */
  enabled: boolean;
  /** Twitch voting on (the channel is written for the trainer); the channel is kept while it's off */
  twitchOn: boolean;
  twitchChannel: string;
  /** Rumble voting on (FurrVI reads the chat while the game runs) */
  rumbleOn: boolean;
  kickChannel: string;
  rumble: string;
}

export interface ChatPlatformStatus {
  state: "off" | "waiting" | "connecting" | "live" | "error";
  detail: string;
  forwarded: number;
}

export interface ChatBridgeStatus {
  kick: ChatPlatformStatus;
  rumble: ChatPlatformStatus;
  file: string | null;
  buffered: number;
  dropped: number;
}

export interface FrameFactor {
  name: string;
  times: number;
  source: string;
}

/** Frame generators on top of the rendered rate (DLSS FG, Smooth Motion, Lossless Scaling). */
export interface OnScreen {
  multiplier: number;
  adaptiveTarget: number | null;
  factors: FrameFactor[];
  notes: string[];
}

export interface MonitorResponse {
  chunk: MonitorChunk | null;
  source: string;
  summary: PerfSummary;
  onScreen?: OnScreen;
}

// ---- saves ---------------------------------------------------------------------------------
export interface SaveSlot {
  folder: string;
  kind: "save" | "profile" | "settings" | "other";
  label: string;
  revision: number;
  size: number;
  modified: string | null;
}
export interface SaveLocation {
  id: string;
  label: string;
  note: string;
  dataDir: string;
  container: string | null;
  slots: SaveSlot[];
  importable: boolean;
}
export interface SaveImportResult {
  target: string;
  copied: string[];
  backup: string | null;
}
export interface CharacterMoney {
  /** 1 or 2: the inventory's place in the save (which protagonist is which is not confirmed). */
  character: number;
  checking: number;
  savings: number;
  cash: number;
  checkingStacks: number;
}
/** What `saves_inspect` read from one story save slot. Read only. */
export interface SaveInspection {
  slot: string;
  revision: number;
  title: string;
  slotName: string;
  savedAt: string | null;
  completion: number;
  checksumOk: boolean;
  characters: CharacterMoney[];
  checkingTotal: number;
  savingsTotal: number;
  ledgerChecking: number | null;
  ledgerSavings: number | null;
}
/** One of Buck Me's limit boxes (one per tier). */
export interface SaveBankBox {
  label: string;
  capacity: number;
  limitWith: number;
  /** active: Buck Me holds it; spare: the save has it elsewhere (moved in); missing: added. */
  status: "active" | "spare" | "missing";
  held: number;
}
export interface SaveBankState {
  character: number;
  value: number;
  limit: number;
  tier: string;
  boxes: SaveBankBox[];
  extraRows: number;
}
export interface SaveAmount {
  character: number;
  label: string;
  value: number;
  max: number;
}
export interface SaveWorldState {
  hour: number;
  minute: number;
  health: number;
  healthMax: number;
  armour: number;
  armourMax: number;
}
/** What the save editor read from one story save. */
export interface SaveEditorState {
  slot: string;
  revision: number;
  title: string;
  savedAt: string | null;
  completion: number;
  canWrite: boolean;
  writeBlocker: string | null;
  bank: SaveBankState | null;
  savings: SaveAmount | null;
  cash: SaveAmount[];
  world: SaveWorldState | null;
  ammo: SaveAmount[];
  consumables: SaveAmount[];
  sections: { id: string; name: string; size: number }[];
  jsavSize: number;
  jsavMax: number;
  position: SavePosition | null;
  map: SaveMapState | null;
  characters: SaveCharacter[];
  items: SaveItem[];
  missingItems: SaveItem[];
  statCount: number;
  garage: SaveGarageState;
}
export interface SavePosition {
  character: number;
  x: number;
  y: number;
  z: number;
}
export interface SaveMapState {
  revealed: number;
  total: number;
  visited: number;
  visitedTotal: number;
}
export interface SaveCharacter {
  character: number;
  label: string;
  meter: number;
  skills: number;
  /** health, stamina, melee stamina and focus capacity */
  growth: number[];
  profile: number;
}
export interface SaveItem {
  character: number;
  item: string;
  label: string;
  kind: "ammo" | "consumable";
  value: number;
  max: number;
}
export interface SaveStatRow {
  group: string;
  kind: string;
  row: number;
  name: string;
  label: string | null;
  qualifier: string;
  owner: number;
  value: string;
}
export interface SaveStatPage {
  total: number;
  matched: number;
  rows: SaveStatRow[];
}
export interface SavePlace {
  slot: string;
  label: string;
  character: number;
  x: number;
  y: number;
  z: number;
}
export interface SaveEditRequest {
  bankTier?: number;
  bank?: number;
  savings?: number;
  cash?: { character: number; value: number }[];
  hour?: number;
  minute?: number;
  health?: number;
  armourFull?: boolean;
  ammoFull?: boolean;
  consumablesFull?: boolean;
  raw?: { section: string; path: string[]; value: string }[];
  teleport?: [number, number, number];
  revealMap?: boolean;
  characters?: { character: number; meter?: number; skills?: number; growth?: (number | null)[]; profile?: number }[];
  armour?: number;
  items?: { character: number; item: string; value: number }[];
  stats?: { group: string; row: number; old: string; value: string }[];
  garage?: SaveGarageEdits;
}
/** A vehicle the save holds: in a garage, a character's own, a story one, or (no id) only parked in the world. */
export interface SaveGarageVehicle {
  id: string;
  name: string;
  make: string;
  model: string;
  plate: string;
  kind: "personal" | "garage" | "delivery" | "impound" | "story" | "world";
  place: string;
  garage: string | null;
  colour: string | null;
  built: boolean;
  canEdit: boolean;
  removeBlocker: string | null;
  caution: string | null;
  /** What the mod shop can change on it; empty for a vehicle the game has not built yet. */
  mods?: SaveModSlot[];
}
/** A part group of a vehicle (engine, front bumper, ...): one of its options is fitted, or none. */
export interface SaveModSlot {
  group: number;
  label: string;
  kind: "performance" | "wheels" | "body" | "lights" | "interior" | "other";
  /** The fitted option's part id; empty when the group is empty. */
  current: string;
  options: { part: string; label: string; stock: boolean }[];
  canClear: boolean;
}
export interface SaveGarage {
  id: string;
  label: string;
  capacity: number;
  free: number;
}
export interface SaveGarageState {
  vehicles: SaveGarageVehicle[];
  garages: SaveGarage[];
  blocker: string | null;
}
export interface SaveGarageEdits {
  swaps?: { vehicle: string; model: string; kit: string }[];
  removes?: string[];
  adds?: { garage: string; model: string; kit: string }[];
  /** Mod shop changes: the option (part id; empty for none) a vehicle's part group takes. */
  mods?: { vehicle: string; group: number; part: string }[];
}
export interface GarageKit {
  preset: string;
  /** empty: a build with no kit, written as a finished car (pick it by its preset) */
  kit: string;
  spec?: string;
  item?: string;
  colour: string;
  rim: string;
  tyre: string;
  /** a build of FurrVI's own (the game's, with other parts): what to pick it by, and its name */
  key?: string;
  label?: string;
}
export interface GarageModel {
  hash: string;
  model: string;
  name: string;
  make: string;
  class: number;
  kits: GarageKit[];
}
export interface GarageCatalog {
  classes: { id: number; name: string }[];
  models: GarageModel[];
}
export interface SaveEditResult {
  revision: number;
  backup: string;
  changes: string[];
}export interface BuildSettingOption {
  value: string;
  label: string;
}
export interface BuildSetting {
  var: string;
  label: string;
  kind: "choice" | "text";
  group: "menu" | "preset" | "detected";
  options: BuildSettingOption[];
  live: boolean;
  hint: string | null;
  /** the game executable reads it; false = only the fork's own launch script does, so FurrVI can't apply it */
  read: boolean;
}
export interface BuildSettings {
  source: string | null;
  flagsRead: number;
  settings: BuildSetting[];
  values: Record<string, string>;
}

export interface SaveBackup {
  name: string;
  target: string;
  created: string | null;
  path: string;
  slots: SaveSlot[];
}

// ---- custom builds -------------------------------------------------------------------------
export interface CustomBuild {
  id: string;
  name: string;
  url: string;
  dir: string;
  addedAt: string;
}
export type CustomStep = "tools" | "cloning" | "building" | "done" | "failed";
/** What building needs on this PC: cargo and the MSVC tools must be there; git is optional. */
export interface CustomTools {
  cargo: string | null;
  msvc: boolean;
  git: string | null;
}
export interface CustomStatus {
  build: CustomBuild;
  state: "installing" | "ready" | "failed" | "not-built" | "missing";
  step: CustomStep | null;
  message: string;
  exe: string | null;
  trainerLoader: boolean | null;
  /** larp (a release or its source): plays with ASTRA's settings */
  larp?: boolean;
  /** a Vodka release (furrVIco/furrvi-VDK): ASTRA's settings, Vodka's own cache and saves, the menu via FurrVI's build of its version */
  vodka?: boolean;
  dataDir: string;
  log: string | null;
  logTail: string[];
  /** the last build stopped because Rust / the C++ build tools are missing */
  needsTools: boolean;
  /** a folder on this PC imported as it is: removing it never deletes its files */
  imported: boolean;
}

// ---- VODKA --------------------------------------------------------------------------------
/** VODKA's launcher-side choices (`vodka.json`; src-tauri/src/vodka.rs). An empty path means "find it". */
export interface VodkaPrefs {
  exe: string;
  gameExe: string;
  root: string;
  dataDir: string;
  cacheDir: string;
  selected: boolean;
  console: "series-s" | "series-x";
  /** --stream-budget; null lets VODKA pick */
  streamBudget?: number | null;
  /** --card-budget; null lets VODKA pick */
  cardBudget?: number | null;
  skipIntro: boolean;
  /** the FurrVI menu build, for versions that have one */
  menu: boolean;
  overrideSettings: boolean;
  /** settings.ini writes, only with overrideSettings */
  settings: Record<string, string>;
  /** more LARP_ settings, `LARP_NAME=value; …` */
  extraEnv?: string;
  /** the last count of untested settings the player changed */
  untestedPicks?: number;
}
/** What the VODKA card reads: its prefs, the resolved paths and its build's download. */
export interface VodkaInfo {
  prefs: VodkaPrefs;
  exe: string;
  gameExe: string;
  root: string;
  dataDir: string;
  cacheDir: string;
  settingsFile: string;
  exeOk: boolean;
  gameOk: boolean;
  /** shader-replace\ beside vodka.exe */
  shaderReplace?: boolean;
  vodkaDir: string | null;
  vodkaVersion: string | null;
  vodkaJob: { running: boolean; failed: boolean; message: string; received: number; total: number } | null;
}

// ---- shader pre-compiling -----------------------------------------------------------------
export interface ShaderJob {
  step: "running" | "done" | "failed" | "stopped";
  message: string;
  log: string;
  shaders: number;
  failed: number;
  /** how far through the game's files, when the host reports it */
  percent: number | null;
  /** "shaders", then "pipelines" while the host warms the pipelines earlier starts wrote down */
  phase: "shaders" | "pipelines" | "library";
  pipelines: number;
  pipelinesTotal: number;
  /** what the NVIDIA shader cache size check found and did */
  driver: string | null;
  startedAt: string;
}
export interface ShaderMarker {
  runtime: string;
  at: string;
  shaders: number;
  failed: number;
  seconds: number;
  /** pipelines warmed by that run */
  pipelines?: number;
}
export interface ShaderTarget {
  /** "mid", "high" or "custom:<id>" */
  key: string;
  label: string;
  supported: boolean;
  reason: string | null;
  job: ShaderJob | null;
  last: ShaderMarker | null;
  /** the last pre-compile was for this very build */
  current: boolean;
}

// ---- DLSS unlock ---------------------------------------------------------------------------
export interface DlssUnlockInstalled {
  files: string[];
  dirs: string[];
  backedUp: string[];
  source: string;
  installedAt: string;
}
export interface DlssUnlockStatus {
  hostDir: string;
  installed: DlssUnlockInstalled | null;
  foreign: boolean;
  releasesUrl: string;
}

export interface StallReport {
  stalled: boolean;
  count: number;
  worstMs: number;
  log: string | null;
}

export interface LosslessPrefs {
  exe: string | null;
  startWithGame: boolean;
  autoScale: boolean;
  autoScaleDelay: number;
  scalingType: string;
  frameGeneration: string;
  lsfgMode: string;
  lsfgMultiplier: number;
  lsfgTarget: number;
  flowScale: number;
  lsfgSize: string;
  sharpness: number;
  drawFps: boolean;
}
export interface LosslessStatus {
  exe: string | null;
  valid: boolean;
  message: string;
  running: boolean;
  settings: string;
  profilesWritten: boolean;
}

// ---- run reports ----------------------------------------------------------------------------
export interface RunInfo {
  path: string;
  tier: "mid" | "high" | "max" | "astra" | "potato" | "vodka" | "custom";
  label: string;
  modified: string | null;
  size: number;
}
export interface RunSample {
  t: number;
  fps: number;
  ms: number;
  prep: number;
  copies: number;
  copyMb: number;
  textures: number;
  texMb: number;
  wait: number;
  back: number;
  backMb: number;
  draws: number;
  heap: number;
}
export interface RunSummary {
  median: number | null;
  low: number | null;
  worst: number | null;
  best: number | null;
  under15: number | null;
  toWorld: number | null;
  worldS: number;
  msMedian: number | null;
  drawsMedian: number | null;
}
export interface RunWarn {
  level: string;
  module: string;
  key: string;
  n: number;
  first: number;
  last: number;
  example: string;
}
export interface RunLogLine {
  t: number;
  level: string;
  module: string;
  text: string;
}
export interface RunHistoryRow {
  path: string;
  when: string | null;
  summary: RunSummary;
  console: string | null;
}
export interface RunReport {
  run: RunInfo;
  started: string | null;
  span: number;
  console: string | null;
  build: string | null;
  switches: [string, string][];
  summary: RunSummary;
  samples: RunSample[];
  worst: RunSample[];
  warns: RunWarn[];
  noise: [string, number][];
  lines: RunLogLine[];
  totalLines: number;
  history: RunHistoryRow[];
  worldDraws: number;
  /** what the launcher handed this run (src-tauri/src/launches), when a launch record fits the log */
  launch: LaunchRecord | null;
  /** the game's own settings.xml beside the run, as it is now */
  gameSettings: [string, string][];
  gameSettingsPath: string | null;
}
export interface LaunchRecord {
  time: string;
  tier: string;
  label: string;
  launcherVersion: string;
  command: string;
  sections: { title: string; rows: [string, string][] }[];
}

// ---- MID / HIGH builds from GitHub (src-tauri/src/tierbuild) ----------------------------------
export type TierJobStep = "checking" | "downloading" | "extracting" | "done" | "failed";
export interface TierJob {
  step: TierJobStep;
  message: string;
  received: number;
  total: number;
  tag: string | null;
}
export interface TierBuildStatus {
  tier: Tier;
  /** "downloaded" by the launcher, "local" (the original MID/HIGH scripts on this PC), or "none" */
  source: "downloaded" | "local" | "none";
  installed: boolean;
  dir: string | null;
  version: string | null;
  repo: string;
  repoUrl: string;
  buildsDir: string | null;
  job: TierJob | null;
}
/** The latest FurrVI launcher release (furrVIco/furrVI-launcher) against this launcher. */
export interface LauncherUpdate {
  current: string;
  latest: string;
  newer: boolean;
  name: string;
  publishedAt: string;
  htmlUrl: string;
  assetName: string;
  assetUrl: string;
  size: number;
  sha256: string | null;
  /** "Windows 10" for the Windows 10 edition of the launcher, else "" */
  edition?: string;
}

export interface TierRelease {
  tag: string;
  name: string;
  publishedAt: string;
  htmlUrl: string;
  assetName: string;
  assetUrl: string;
  size: number;
}

// ---- KELVAROK -------------------------------------------------------------------------------
/** KELVAROK's launcher-side choices (`kelvarok.json`; src-tauri/src/kelvarok.rs). An empty path means "find it". */
export interface KelvarokPrefs {
  exe: string;
  gameExe: string;
  root: string;
  selected: boolean;
  console: "series-s" | "series-x";
  skipIntro: boolean;
  /** the FurrVI menu build */
  menu: boolean;
  overrideSettings: boolean;
  /** the settings written over Kelvarok's own, key → value */
  settings: Record<string, string>;
  /** more settings for test runs, `NAME=value; …` */
  extraEnv: string;
}
/** One of Kelvarok's settings, as its catalogue lists it (`kelvarok-cli settings --json`). */
export interface KelvarokSetting {
  key: string;
  label: string;
  group: string;
  kind: "select" | "number" | "bool" | "text";
  value: string | null;
  default: string | null;
  /** a select's (or bool's) values as [value, label] */
  values: [string, string][] | null;
  hint: string | null;
}
/** What the KELVAROK card reads: its prefs, the resolved paths, its build and the settings catalogue. */
export interface KelvarokInfo {
  prefs: KelvarokPrefs;
  exe: string;
  gameExe: string;
  root: string;
  titleHome: string;
  graphicsFile: string;
  settingsFile: string;
  exeOk: boolean;
  gameOk: boolean;
  kelvarokDir: string | null;
  kelvarokVersion: string | null;
  kelvarokJob: { running: boolean; failed: boolean; message: string; received: number; total: number } | null;
  catalogue: KelvarokSetting[];
}
