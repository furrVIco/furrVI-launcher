// The rail down the left, after the reference: a see-through strip the full height of the window, the FurrVI mark at
// the top, and the navigation centred in the middle of it: Launch on its own disc, then every other page in one glass
// pill (Settings last, under a hairline): Graphics (with Hardware as a tab), Mods, Tools, Saves. The
// expand toggle and the version sit at the foot. The current page is a
// white disc (the website's pill); collapsed, each button names itself in a tooltip.
//
// It expands: the strip slides out to 240px and every circle grows into a pill with its name. The choice is
// remembered. Every button is as wide as its column, so the widths follow the strip as it animates; collapsed, the
// columns are exactly a circle wide. The icons sit in fixed boxes on one centre line (46px from the left edge), so they
// don't move as it opens.
import { useEffect, useState } from "react";
import { api, openExternalUrl } from "@/services/api";
import { Activity, ChevronsLeft, ChevronsRight, Gamepad2, MonitorCog, Play, Save, Settings, Store, Users, Wrench } from "lucide-react";
import { motion } from "framer-motion";
import { useApp, type Screen } from "@/stores/app";
import { Tip } from "@/components/ui/controls";
import { cn } from "@/lib/cn";
import { LogoMark, Wordmark } from "./brand";
import { PlayGlyph } from "@/components/ui/play-glyph";

import { tr } from "@/lib/i18n";
/** `also`: the screens shown as a tab of this page (it stays lit on them) */
type Item = { id: Screen; label: string; icon: typeof Play; also?: Screen[] };

const LAUNCH: Item = { id: "home", label: "Launch", icon: PlayGlyph as unknown as typeof Play };
const PAGES: Item[] = [
  { id: "graphics", label: "Graphics", icon: MonitorCog, also: ["hardware", "keybinds"] },
  { id: "modmenu", label: "Mods", icon: Gamepad2 },
  { id: "marketplace", label: "Marketplace", icon: Store },
  { id: "tools", label: "Tools", icon: Wrench },
  { id: "saves", label: "Saves", icon: Save },
  { id: "runs", label: "Run", icon: Activity },
];
const SETTINGS: Item = { id: "settings", label: "Settings", icon: Settings };
/**
 * Multiplayer: for everyone whose launcher carries it (the plugin and the server come bundled), and where this PC
 * has FurrVI-mp or the game already has the multiplayer plugin.
 */
const MULTIPLAYER: Item = { id: "multiplayer", label: "Multiplayer", icon: Users };

const WIDTH = { collapsed: 92, expanded: 240 };
const KEY = "rail-expanded";

function readExpanded() {
  try {
    return localStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

export function Sidebar() {
  const version = useApp((s) => s.boot?.appVersion);
  const [expanded, setExpanded] = useState(readExpanded);
  const [mpHere, setMpHere] = useState(false);
  const [mpBundled, setMpBundled] = useState(false);
  useEffect(() => {
    api
      .mpStatus()
      .then((s) => (setMpHere(s.available), setMpBundled(!!s.bundled)))
      .catch(() => setMpHere(false));
  }, []);
  const mp = mpHere || mpBundled;
  const pages = mp ? [...PAGES, MULTIPLAYER] : PAGES;
  const toggle = () => {
    const next = !expanded;
    setExpanded(next);
    try {
      localStorage.setItem(KEY, next ? "1" : "0");
    } catch {
      /* not remembered this time */
    }
  };

  return (
    <motion.nav
      aria-label={tr("Main")}
      initial={false}
      animate={{ width: expanded ? WIDTH.expanded : WIDTH.collapsed }}
      transition={{ type: "spring", stiffness: 400, damping: 38 }}
      className="relative z-20 flex shrink-0 flex-col overflow-hidden border-r border-white/[0.06] bg-white/[0.03] px-3 pb-5 backdrop-blur-xl"
    >
      {/* the mark at the top; the wordmark joins it when open */}
      {/* the mark on the rail's centre line (46px from the left edge, like every button under it), level with the window
          buttons in the top-right corner; the wordmark joins it when open */}
      <div data-tauri-drag-region className="drag-region flex h-[80px] shrink-0 items-start gap-3 pl-4 pt-[15px]">
        <LogoMark className="h-9 w-9 shrink-0" />
        <Label shown={expanded}>
          <span className="mt-2 block">
            <Wordmark size="sm" />
          </span>
        </Label>
      </div>

      {/* the navigation, centred in the height that's left */}
      <div className="flex min-h-0 flex-1 flex-col justify-center gap-4 py-4">
        <div className="px-1.5">
          <RailButton item={LAUNCH} expanded={expanded} big />
        </div>

        <ul className="glass flex flex-col gap-2 rounded-[34px] p-2.5">
          {pages.map((item) => (
            <li key={item.id}>
              <RailButton item={item} expanded={expanded} inGroup />
            </li>
          ))}
          <li aria-hidden className="mx-2 h-px bg-white/[0.08]" />
          <li>
            <RailButton item={SETTINGS} expanded={expanded} inGroup />
          </li>
        </ul>
      </div>

      <div className="flex shrink-0 flex-col gap-2 px-2.5">
        <DiscordButton expanded={expanded} />
        <ToggleButton expanded={expanded} onClick={toggle} />
        <span className={cn("text-[11px] tabular-nums tracking-wide text-muted transition-[padding] duration-300", expanded ? "pl-3" : "text-center")}>
          {version && (expanded ? tr("FurrVI v{0}", version) : `v${version}`)}
        </span>
      </div>
    </motion.nav>
  );
}

/** text beside an icon: fades in as the strip opens, and is clipped while it's closed */
function Label({ shown, children }: { shown: boolean; children: React.ReactNode }) {
  return (
    <span
      className={cn(
        "relative min-w-0 overflow-hidden whitespace-nowrap transition-opacity duration-200",
        shown ? "opacity-100 delay-100" : "opacity-0",
      )}
    >
      {tr(children)}
    </span>
  );
}

function RailButton({ item, expanded, big, inGroup }: { item: Item; expanded: boolean; big?: boolean; inGroup?: boolean }) {
  const active = useApp((s) => s.screen === item.id || !!item.also?.includes(s.screen));
  const go = useApp((s) => s.go);
  const Icon = item.icon;
  const button = (
    <button
      type="button"
      onClick={() => go(item.id)}
      aria-current={active ? "page" : undefined}
      className={cn(
        "relative flex w-full shrink-0 cursor-pointer items-center overflow-hidden rounded-full text-[15px] font-medium transition-colors",
        big ? "h-14" : "h-12",
        active ? "text-ink" : "text-soft hover:bg-white/[0.08] hover:text-white",
        // standing alone, an idle button is its own glass circle (or pill); in the group, the group is the glass
        !inGroup && !active && "glass",
      )}
    >
      {active && (
        <motion.span
          layoutId="rail-active"
          className="absolute inset-0 rounded-full bg-white shadow-[0_8px_24px_-10px_rgb(255_255_255/0.5)]"
          transition={{ type: "spring", stiffness: 500, damping: 40 }}
        />
      )}
      {/* collapsed, the icon is centred in its own circle, so a fractional column width (borders at 125/150% display
          scale) can't push it off; open, it sits in its fixed box on the rail's centre line beside the name */}
      <span
        className={cn(
          "grid shrink-0 place-items-center",
          big ? "h-14 w-14" : "h-12 w-12",
          expanded ? "relative" : "absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2",
        )}
      >
        <Icon className={cn(big ? "h-[22px] w-[22px]" : "h-5 w-5", false)} />
      </span>
      <Label shown={expanded}>{tr(item.label)}</Label>
    </button>
  );
  // open, the names are on the buttons; closed, a tooltip gives each one its name
  return expanded ? button : <Tip content={tr(item.label)} side="right">{tr(button)}</Tip>;
}

function ToggleButton({ expanded, onClick }: { expanded: boolean; onClick: () => void }) {
  const Icon = expanded ? ChevronsLeft : ChevronsRight;
  const label = expanded ? tr("Collapse sidebar") : tr("Expand sidebar");
  const button = (
    <button
      type="button"
      onClick={onClick}
      aria-expanded={expanded}
      aria-label={tr(label)}
      className="flex h-10 w-full cursor-pointer items-center overflow-hidden rounded-full text-[13px] text-muted transition-colors hover:bg-white/[0.08] hover:text-white"
    >
      <span className="grid h-10 w-12 shrink-0 place-items-center">
        <Icon className="h-[18px] w-[18px]" />
      </span>
      <Label shown={expanded}>{tr("Collapse")}</Label>
    </button>
  );
  return expanded ? button : <Tip content={tr(label)} side="right">{tr(button)}</Tip>;
}

const DISCORD_URL = "https://discord.gg/furrVI";

function DiscordLogo({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden className={className}>
      <path d="M20.32 4.37A19.8 19.8 0 0 0 15.4 2.85a.07.07 0 0 0-.08.04c-.21.38-.45.87-.61 1.25a18.3 18.3 0 0 0-5.49 0 12.6 12.6 0 0 0-.62-1.25.08.08 0 0 0-.08-.04 19.7 19.7 0 0 0-4.92 1.52.07.07 0 0 0-.03.03C.53 9.05-.32 13.58.1 18.06a.08.08 0 0 0 .03.06 19.9 19.9 0 0 0 5.99 3.03.08.08 0 0 0 .08-.03c.46-.63.87-1.3 1.23-1.99a.08.08 0 0 0-.04-.11 13.1 13.1 0 0 1-1.87-.89.08.08 0 0 1-.01-.13l.37-.29a.07.07 0 0 1 .08-.01c3.93 1.79 8.18 1.79 12.06 0a.07.07 0 0 1 .08.01l.37.29a.08.08 0 0 1-.01.13c-.6.35-1.22.65-1.87.89a.08.08 0 0 0-.04.11c.36.7.77 1.36 1.23 1.99a.08.08 0 0 0 .08.03 19.8 19.8 0 0 0 6-3.03.08.08 0 0 0 .03-.06c.5-5.18-.84-9.67-3.55-13.66a.06.06 0 0 0-.03-.03ZM8.02 15.33c-1.18 0-2.16-1.09-2.16-2.42s.96-2.42 2.16-2.42c1.21 0 2.18 1.1 2.16 2.42 0 1.33-.96 2.42-2.16 2.42Zm7.97 0c-1.18 0-2.16-1.09-2.16-2.42s.96-2.42 2.16-2.42c1.21 0 2.18 1.1 2.16 2.42 0 1.33-.95 2.42-2.16 2.42Z" />
    </svg>
  );
}

/** "Join us on Discord": a blurple pill open, a blurple circle closed; opens the invite in the default browser. */
function DiscordButton({ expanded }: { expanded: boolean }) {
  const button = (
    <button
      type="button"
      onClick={() => void openExternalUrl(DISCORD_URL).catch(() => undefined)}
      aria-label={tr("Join us on Discord")}
      className={cn(
        "group flex h-12 w-full shrink-0 cursor-pointer items-center overflow-hidden rounded-full text-left text-white transition-[background-color,box-shadow,transform] duration-200",
        "bg-[#5865F2]/90 shadow-[0_10px_28px_-12px_rgb(88_101_242/0.9)] ring-1 ring-inset ring-white/15 hover:bg-[#5865F2] hover:shadow-[0_12px_32px_-10px_rgb(88_101_242/1)] active:scale-[0.98]",
      )}
      style={{ outline: "none" }}
    >
      <span className={cn("grid h-12 w-12 shrink-0 place-items-center", !expanded && "mx-auto")}>
        <DiscordLogo className="h-[20px] w-[20px] transition-transform duration-200 group-hover:scale-110" />
      </span>
      {expanded && (
        <span className="min-w-0 pr-4 leading-tight">
          <span className="block truncate text-[13px] font-semibold">{tr("Join us on Discord")}</span>
          <span className="block truncate text-[11px] text-white/70">.gg/furrVI</span>
        </span>
      )}
    </button>
  );
  return expanded ? button : <Tip content={tr("Join us on Discord")} side="right">{button}</Tip>;
}
