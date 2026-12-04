// Darner's F1 menu rows (crates/darner-gpu/src/host/menu.rs ITEMS, generated 2026-12-03): what the Darner card's
// Options can set in darner-settings.txt. An empty value is Darner's own "unset" for that row.
export interface DarnerItem { key: string; label: string; values: [string, string][] }

export const DARNER_ITEMS: DarnerItem[] = [
  {
    "key": "DARNER_MENU_PRESET",
    "label": "Presets",
    "values": [
      [
        "custom",
        "Custom"
      ],
      [
        "ultra",
        "Ultra Performance"
      ],
      [
        "low",
        "Low"
      ],
      [
        "medium",
        "Medium"
      ],
      [
        "high",
        "High"
      ],
      [
        "veryhigh",
        "Very High"
      ],
      [
        "max",
        "Max (Highest Quality)"
      ]
    ]
  },
  {
    "key": "DARNER_MENU_RES",
    "label": "Resolution (Series X)",
    "values": [
      [
        "1440",
        "2560X1440"
      ],
      [
        "1080to1440",
        "1920X1080 To 2560X1440"
      ],
      [
        "4k",
        "3840X2160"
      ]
    ]
  },
  {
    "key": "DARNER_MENU_S_RES",
    "label": "Resolution (Series S)",
    "values": [
      [
        "720",
        "1280X720 (The Game)"
      ],
      [
        "626",
        "1113X626"
      ],
      [
        "540",
        "960X540"
      ],
      [
        "360",
        "640X360 (Arms Flicker)"
      ]
    ]
  },
  {
    "key": "DARNER_MENU_CONSOLE",
    "label": "Console",
    "values": [
      [
        "series-x",
        "Series X"
      ],
      [
        "series-s",
        "Series S (Faster)"
      ]
    ]
  },
  {
    "key": "DARNER_MENU_S_OUT",
    "label": "Picture Size",
    "values": [
      [
        "",
        "1920X1080 (The Game)"
      ],
      [
        "1440",
        "2560X1440"
      ],
      [
        "4k",
        "3840X2160"
      ]
    ]
  },
  {
    "key": "DARNER_ADVISOR",
    "label": "What Limits Fps (F2)",
    "values": [
      [
        "0",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_MENU_DLSS",
    "label": "DLSS",
    "values": [
      [
        "quality",
        "Quality"
      ],
      [
        "balanced",
        "Balanced"
      ],
      [
        "performance",
        "Performance"
      ],
      [
        "ultraperformance",
        "Ultra Performance"
      ],
      [
        "dlaa",
        "Dlaa (Native)"
      ],
      [
        "off",
        "Off"
      ]
    ]
  },
  {
    "key": "DARNER_MENU_FRAMEGEN",
    "label": "Frame Generation",
    "values": [
      [
        "0",
        "Off"
      ],
      [
        "2",
        "2X"
      ],
      [
        "3",
        "3X"
      ],
      [
        "4",
        "4X"
      ],
      [
        "5",
        "5X"
      ],
      [
        "6",
        "6X (Most)"
      ]
    ]
  },
  {
    "key": "DARNER_MENU_FG_TYPE",
    "label": "Frame Gen Type",
    "values": [
      [
        "auto",
        "Auto"
      ],
      [
        "dlss",
        "Dlss"
      ],
      [
        "fsr",
        "Fsr 3 (Older Cards)"
      ],
      [
        "fsr4",
        "Fsr 4 (Experimental)"
      ]
    ]
  },
  {
    "key": "DARNER_MOVIE_GATE",
    "label": "Frame Gen Paused In Movies",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_MFG_UNLOCKER",
    "label": "Mfg Unlocker (Mod, Rtx 20/30)",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_FORCE_MFG_RTX40",
    "label": "Force 3X On Rtx 40 (Mod)",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_MENU_FPS",
    "label": "Frame rate cap",
    "values": [
      [
        "1000",
        "None"
      ],
      [
        "120",
        "120"
      ],
      [
        "60",
        "60"
      ],
      [
        "30",
        "30 (The Game)"
      ]
    ]
  },
  {
    "key": "DARNER_FPS_LINE",
    "label": "Fps At The Top",
    "values": [
      [
        "1",
        "On"
      ],
      [
        "0",
        "Off"
      ]
    ]
  },
  {
    "key": "DARNER_HUD_SIDE",
    "label": "Fps And Stats Position",
    "values": [
      [
        "left",
        "Top Left"
      ],
      [
        "right",
        "Top Right"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL",
    "label": "Stats Panel (F3)",
    "values": [
      [
        "0",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL_SEE",
    "label": "See-Through",
    "values": [
      [
        "",
        "Off (Solid)"
      ],
      [
        "25",
        "25%"
      ],
      [
        "50",
        "50%"
      ],
      [
        "75",
        "75%"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL_FPS",
    "label": "Fps And Frame Time",
    "values": [
      [
        "",
        "Shown"
      ],
      [
        "0",
        "Hidden"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL_GAME",
    "label": "Console And Build",
    "values": [
      [
        "",
        "Shown"
      ],
      [
        "0",
        "Hidden"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL_PICTURE",
    "label": "Resolution, Dlss, Rays",
    "values": [
      [
        "",
        "Shown"
      ],
      [
        "0",
        "Hidden"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL_GPU",
    "label": "Gpu Time And Draws",
    "values": [
      [
        "",
        "Shown"
      ],
      [
        "0",
        "Hidden"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL_MEMORY",
    "label": "Game Ram And Vram",
    "values": [
      [
        "",
        "Shown"
      ],
      [
        "0",
        "Hidden"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL_CPU",
    "label": "Cpu Use And Free Ram",
    "values": [
      [
        "",
        "Shown"
      ],
      [
        "0",
        "Hidden"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL_SPECS",
    "label": "Pc Specs (Cpu, Ram, Gpu)",
    "values": [
      [
        "",
        "Shown"
      ],
      [
        "0",
        "Hidden"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL_GRAPHS",
    "label": "Graphs",
    "values": [
      [
        "",
        "Shown"
      ],
      [
        "0",
        "Hidden"
      ]
    ]
  },
  {
    "key": "DARNER_PANEL_COST",
    "label": "What The Panel Costs",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_FULLSCREEN",
    "label": "Fullscreen (No Border)",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_HDR",
    "label": "Hdr (Turn On Windows Hdr)",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_CONTROLS",
    "label": "Controls",
    "values": [
      [
        "",
        "Auto"
      ],
      [
        "keyboard",
        "Keyboard"
      ],
      [
        "gamepad",
        "Gamepad"
      ],
      [
        "dualsense",
        "Dualsense (Native)"
      ]
    ]
  },
  {
    "key": "DARNER_MOUSE_CAPTURE",
    "label": "Mouse Capture",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_MNK",
    "label": "Mouse And Keyboard",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_VEHICLE_AUTO_CENTER",
    "label": "Vehicle Auto-Center",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_KEY_STICK_MENU",
    "label": "Map Key Speed",
    "values": [
      [
        "0.25",
        "0.25"
      ],
      [
        "0.4",
        "0.4"
      ],
      [
        "",
        "0.5 (Default)"
      ],
      [
        "0.75",
        "0.75"
      ],
      [
        "1",
        "1 (Full)"
      ]
    ]
  },
  {
    "key": "DARNER_IME_ENGLISH",
    "label": "English Keyboard",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_ADAPTER",
    "label": "GPU (adapter name)",
    "values": [
      [
        "",
        "Auto"
      ]
    ]
  },
  {
    "key": "DARNER_DLSS_PRESET",
    "label": "DLSS model",
    "values": [
      [
        "",
        "Default"
      ],
      [
        "auto",
        "Auto (By Mode)"
      ],
      [
        "k",
        "K"
      ],
      [
        "j",
        "J"
      ],
      [
        "m",
        "M"
      ],
      [
        "l",
        "L"
      ]
    ]
  },
  {
    "key": "DARNER_AMBIENT",
    "label": "Light Estimate",
    "values": [
      [
        "0.8",
        "0.8"
      ],
      [
        "1",
        "1"
      ],
      [
        "0.5",
        "0.5"
      ],
      [
        "",
        "Off"
      ]
    ]
  },
  {
    "key": "DARNER_SHADOW_LIFT",
    "label": "Gray Shadow Lift",
    "values": [
      [
        "0",
        "0% (Off)"
      ],
      [
        "0.03",
        "10%"
      ],
      [
        "0.06",
        "20%"
      ],
      [
        "0.09",
        "30%"
      ],
      [
        "0.12",
        "40%"
      ],
      [
        "0.15",
        "50%"
      ],
      [
        "0.18",
        "60%"
      ],
      [
        "0.21",
        "70%"
      ],
      [
        "0.24",
        "80%"
      ],
      [
        "0.27",
        "90%"
      ],
      [
        "0.3",
        "100% (Max)"
      ]
    ]
  },
  {
    "key": "DARNER_PROBE_NEUTRAL",
    "label": "Neutral Probe Light",
    "values": [
      [
        "0.3",
        "On"
      ],
      [
        "0",
        "Off"
      ]
    ]
  },
  {
    "key": "DARNER_AMBIENT_SPECULAR",
    "label": "Reflection Estimate",
    "values": [
      [
        "1",
        "On"
      ],
      [
        "",
        "Off"
      ]
    ]
  },
  {
    "key": "DARNER_AMBIENT_AIR",
    "label": "Fog Cap",
    "values": [
      [
        "0.5",
        "0.5"
      ],
      [
        "0.6",
        "0.6"
      ],
      [
        "0.75",
        "0.75"
      ],
      [
        "1",
        "1"
      ],
      [
        "1.5",
        "1.5"
      ],
      [
        "2",
        "2"
      ],
      [
        "",
        "None"
      ]
    ]
  },
  {
    "key": "DARNER_MENU_RT",
    "label": "Ray Tracing",
    "values": [
      [
        "off",
        "Off"
      ],
      [
        "software",
        "Software"
      ],
      [
        "hardware",
        "Hardware"
      ]
    ]
  },
  {
    "key": "DARNER_WATER_LIGHT",
    "label": "Water Light",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_LEAVE_OUT",
    "label": "Face Relocation And Heat Haze",
    "values": [
      [
        "02384a60fda6f2d0,731a39171b568298",
        "Left Out"
      ],
      [
        "",
        "Run (Slower, Smears)"
      ]
    ]
  },
  {
    "key": "DARNER_EARLY_DEPTH",
    "label": "Early Depth Test",
    "values": [
      [
        "1",
        "On"
      ],
      [
        "",
        "Off"
      ]
    ]
  },
  {
    "key": "DARNER_WC_NO_BACK",
    "label": "Skip Big Copy-Backs",
    "values": [
      [
        "1",
        "On"
      ],
      [
        "",
        "Off"
      ]
    ]
  },
  {
    "key": "DARNER_INPLACE_VIEW",
    "label": "Card Reads Game Memory",
    "values": [
      [
        "",
        "Off (Copies)"
      ],
      [
        "1",
        "Part"
      ],
      [
        "2",
        "Part And Buffers"
      ]
    ]
  },
  {
    "key": "DARNER_VRAM_BUDGET_MB",
    "label": "Video Memory Limit",
    "values": [
      [
        "",
        "Auto"
      ],
      [
        "4096",
        "4 Gb"
      ],
      [
        "6144",
        "6 Gb"
      ],
      [
        "8192",
        "8 Gb"
      ],
      [
        "10240",
        "10 Gb"
      ],
      [
        "12288",
        "12 Gb"
      ]
    ]
  },
  {
    "key": "DARNER_SOFT_VIEWS",
    "label": "Soft Views (No Cut Freezes)",
    "values": [
      [
        "copies",
        "On"
      ],
      [
        "",
        "Off"
      ]
    ]
  },
  {
    "key": "DARNER_TEXTURE_NO_WAIT",
    "label": "Texture No Wait",
    "values": [
      [
        "1",
        "On"
      ],
      [
        "",
        "Off"
      ]
    ]
  },
  {
    "key": "DARNER_TEXTURE_QUALITY",
    "label": "Texture Quality",
    "values": [
      [
        "",
        "Full"
      ],
      [
        "high",
        "High (Less Video Memory)"
      ],
      [
        "medium",
        "Medium (Less Video Memory)"
      ],
      [
        "half",
        "Half (Less Still)"
      ],
      [
        "low",
        "Low (Quarter Size, Least)"
      ]
    ]
  },
  {
    "key": "DARNER_PAINTED_EVERY",
    "label": "Repainted Textures",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "Every Frame"
      ],
      [
        "4",
        "Every 4 Frames"
      ]
    ]
  },
  {
    "key": "DARNER_RELAY",
    "label": "Relay (Speed, Triangles)",
    "values": [
      [
        "2",
        "2"
      ],
      [
        "1",
        "1"
      ],
      [
        "0",
        "0 Off"
      ]
    ]
  },
  {
    "key": "DARNER_CARD_STEPS",
    "label": "Card Steps",
    "values": [
      [
        "2",
        "2"
      ],
      [
        "1",
        "1"
      ],
      [
        "0",
        "0 Off"
      ]
    ]
  },
  {
    "key": "DARNER_PLACED_FILLS",
    "label": "Constants After Placed Copies",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_NARROW_BARRIERS",
    "label": "Narrow Gpu Barriers",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_INDIRECT_BATCH",
    "label": "Indirect Batch",
    "values": [
      [
        "2",
        "2"
      ],
      [
        "1",
        "1"
      ],
      [
        "0",
        "0 Off"
      ]
    ]
  },
  {
    "key": "DARNER_CARD_BUFFERS_MIN_KB",
    "label": "Card Compares From (Kb)",
    "values": [
      [
        "64",
        "64"
      ],
      [
        "1024",
        "1024"
      ]
    ]
  },
  {
    "key": "DARNER_PORT_CONSTANTS",
    "label": "Constants Heap In Place",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  },
  {
    "key": "DARNER_THIN",
    "label": "Thin Lists",
    "values": [
      [
        "1",
        "On"
      ],
      [
        "",
        "Off"
      ]
    ]
  },
  {
    "key": "DARNER_JOIN_PARTS",
    "label": "Join Parts",
    "values": [
      [
        "8",
        "8"
      ],
      [
        "",
        "1 (Off)"
      ]
    ]
  },
  {
    "key": "DARNER_ASYNC_SUBMIT",
    "label": "Async Submit (Frame Gen Without Thin)",
    "values": [
      [
        "",
        "Off"
      ],
      [
        "1",
        "On"
      ]
    ]
  }
];
