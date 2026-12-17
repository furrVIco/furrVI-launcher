// Browser-only preview backend so the UI can be developed with `npm run dev` outside Tauri.
// Everything here is labelled as preview data in the UI; nothing launches, writes or detects.

import type { AppConfig, GraphicsSettings, HardwareSummary, LaunchPlan, Tier } from "@/types/api";

const mid: GraphicsSettings = {
  resolution: "1080p",
  customResolution: "1920x1080",
  windowMode: "windowed",
  console: "series-s",
  upscaler: "fsr-quality",
  frameGeneration: false,
  smoothMotion: true,
  rayTracing: false,
  ambientMode: "Constant",
  ambientFloor: 0.28,
  ambientStrength: 0.8,
  bakeSources: "Upload",
  framesInFlight: 2,
  fsrQuality: 2,
  fsrSharpen: 0.45,
  mouseLook: false,
  mouseSensitivity: 1,
};

export const PREVIEW_CONFIG: AppConfig = {
  version: 1,
  onboardingComplete: false,
  paths: { gtaRoot: null, packageDir: null, furrviDir: null, buildsDir: null },
  selectedTier: "mid",
  graphics: {
    mid,
    high: { ...mid, upscaler: "dlss-quality", ambientMode: "Estimate", ambientFloor: 0.42 },
    custom: mid,
  },
  hardwareOverrides: {
    mode: "auto",
    textureRoomPercentMid: null,
    textureRoomPercentHigh: null,
    ccd: null,
    laneCore: null,
    rebarWindows: null,
    cardStepsMb: null,
    assumeRtx: null,
  },
  trainer: { fpsCounter: true, enabled: true, onStart: { enabled: false, delaySecs: 60, god: false, neverWanted: false, clearWeather: false, hour: null } },
  chatBridge: { enabled: true, twitchOn: true, twitchChannel: "", rumbleOn: true, kickChannel: "", rumble: "" },
  keybinds: { mid: {}, high: {} },
  advanced: { mid: { game: {}, env: {} }, high: { game: { motionBlur: "false" }, env: { VICTORY_FAST_CORES: "3" } } },
  lossless: { exe: null, startWithGame: false, autoScale: true, autoScaleDelay: 10, scalingType: "Off", frameGeneration: "LSFG3", lsfgMode: "FIXED", lsfgMultiplier: 2, lsfgTarget: 120, flowScale: 75, lsfgSize: "BALANCED", sharpness: 5, drawFps: true },
  app: { theme: "night", startup: "home", minimize: "stay-open", lastScreen: null, reduceMotion: false, language: "" },
  lastLaunch: null,
};

let config: AppConfig = structuredClone(PREVIEW_CONFIG);
/** shader pre-compiles started in the preview */
const previewShaders: Record<string, { step: "running" | "done" | "stopped"; polls: number }> = {};
const ROOT = "C:\\GTA (preview)";
const PKG = `${ROOT}\\xcl-dev\\retail-runs\\package-1.0.2.1`;

const hardware: HardwareSummary = {
  report: {
    gpu: {
      name: "Preview GPU (RTX 40 series)",
      vendor: "nvidia",
      vendorId: 0x10de,
      deviceId: 0,
      dedicatedVramMb: 24576,
      isRtx: true,
      rtxGeneration: 40,
      d3d12: true,
      highestShaderModel: "6.8",
      shaderModel66: true,
      meshShaders: true,
      resizableBar: "enabled",
      driverVersion: null,
    },
    gpus: [],
    cpu: {
      name: "Preview CPU (two-CCD Ryzen)",
      vendor: "AuthenticAMD",
      logicalCores: 32,
      physicalCores: 16,
      avx2: true,
      l3Caches: 2,
      ccdCount: 2,
      ccdSource: "L3 cache topology",
      dualCcdRyzen: true,
    },
    memory: { installedMb: 65536, visibleMb: 64618, availableMb: 32000 },
    os: { name: "Windows 11 (preview)", build: 26200, x64: true },
    detectedAt: new Date().toISOString(),
    errors: ["Preview mode: these are placeholder values, not your hardware."],
  },
  requirements: [
    { id: "os", label: "Windows 10/11 x64", status: "pass", detail: "Windows 11 (preview)" },
    { id: "avx2", label: "CPU with AVX2", status: "pass", detail: "AVX2 supported" },
    { id: "d3d12", label: "Direct3D 12 GPU", status: "pass", detail: "Preview GPU" },
    { id: "sm66", label: "Shader Model 6.6", status: "pass", detail: "Highest supported: 6.8" },
    { id: "mesh", label: "Mesh shaders", status: "pass", detail: "Supported" },
    { id: "vram", label: "8 GB VRAM", status: "pass", detail: "24 GB dedicated" },
    { id: "ram", label: "32 GB RAM", status: "pass", detail: "64 GB installed" },
  ],
  capabilities: { rtx: true, rtxSource: "detected", highAllowed: true, dlss: true, smoothMotion: true, meetsMinimum: true },
  recommendation: {
    tier: "high",
    reasons: ["Preview: an RTX card gets HIGH (DLSS and NVIDIA scene lighting)."],
    warnings: [],
  },
  auto: {
    textureRoomPercentMid: 88,
    textureRoomPercentHigh: 94,
    textureReason: "24 GB VRAM: MID 88 / HIGH 94",
    ccd: "far",
    ccdReason: "2 CCDs: far placement",
    laneCore: true,
    laneCoreReason: "16 cores: on",
    rebarWindows: { mb: 1024, pct: 95 },
    rebarReason: "Resizable BAR on and 16 GB+ VRAM: 1024 MB / 95%",
    cardStepsMb: 16,
    cardStepsReason: "16 MB (the heavy-scene stall fix)",
  },
};

const pkg = {
  path: PKG,
  valid: true,
  message: "Game package found (preview).",
  files: [
    { label: "game_scarlett_master.exe", path: `${PKG}\\game_scarlett_master.exe`, present: true },
    { label: "game_scarlett_master.viper", path: `${PKG}\\game_scarlett_master.viper`, present: true },
  ],
};

function plan(tier: Tier): LaunchPlan {
  return {
    tier,
    script: tier === "mid" ? `${ROOT}\\cool_fox-release\\strong3\\Launch-Impressed-3436-SM-Frozen-1F30.ps1` : `${ROOT}\\victory-dev-v2\\Launch-TrustNo1-1080p-SM-Trainer.ps1`,
    program: "powershell.exe",
    args: [],
    env: [],
    cwd: ROOT,
    launcherCommand: "Preview mode: run inside the FurrVI app to see the real command.",
    gameCommand: null,
    settings: [],
    checks: [{ id: "preview", label: "Preview mode", ok: false, blocking: true, detail: "Launching only works inside the FurrVI app." }],
    ready: false,
    blockers: ["Preview mode: launching only works inside the FurrVI app."],
    runPrefix: null,
    runsDir: `${ROOT}\\victory-dev-v2\\runs`,
  };
}

const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** two pretend custom builds, so the popup's rename and remove can be tried in the browser */
const PREVIEW_BUILDS = [
  { id: "upstream", name: "VIctory (upstream)", url: "https://github.com/preview/victory", dir: "C:\\GTA (preview)\\custom\\victory", addedAt: "2026-11-20T12:00:00Z" },
  { id: "main", name: "main", url: "https://github.com/preview/victory/tree/main", dir: "C:\\GTA (preview)\\custom\\main", addedAt: "2026-11-25T12:00:00Z" },
];

export async function previewInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  await delay(cmd === "detect_hardware" ? 700 : 120);
  const layout = {
    gtaRoot: ROOT,
    furrviDir: `${ROOT}\\FurrVI`,
    packageDir: PKG,
    midLauncher: plan("mid").script,
    highLauncher: plan("high").script,
    runsDir: `${ROOT}\\victory-dev-v2\\runs`,
    package: pkg,
  };
  const r = (v: unknown) => v as T;
  switch (cmd) {
    case "bootstrap":
      return r({
        config,
        load: { status: "fresh", message: null },
        configPath: "(preview) %APPDATA%\\com.furrvi.launcher\\config.json",
        logsDir: "(preview)",
        appVersion: "1.0.0",
        manifest: { schema: 1, product: "FurrVI", version: "1.0.0", channel: "preview", releasedAt: "2026-11-28", components: {}, updates: { enabled: false, feed: null, note: "Automatic updates are not part of this release." } },
        detectedRoot: ROOT,
        layout,
      });
    case "get_layout":
      return r(layout);
    case "nvidia_smooth_motion_status":
      return r([
        { tier: "mid", executable: "furrvi-mid.exe", profileName: "Preview MID profile", state: "unavailable", smoothMotionEnabled: null, dx12Allowed: null, debugBarsDisabled: null, note: "Preview mode cannot read the installed NVIDIA driver database." },
        { tier: "high", executable: "furrvi-high.exe", profileName: "Preview HIGH profile", state: "unavailable", smoothMotionEnabled: null, dx12Allowed: null, debugBarsDisabled: null, note: "Preview mode cannot read the installed NVIDIA driver database." },
      ]);
    case "is_elevated":
      return r(true);
    case "twitch_channel_get":
      return r(null);
    case "vote_delay_get":
      return r(0);
    case "vote_delay_set":
      return r(Math.min(30, Math.max(0, Number(args?.secs ?? 0))));
    case "twitch_channel_set":
      return r(String(args?.channel ?? "").trim().toLowerCase() || null);
    case "detect_hardware":
      return r(hardware);
    case "validate_install":
    case "auto_detect_install":
      return r({ root: ROOT, package: pkg, midLauncher: true, highLauncher: true, furrviDir: true });
    case "check_dependencies":
      return r([{ id: "preview", label: "Preview mode (no file checks)", path: ROOT, ok: true, requiredFor: "—" }]);
    case "config_get":
      return r(config);
    case "save_config":
      config = structuredClone(args?.config as AppConfig);
      return r(config);
    case "launch_plan":
      return r(plan((args?.tier as Tier) ?? "mid"));
    case "launch_status":
      return r({ launch: null, processes: [], running: false });
    case "trainer_status":
      return r({
        distAsi: { path: `${ROOT}\\FurrVI\\dist\\shvi\\plugins\\trainer.asi`, present: true, size: null, sha256: null, modified: null },
        distDll: { path: `${ROOT}\\FurrVI\\dist\\mods\\viper_trainer.dll`, present: true, size: null, sha256: null, modified: null },
        packageAsi: { path: `${PKG}\\shvi\\plugins\\trainer.asi`, present: true, size: null, sha256: null, modified: null },
        packageDll: { path: `${PKG}\\mods\\viper_trainer.dll`, present: true, size: null, sha256: null, modified: null },
        asiInSync: true,
        dllInSync: true,
        viper: { path: `${PKG}\\game_scarlett_master.viper`, present: true, size: null, sha256: null, modified: null },
        viperMarkers: [["FurrVI", true], ["Remove clothing", true], ["Object spooner", true]],
        viperBackups: [],
        menuKey: "F4",
        menuKeySource: "preview",
        bindings: [{ action: "menu", key: "F4" }],
        syncScript: { path: `${ROOT}\\FurrVI\\Sync-Trainer.ps1`, present: true, size: null, sha256: null, modified: null },
        viperExePresent: true,
        toggleAvailable: false,
        toggleReason: "Preview mode.",
        state: "staged",
      });
    case "monitor_poll":
      return r({ chunk: null, source: "preview (no logs)", summary: { samples: 0, latestFps: null, latestFrameMs: null, medianFps: null, minFps: null, maxFps: null }, onScreen: { multiplier: 1, adaptiveTarget: null, factors: [], notes: [] } });
    case "get_autostart":
      return r({ enabled: false, currentExe: false });
    case "saves_list":
      return r([{ id: "astra", label: "ASTRA", note: "ASTRA plays from this folder directly.", dataDir: `${ROOT}\\larp-run\\data`, container: `${ROOT}\\larp-run\\data\\saves`, importable: true, slots: [{ folder: "SARC0015~preview", kind: "save", label: "Autosave", revision: 2520, size: 409456, modified: new Date().toISOString() }] }]);
    case "tier_builds":
      return r(previewTierBuilds());
    case "launcher_update_check":
      return r({ current: "1.0.8", latest: "v1.0.9", newer: true, name: "FurrVI launcher v1.0.9", publishedAt: "2026-11-30T05:00:00Z", htmlUrl: "https://github.com/furrVIco/furrVI-launcher/releases/latest", assetName: "FurrVI_1.0.9_x64-setup.exe", assetUrl: "", size: 17_260_000, sha256: null });
    case "launcher_update_install":
      return Promise.reject(new Error("Preview mode: nothing is downloaded."));
    case "tier_build_check":
      return r({ tag: "v1.1.0", name: "FurrVI " + String(args?.tier).toUpperCase() + " 1.1.0", publishedAt: "2026-11-29T18:00:00Z", htmlUrl: "https://github.com/furrVIco/furrVI-" + String(args?.tier), assetName: "furrVI-" + String(args?.tier) + ".zip", assetUrl: "", size: 734003200 });
    case "tier_build_install":
      return r(previewTierInstall(args?.tier as Tier));
    case "tier_build_locate":
      PREVIEW_TIERS[args?.tier as Tier] = { installed: true, version: "v1.0.0", started: null };
      return r(previewTierBuilds().find((b) => b.tier === args?.tier));
    case "tier_build_delete":
      return r(previewTierDelete(args?.tier as Tier));
    case "custom_list":
      return r(PREVIEW_BUILDS.map((b) => ({ build: b, state: "ready", step: null, message: "", exe: null, trainerLoader: true, dataDir: b.dir, log: null, logTail: [], needsTools: false })));
    case "shader_targets": {
      // a pre-compile started in the preview counts up over a few polls, then finishes
      const job = (key: string) => {
        const j = previewShaders[key];
        if (!j) return null;
        if (j.step === "running") {
          j.polls += 1;
          if (j.polls >= 5) j.step = "done";
        }
        const n = Math.min(25800, j.polls * 5200);
        return { step: j.step, message: j.step === "done" ? `${n} shaders pre-compiled in 2 min 0 s.` : j.step === "stopped" ? "Stopped." : "", log: "", shaders: n, failed: 0, percent: j.step === "running" ? Math.min(99, j.polls * 20) : null, startedAt: "" };
      };
      return r([
        { key: "mid", label: "FurrVI MID", supported: true, reason: null, job: job("mid"), last: { runtime: "", at: "2026-11-30T15:21:00Z", shaders: 25776, failed: 229, seconds: 106 }, current: previewShaders.mid?.step === "done" },
        { key: "high", label: "FurrVI HIGH", supported: true, reason: null, job: job("high"), last: { runtime: "", at: "2026-11-28T10:00:00Z", shaders: 25800, failed: 230, seconds: 110 }, current: previewShaders.high?.step === "done" },
        ...PREVIEW_BUILDS.map((b, i) => ({ key: `custom:${b.id}`, label: b.name, supported: i === 0, reason: i === 0 ? null : "This build has no shader pre-compiler (its host lacks the `shaders` command).", job: null, last: null, current: false })),
      ]);
    }
    case "shader_start":
      previewShaders[String(args?.key)] = { step: "running", polls: 0 };
      return r(undefined);
    case "shader_stop": {
      const j = previewShaders[String(args?.key)];
      if (j?.step === "running") j.step = "stopped";
      return r(undefined);
    }
    case "custom_ready":
      return r(false);
    case "custom_tools":
      return r({ cargo: null, msvc: false, git: null });
    case "custom_rename": {
      const b = PREVIEW_BUILDS.find((x) => x.id === args?.id);
      if (b) b.name = String(args?.name ?? "").trim() || b.name;
      return r(undefined);
    }
    case "custom_remove":
      PREVIEW_BUILDS.splice(PREVIEW_BUILDS.findIndex((x) => x.id === args?.id) >>> 0, 1);
      return r("Deleted the build's folder and its saves.");
    case "saves_editor_open":
      return r({
        slot: "SARC0015~preview", revision: 2520, title: "(Autosave) Company Cars", savedAt: new Date().toISOString(), completion: 12.87, canWrite: true, writeBlocker: null,
        bank: { character: 1, value: 11780, limit: 100000, tier: "Silver", extraRows: 0, boxes: [
          { label: "Standard", capacity: 15000, limitWith: 15000, status: "active", held: 11780 },
          { label: "Silver", capacity: 85000, limitWith: 100000, status: "active", held: 0 },
          { label: "Gold", capacity: 400000, limitWith: 500000, status: "spare", held: 0 },
          { label: "Black", capacity: 1500000, limitWith: 2000000, status: "spare", held: 0 } ] },
        savings: { character: 1, label: "Family Savings", value: 700, max: 2000000 },
        cash: [{ character: 1, label: "Lucia", value: 12367, max: 20000 }, { character: 2, label: "Jason", value: 20000, max: 20000 }],
        world: { hour: 14, minute: 24, health: 102.456, healthMax: 250, armour: 0, armourMax: 0 },
        ammo: [{ character: 1, label: "Pistol ammo", value: 74, max: 100 }, { character: 1, label: "SMG ammo", value: 62, max: 300 }, { character: 2, label: "Assault rifle ammo", value: 84, max: 300 }],
        consumables: [{ character: 1, label: "Zombix", value: 3, max: 5 }, { character: 2, label: "Cigarettes", value: 20, max: 40 }],
        sections: [{ id: "765fb4e3", name: "Clock and world", size: 1200 }, { id: "d3f59a5e", name: "Inventory", size: 640000 }, { id: "0635cbd9", name: "Stats", size: 310000 }],
        jsavSize: 1380272, jsavMax: 2080000, statCount: 23760,
        position: { character: 1, x: -5359.158691, y: 3486.42749, z: 66.623932 },
        map: { revealed: 295, total: 889, visited: 5, visitedTotal: 52 },
        characters: [
          { character: 1, label: "Lucia", meter: 50, skills: 50, growth: [65, 65, 75, 50], profile: -77.25 },
          { character: 2, label: "Jason", meter: 50, skills: 50, growth: [65, 60, 75, 75], profile: -77.25 },
        ],
        items: [
          { character: 1, item: "a1", label: "Assault rifle ammo", kind: "ammo", value: 205, max: 300 }, { character: 1, item: "a2", label: "Shotgun ammo", kind: "ammo", value: 100, max: 100 },
          { character: 1, item: "a3", label: "Pistol ammo", kind: "ammo", value: 42, max: 100 }, { character: 2, item: "a3", label: "Pistol ammo", kind: "ammo", value: 12, max: 100 },
          { character: 2, item: "a4", label: "SMG ammo", kind: "ammo", value: 203, max: 300 }, { character: 1, item: "c1", label: "Cigarettes", kind: "consumable", value: 40, max: 40 },
          { character: 2, item: "c2", label: "Zombix", kind: "consumable", value: 5, max: 5 }, { character: 1, item: "c3", label: "Driip Vape", kind: "consumable", value: 1, max: 2 },
        ],
        missingItems: [{ character: 1, item: "a9", label: "Minigun ammo", kind: "ammo", value: 0, max: 300 }, { character: 2, item: "c4", label: "Adrenaline", kind: "consumable", value: 0, max: 3 }],
        garage: {
          blocker: null,
          vehicles: [
            { id: "101", name: "Montagne", make: "Vapid", model: "montagne", plate: "GS8 12Y", kind: "personal", place: "Lucia's personal vehicle", garage: null, colour: null, built: true, canEdit: true, removeBlocker: "A character's personal vehicle can be swapped, not removed.", caution: "The story may expect this character's own vehicle." },
            { id: "102", name: "'70 Ganado", make: "Vapid", model: "ganado", plate: "J26 4B7", kind: "story", place: "Story vehicle", garage: null, colour: null, built: true, canEdit: true, removeBlocker: "The story or the world tracks this vehicle, so it stays.", caution: "A mission may expect this exact vehicle." },
            { id: "103", name: "Sultan", make: "Karin", model: "sultan", plate: "EL8 59T", kind: "garage", place: "Property 6b73f22b, spot 1", garage: "201", colour: "#1c1c1c", built: true, canEdit: true, mods: [
              { group: 1, label: "Engine", kind: "performance", current: "e2", options: [{ part: "e1", label: "Level 1", stock: false }, { part: "e2", label: "Level 2", stock: false }, { part: "e3", label: "Level 3", stock: false }, { part: "e4", label: "Level 4", stock: false }], canClear: true },
              { group: 2, label: "Transmission", kind: "performance", current: "", options: [{ part: "t1", label: "Level 1", stock: false }, { part: "t2", label: "Level 2", stock: false }, { part: "t3", label: "Level 3", stock: false }, { part: "t4", label: "Level 4", stock: false }], canClear: true },
              { group: 3, label: "Rims", kind: "wheels", current: "r1", options: [{ part: "r1", label: "Rim street 031", stock: true }, { part: "r2", label: "Rim donk 001", stock: false }], canClear: false },
              { group: 4, label: "Spoiler", kind: "body", current: "", options: [{ part: "s1", label: "Option 1", stock: false }, { part: "s2", label: "Option 2", stock: false }], canClear: false },
              { group: 5, label: "Bumper front", kind: "body", current: "b1", options: [{ part: "b1", label: "Option 1", stock: true }, { part: "b2", label: "Option 2", stock: false }], canClear: false },
            ], removeBlocker: null, caution: null },
            { id: "104", name: "Akane", make: "Declasse", model: "akane", plate: "", kind: "garage", place: "Washington Beach garage, spot 1", garage: "204", colour: "#b5b3b3", built: false, canEdit: true, removeBlocker: null, caution: null },
            { id: "", name: "Jugular", make: "Ocelot", model: "jugular", plate: "IO0 01Z", kind: "world", place: "Parked in the world", garage: null, colour: null, built: true, canEdit: false, removeBlocker: null, caution: null },
          ],
          garages: [
            { id: "201", label: "Property 6b73f22b", capacity: 1, free: 0 },
            { id: "202", label: "Salton garage", capacity: 1, free: 1 },
            { id: "203", label: "Starlet garage", capacity: 2, free: 2 },
            { id: "204", label: "Washington Beach garage", capacity: 1, free: 0 },
          ],
        },
      });
    case "saves_garage_catalog":
      return r({
        classes: [{ id: 1, name: "Sedans" }, { id: 4, name: "Muscle" }, { id: 6, name: "Sports" }, { id: 8, name: "Motorcycles" }, { id: 18, name: "Emergency" }],
        models: [
          { hash: "39da2754", model: "sultan", name: "Sultan", make: "Karin", class: 6, kits: [{ preset: "701f3482", kit: "94c11633", colour: "#1c1c1c", rim: "rim_street_035", tyre: "tyre_car_001" }, { preset: "701f3483", kit: "94c11634", colour: "#7a1f1f", rim: "rim_uni_10_alloy_001", tyre: "tyre_car_001" }, { preset: "701f3484", kit: "94c11635", colour: "#1f3f7a", rim: "", tyre: "" }] },
          { hash: "8316534f", model: "akane", name: "Akane", make: "Declasse", class: 1, kits: [{ preset: "1", kit: "2", colour: "#b5b3b3", rim: "rim_uni_10_alloy_001", tyre: "tyre_car_001" }] },
          { hash: "94b395c5", model: "gauntlet", name: "Gauntlet Hellfire", make: "Bravado", class: 4, kits: [{ preset: "3", kit: "4", colour: "#0d0d0d", rim: "rim_muscle_035", tyre: "tyre_car_001" }, { preset: "5", kit: "6", colour: "#d98a1c", rim: "rim_muscle_012", tyre: "tyre_car_002" }] },
          { hash: "9d45fc69", model: "montagne_police", name: "Police Montagne", make: "Vapid", class: 18, kits: [{ preset: "e446408d", kit: "", colour: "#1c1c1c", rim: "rim_serv911_01", tyre: "tyre_car_001", spec: "3eb95635", item: "5c9a1f3d" }, { preset: "9c9f68de", kit: "", colour: "#3d4240", rim: "rim_serv911_01", tyre: "tyre_car_001", spec: "3eb95635", item: "5c9a1f3d" }, { preset: "38332f67", kit: "", colour: "#a1a09f", rim: "rim_serv911_03", tyre: "tyre_truck_001", spec: "3eb95635", item: "5c9a1f3d" }, { preset: "e446408d", kit: "", colour: "#1c1c1c", rim: "rim_serv911_01", tyre: "tyre_car_001", spec: "3eb95635", item: "5c9a1f3d", key: "e446408d-pushbar", label: "Push bar" }] },
          { hash: "81e38f7f", model: "avarus", name: "Avarus", make: "LCC", class: 8, kits: [{ preset: "7", kit: "8", colour: "#45384f", rim: "rim_motorbike_street_002", tyre: "tyre_motorbike_american_001" }] },
        ],
      });
    case "saves_editor_stats":
      return r({ total: 23760, matched: 2, rows: [
        { group: "$0x97232209", kind: "int64_array", row: 2027, name: "a3f1c2d4", label: "Money in the bank", qualifier: "00000000", owner: 2, value: "11780" },
        { group: "$0x77096582", kind: "bool", row: 82, name: "0f4a0603", label: "Region visited", qualifier: "6f2d0b11", owner: 0, value: "false" } ] });
    case "saves_editor_places":
      return r([{ slot: "SARC0001~p", label: "Save slot 1", character: 1, x: 1643.57, y: 1745.54, z: 2.94 }, { slot: "SARC0004~p", label: "Save slot 4", character: 1, x: -1717.83, y: 420.33, z: 3.91 }]);
    case "saves_editor_section":
      return r('{"$0x7a47cb05":{"$0x765fb4e3":{"$0xc8893d05":14,"$0xfb8c5018":24,"$0xae65d6cb":22}}}');
    case "saves_inspect":
      return r({
        slot: "SARC0015~preview",
        revision: 1,
        title: "(Autosave) Preview",
        slotName: "SARC0015",
        savedAt: "2026-11-29T12:00:00+00:00",
        completion: 70.29,
        checksumOk: true,
        characters: [
          { character: 1, checking: 999870769, savings: 1000000, cash: 1900, checkingStacks: 670 },
          { character: 2, checking: 0, savings: 0, cash: 7666, checkingStacks: 0 },
        ],
        checkingTotal: 999870769,
        savingsTotal: 1000000,
        ledgerChecking: 999870769,
        ledgerSavings: 600000,
      });
    case "lossless_status":
      return r({ exe: null, valid: false, message: "Preview", running: false, settings: "", profilesWritten: false });
    case "custom_stall_status":
      return r({ stalled: false, count: 0, worstMs: 0, log: null });
    case "dlss_unlock_status":
      return r({ hostDir: "(preview)", installed: null, foreign: false, releasesUrl: "https://github.com/ShyVortex/dlss-unlocked/releases" });
    case "current_log_path":
      return r(null);
    case "logs_folder":
      return r(`${ROOT}\\victory-dev-v2\\runs`);
    // multiplayer (browser preview only: sample data so the page can be laid out)
    case "mp_status":
      return r({ available: true, dev: true, bundled: true, installed: true, canHost: true, gameServer: null, serverBuilt: true, processes: 1, bind: "100.101.102.103:7777", recording: true, recordingSamples: 640, recordingPath: "", onlineLine: null, serverLog: [], botLog: [], gameLog: [] });
    case "mp_tailscale":
      return r({ installed: true, connected: true, ip: "100.101.102.103", dnsName: "my-pc.tail1234.ts.net", firewall: false, warp: false, state: "Running", peersOnline: 1 });
    case "mp_tailscale_connect":
      return r({ url: null, message: "Tailscale is already connected." });
    case "mp_tailscale_open":
      return r(undefined);
    case "mp_browse":
    case "mp_query": {
      const all = [
        { address: "100.101.102.103:7777", host: "my-pc", dnsName: "my-pc.tail1234.ts.net", own: true, local: false, pingMs: 1, info: { name: "Vice Beach Cruise", desc: "Chill driving, meet at the pier", players: [{ id: 1, name: "Host", ping: 1 }, { id: 2, name: "Friend", ping: 18 }], max: 8, spawn: [-1376.3, 439.4, 2.4, 0], uptime: 4210, proto: 1, build: 1 } },
        { address: "100.88.10.4:7777", host: "friend-pc", dnsName: "friend-pc.tail1234.ts.net", own: false, local: false, pingMs: 24, info: { name: "Late night heists", desc: "", players: [], max: 4, spawn: [-3344.6, 856.5, 7.0, 0], uptime: 380, proto: 1, build: 1 } },
        { address: "127.0.0.1:7777", host: "This PC", dnsName: null, own: true, local: true, pingMs: 0, info: { name: "FurrVI server", desc: "test bots", players: [{ id: 3, name: "bot1", ping: 0 }], max: 32, spawn: null, uptime: 90, proto: 1, build: 1 } },
      ];
      return r(cmd === "mp_browse" ? all : (all.find((e) => e.address.startsWith(String(args?.addr ?? ""))) ?? null));
    }
    case "mp_profile_get":
      return r({ name: "Player", character: "lucia", model: "cs_lucia" });
    case "mp_profile_set":
      return r(args?.profile);
    case "mp_characters":
      return r(["Jason|cs_jason|1", "Lucia|cs_lucia|1", "Mandy|cs_mandy|1", "Abe|cs_abe_gonzales|0", "Alicia|cs_alicia|0", "Big Mike|cs_big_mike|0", "Bianca|cs_bianca_celestino|0", "Cal|cs_cal|0", "Vicki|cs_vicki|0"].map((x) => {
        const [name, model, story] = x.split("|");
        return { slug: name.toLowerCase().replace(/[^a-z0-9]+/g, "_"), name, model, story: story === "1", portrait: false };
      }));
    case "mp_portrait":
      return r(null);
    case "mp_host_get":
      return r({ name: "Vice Beach Cruise", desc: "Chill driving, meet at the pier", maxPlayers: 8, spawn: [-1376.3, 439.4, 2.4, 0], spawnLabel: "Caribbean Cuisine" });
    case "mp_host_set":
      return r(args?.settings);
    case "mp_set_server":
      return r(String(args?.addr ?? ""));
    case "mp_reach":
      return r(true);
    case "mp_install":
      return r("installed");
    case "mp_autoconnect":
    case "mp_start":
    case "mp_stop":
    case "mp_open_logs":
      return r(undefined);
    case "mp_firewall":
      return r(true);
    default:
      throw new Error(`Preview mode: "${cmd}" only works inside the FurrVI app.`);
  }
}

// ---- MID / HIGH builds (preview: MID not downloaded, HIGH installed; a download takes ~6 s) ----
const PREVIEW_TIERS: Record<Tier, { installed: boolean; version: string | null; started: number | null }> = {
  mid: { installed: false, version: null, started: null },
  high: { installed: true, version: "v1.0.0", started: null },
};
function previewTierBuilds() {
  const now = Date.now();
  return (["mid", "high"] as Tier[]).map((tier) => {
    const t = PREVIEW_TIERS[tier];
    let job = null as null | { step: string; message: string; received: number; total: number; tag: string | null };
    if (t.started) {
      const total = 734003200;
      const p = Math.min(1, (now - t.started) / 6000);
      if (p >= 1) {
        t.installed = true;
        t.version = "v1.1.0";
        t.started = null;
        job = { step: "done", message: "Installed v1.1.0.", received: total, total, tag: "v1.1.0" };
      } else {
        job = { step: p < 0.85 ? "downloading" : "extracting", message: p < 0.85 ? "Downloading furrVI-" + tier + ".zip (v1.1.0)…" : "Unpacking…", received: Math.round(total * Math.min(1, p / 0.85)), total, tag: "v1.1.0" };
      }
    }
    return {
      tier,
      source: t.installed ? "downloaded" : "none",
      installed: t.installed,
      dir: "C:\\Games\\FurrVI-builds\\" + tier,
      version: t.version,
      repo: "furrVIco/furrVI-" + tier,
      repoUrl: "https://github.com/furrVIco/furrVI-" + tier,
      buildsDir: "C:\\Games\\FurrVI-builds",
      job,
    };
  });
}
function previewTierInstall(tier: Tier) {
  PREVIEW_TIERS[tier].started = Date.now();
  return previewTierBuilds().find((b) => b.tier === tier);
}
function previewTierDelete(tier: Tier) {
  PREVIEW_TIERS[tier] = { installed: false, version: null, started: null };
  return previewTierBuilds().find((b) => b.tier === tier);
}
