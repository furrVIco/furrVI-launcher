// The Keybinds tab: MID's and HIGH's keyboard controls, and the player's own keys for them.
//
// The builds have the controls compiled in (src-tauri/src/keybinds.rs lists them); FurrVI does not change the
// builds. While a MID or HIGH window is in front, the launcher swaps each key the player chose for the game's
// key, so the game sees what it always saw.
import { useEffect, useState } from "react";
import { Keyboard, Mouse, RotateCcw, X } from "lucide-react";
import type { SettingApplication, Tier } from "@/types/api";
import { useApp } from "@/stores/app";
import { useLaunchPlan } from "@/hooks";
import { Panel, PanelTitle } from "@/components/ui/primitives";
import { SettingRow } from "@/components/settings/SettingRow";
import { Slider, Switch } from "@/components/ui/controls";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

interface Action {
  id: string;
  /** the build's key (virtual-key code) */
  key: number;
  label: string;
  /** the controller input it stands for */
  pad: string;
  /** only on HIGH (MID leaves Arrow Up out: it opens the phone) */
  highOnly?: boolean;
}

const GROUPS: { title: string; actions: Action[] }[] = [
  {
    title: "Movement",
    actions: [
      { id: "moveUp", key: 0x57, label: "Move forward", pad: "Left stick" },
      { id: "moveDown", key: 0x53, label: "Move back", pad: "Left stick" },
      { id: "moveLeft", key: 0x41, label: "Move left", pad: "Left stick" },
      { id: "moveRight", key: 0x44, label: "Move right", pad: "Left stick" },
    ],
  },
  {
    title: "Camera",
    actions: [
      { id: "lookUp", key: 0x49, label: "Look up", pad: "Right stick" },
      { id: "lookDown", key: 0x4b, label: "Look down", pad: "Right stick" },
      { id: "lookLeft", key: 0x4a, label: "Look left", pad: "Right stick" },
      { id: "lookRight", key: 0x4c, label: "Look right", pad: "Right stick" },
    ],
  },
  {
    title: "Actions",
    actions: [
      { id: "a", key: 0x0d, label: "Jump", pad: "A" },
      { id: "b", key: 0x08, label: "Crouch", pad: "B" },
      { id: "x", key: 0x58, label: "X button", pad: "X" },
      { id: "y", key: 0x59, label: "Enter or leave a vehicle", pad: "Y" },
      { id: "lt", key: 0x5a, label: "Left trigger (aim)", pad: "LT" },
      { id: "rt", key: 0x43, label: "Right trigger (shoot, drive)", pad: "RT" },
      { id: "lb", key: 0x51, label: "Left bumper", pad: "LB" },
      { id: "rb", key: 0x45, label: "Right bumper", pad: "RB" },
      { id: "ls", key: 0x46, label: "Left stick click", pad: "LS" },
      { id: "rs", key: 0x48, label: "Right stick click", pad: "RS" },
    ],
  },
  {
    title: "Menus",
    actions: [
      { id: "menu", key: 0x1b, label: "Pause menu", pad: "Menu" },
      { id: "view", key: 0x09, label: "Map", pad: "View" },
      { id: "dpadUp", key: 0x26, label: "D-pad up", pad: "D-pad", highOnly: true },
      { id: "dpadDown", key: 0x28, label: "D-pad down", pad: "D-pad" },
      { id: "dpadLeft", key: 0x25, label: "D-pad left", pad: "D-pad" },
      { id: "dpadRight", key: 0x27, label: "D-pad right", pad: "D-pad" },
    ],
  },
];

const NAMED: Record<number, string> = {
  0x01: "Left click", 0x02: "Right click", 0x04: "Middle click", 0x05: "Mouse 4", 0x06: "Mouse 5",
  0x08: "Backspace", 0x09: "Tab", 0x0d: "Enter", 0x10: "Shift", 0x11: "Ctrl", 0x12: "Alt", 0x13: "Pause", 0x14: "Caps Lock", 0x1b: "Esc", 0x20: "Space",
  0x21: "Page Up", 0x22: "Page Down", 0x23: "End", 0x24: "Home", 0x25: "←", 0x26: "↑", 0x27: "→", 0x28: "↓", 0x2d: "Insert", 0x2e: "Delete",
  0xba: ";", 0xbb: "=", 0xbc: ",", 0xbd: "-", 0xbe: ".", 0xbf: "/", 0xc0: "`", 0xdb: "[", 0xdc: "\\", 0xdd: "]", 0xde: "'", 0x6a: "Num *", 0x6b: "Num +", 0x6d: "Num -", 0x6e: "Num .", 0x6f: "Num /",
};
export function keyName(vk: number): string {
  if ((vk >= 0x30 && vk <= 0x39) || (vk >= 0x41 && vk <= 0x5a)) return String.fromCharCode(vk);
  if (vk >= 0x60 && vk <= 0x69) return `Num ${vk - 0x60}`;
  if (vk >= 0x70 && vk <= 0x87) return `F${vk - 0x6f}`;
  return NAMED[vk] ?? `0x${vk.toString(16).toUpperCase()}`;
}

/** A browser key event as a Windows virtual-key code (by the physical key, so layouts don't matter). */
function vkFromCode(code: string): number | null {
  let m = /^Key([A-Z])$/.exec(code);
  if (m) return m[1].charCodeAt(0);
  m = /^Digit(\d)$/.exec(code);
  if (m) return 0x30 + +m[1];
  m = /^Numpad(\d)$/.exec(code);
  if (m) return 0x60 + +m[1];
  m = /^F(\d{1,2})$/.exec(code);
  if (m && +m[1] >= 1 && +m[1] <= 24) return 0x6f + +m[1];
  const map: Record<string, number> = {
    Backspace: 0x08, Tab: 0x09, Enter: 0x0d, NumpadEnter: 0x0d, ShiftLeft: 0x10, ShiftRight: 0x10, ControlLeft: 0x11, ControlRight: 0x11, AltLeft: 0x12, AltRight: 0x12,
    Pause: 0x13, CapsLock: 0x14, Escape: 0x1b, Space: 0x20, PageUp: 0x21, PageDown: 0x22, End: 0x23, Home: 0x24, ArrowLeft: 0x25, ArrowUp: 0x26, ArrowRight: 0x27, ArrowDown: 0x28,
    Insert: 0x2d, Delete: 0x2e, Semicolon: 0xba, Equal: 0xbb, Comma: 0xbc, Minus: 0xbd, Period: 0xbe, Slash: 0xbf, Backquote: 0xc0, BracketLeft: 0xdb, Backslash: 0xdc, BracketRight: 0xdd, Quote: 0xde,
    NumpadMultiply: 0x6a, NumpadAdd: 0x6b, NumpadSubtract: 0x6d, NumpadDecimal: 0x6e, NumpadDivide: 0x6f,
  };
  return map[code] ?? null;
}

/** A mouse button (MouseEvent.button) as its virtual-key code: left, right, middle, back (4), forward (5). */
function vkFromMouse(button: number): number | null {
  return ({ 0: 0x01, 2: 0x02, 1: 0x04, 3: 0x05, 4: 0x06 } as Record<number, number>)[button] ?? null;
}

/** One empty object, so the store selector returns the same value when nothing is bound (a new {} each read loops React). */
const NO_BINDS: Record<string, number> = {};

/** For a tier whose launcher has no mouse-look parameter: say so instead of looking switched on. */
function notPassed(tier: Tier): SettingApplication {
  return {
    key: "mouseLook",
    label: tr("Mouse look"),
    requested: "",
    effective: "(not passed)",
    status: "no-effect",
    via: null,
    matches: false,
    note: tr("The {0} launcher has no mouse-look parameter, so this switch does nothing there. HIGH takes it as -MouseLook; custom builds have their own mouse settings behind the gear.", tier === "mid" ? "MID" : "HIGH"),
  };
}

/** Mouse look (camera on the mouse) and its sensitivity: passed to the build as -MouseLook -MouseSensitivity. */
function MouseLookPanel({ tier }: { tier: Tier }) {
  const graphics = useApp((s) => s.config!.graphics[tier]);
  const update = useApp((s) => s.update);
  const { plan } = useLaunchPlan(tier);
  const app = plan?.settings.find((s) => s.key === "mouseLook") ?? notPassed(tier);
  return (
    <Panel>
      <PanelTitle icon={<Mouse className="h-4 w-4" />} title={tr("Mouse")} hint={tr("Camera on the mouse, and mouse buttons as keys")} />
      <SettingRow
        icon={<Mouse />}
        title={tr("Mouse look")}
        tip="Captures the mouse for camera look. Off by default."
        app={app}
        control={<Switch label={tr("Mouse look")} checked={graphics.mouseLook} onChange={(v) => update((c) => void (c.graphics[tier].mouseLook = v))} />}
      />
      {graphics.mouseLook && (
        <SettingRow
          title={tr("Sensitivity")}
          app={app}
          control={
            <div className="w-[230px]">
              <Slider label={tr("Mouse sensitivity")} min={0.1} max={2} step={0.1} value={graphics.mouseSensitivity} onChange={(v) => update((c) => void (c.graphics[tier].mouseSensitivity = Math.round(v * 10) / 10))} format={(v) => v.toFixed(1)} />
            </div>
          }
        />
      )}
      <p className="mt-2 text-xs text-muted">{tr("Mouse buttons work as keys too: click a control below, then click the mouse button you want for it (left, right, middle, back or forward).")}</p>
    </Panel>
  );
}

export function KeybindsSection({ tier }: { tier: Tier }) {
  const binds = useApp((s) => s.config?.keybinds?.[tier] ?? NO_BINDS);
  const update = useApp((s) => s.update);
  const toast = useApp((s) => s.toast);
  const menuKey = useApp((s) => s.trainer?.menuKey ?? "F4");
  // the action waiting for a key
  const [listening, setListening] = useState<string | null>(null);

  const actions = GROUPS.flatMap((g) => g.actions).filter((a) => tier === "high" || !a.highOnly);
  const current = (a: Action) => binds[a.id] ?? a.key;
  const changed = actions.filter((a) => current(a) !== a.key).length;

  const set = (a: Action, vk: number) => {
    // the key already does something else: the two swap, so no key ends up with two jobs
    const other = actions.find((o) => o.id !== a.id && current(o) === vk);
    const was = current(a);
    update((c) => {
      const t = { ...(c.keybinds?.[tier] ?? {}) };
      const put = (x: Action, k: number) => (k === x.key ? delete t[x.id] : (t[x.id] = k));
      put(a, vk);
      if (other) put(other, was);
      c.keybinds = { ...(c.keybinds ?? { mid: {}, high: {} }), [tier]: t };
    });
    if (other) toast({ kind: "ok", title: tr("Swapped with {0}", tr(other.label)), body: tr("{0} is now on {1}.", tr(other.label), keyName(was)) });
  };
  const reset = (a: Action) =>
    update((c) => {
      const t = { ...(c.keybinds?.[tier] ?? {}) };
      delete t[a.id];
      c.keybinds = { ...(c.keybinds ?? { mid: {}, high: {} }), [tier]: t };
    });

  // the next key pressed goes to the action; Esc is a key like any other (the pause menu uses it), so the
  // cancel button stops listening
  useEffect(() => {
    if (!listening) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const vk = vkFromCode(e.code);
      const a = actions.find((x) => x.id === listening);
      setListening(null);
      if (vk == null || !a) {
        toast({ kind: "warn", title: tr("That key can't be used"), body: tr("Pick a letter, number, F-key, arrow or another common key.") });
        return;
      }
      set(a, vk);
    };
    // a mouse button goes to the action too; the click that started listening has already happened
    const onMouse = (e: MouseEvent) => {
      if ((e.target as HTMLElement | null)?.closest?.("[data-keybind-cancel]")) return; // the button's own cancel
      e.preventDefault();
      e.stopPropagation();
      const vk = vkFromMouse(e.button);
      const a = actions.find((x) => x.id === listening);
      setListening(null);
      if (vk != null && a) set(a, vk);
    };
    const noMenu = (e: MouseEvent) => e.preventDefault();
    window.addEventListener("keydown", onKey, { capture: true });
    window.addEventListener("mousedown", onMouse, { capture: true });
    window.addEventListener("contextmenu", noMenu, { capture: true });
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
      window.removeEventListener("mousedown", onMouse, { capture: true });
      window.removeEventListener("contextmenu", noMenu, { capture: true });
    };
  }, [listening]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <div className="@container space-y-[clamp(14px,1.6vh,20px)]">
      <Panel>
        <PanelTitle
          icon={<Keyboard className="h-4 w-4" />}
          title={tr("Keyboard controls")}
          hint={changed ? tr("{0} changed", changed) : tr("The build's own keys")}
        />
        <p className="max-w-[90ch] text-[clamp(12.5px,1.3vh,14px)] leading-relaxed text-muted">
          {tr(
            "These are the keys the {0} build has built in. Click a key to change it. FurrVI swaps your keys for the game's while a {0} window is in front, so the build itself is never changed. The mod menu key ({1}) is set on the Mods page.",
            tier === "high" ? "HIGH" : "MID",
            menuKey,
          )}
        </p>
      </Panel>

      <MouseLookPanel tier={tier} />

      <div className="grid gap-[clamp(14px,1.6vh,20px)] @min-[900px]:grid-cols-2">
        {GROUPS.map((g) => {
          const list = g.actions.filter((a) => tier === "high" || !a.highOnly);
          return (
            <Panel key={g.title}>
              <div className="label-micro mb-2 text-white/55">{tr(g.title)}</div>
              <ul className="divide-y divide-white/[0.06]">
                {list.map((a) => {
                  const k = current(a);
                  const moved = k !== a.key;
                  const on = listening === a.id;
                  return (
                    <li key={a.id} className="flex items-center gap-3 py-2">
                      <span className="min-w-0 flex-1">
                        <span className="block truncate text-[clamp(13px,1.4vh,15px)] font-medium text-strong">{tr(a.label)}</span>
                        <span className="block truncate text-[11.5px] text-muted">
                          {tr(a.pad)}
                          {moved && <> · {tr("game key {0}", keyName(a.key))}</>}
                        </span>
                      </span>
                      {moved && !on && (
                        <button type="button" title={tr("Back to {0}", keyName(a.key))} onClick={() => reset(a)} className="grid size-7 cursor-pointer place-items-center rounded-full text-muted transition-colors hover:bg-white/10 hover:text-white">
                          <RotateCcw className="h-3.5 w-3.5" />
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => setListening(on ? null : a.id)}
                        aria-pressed={on}
                        className={cn(
                          "flex h-9 min-w-[92px] cursor-pointer items-center justify-center gap-1.5 rounded-xl px-3 font-mono text-[13px] font-semibold ring-1 transition-all",
                          on
                            ? "animate-pulse-soft bg-brand/25 text-white ring-brand-hi"
                            : moved
                              ? "bg-brand/15 text-white ring-brand/40 hover:ring-brand-hi"
                              : "bg-white/[0.06] text-strong ring-white/15 hover:bg-white/[0.1] hover:ring-white/35",
                        )}
                      >
                        {on ? (
                          <>
                            <span className="font-sans text-[12px] font-medium">{tr("Press a key or click…")}</span>
                            <X data-keybind-cancel className="h-3.5 w-3.5 opacity-70" aria-label={tr("Cancel")} />
                          </>
                        ) : (
                          keyName(k)
                        )}
                      </button>
                    </li>
                  );
                })}
              </ul>
            </Panel>
          );
        })}
      </div>
    </div>
  );
}

/** Back to the build's own keys for one tier. */
export function resetKeybinds(tier: Tier) {
  useApp.getState().update((c) => void (c.keybinds = { ...(c.keybinds ?? { mid: {}, high: {} }), [tier]: {} }));
}

