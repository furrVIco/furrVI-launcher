import type { GraphicsSettings, Tier } from "@/types/api";

// Same values as GraphicsSettings::mid_default / high_default in src-tauri/src/config.
export const DEFAULT_GRAPHICS: Record<Tier, GraphicsSettings> = {
  mid: {
    resolution: "1080p",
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
  },
  high: {
    resolution: "1080p",
    console: "series-s",
    upscaler: "dlss-quality",
    frameGeneration: false,
    smoothMotion: true,
    rayTracing: false,
    ambientMode: "Estimate",
    ambientFloor: 0.42,
    ambientStrength: 0.8,
    bakeSources: "Upload",
    framesInFlight: 2,
    fsrQuality: 2,
    fsrSharpen: 0.45,
    mouseLook: false,
    mouseSensitivity: 1,
  },
};
