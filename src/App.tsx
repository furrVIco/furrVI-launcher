import { Fragment, useEffect, useState, type ReactNode } from "react";
import { rememberTheme, rememberedTheme } from "@/lib/themes";
import { isLang, LANGS, language, rememberedLanguage, setLanguage, type Lang } from "@/lib/i18n";
import { AnimatePresence, motion, MotionConfig, useReducedMotion } from "framer-motion";
import { useApp } from "@/stores/app";
import { usePolling } from "@/hooks";
import { fitWindowToScreen, isTauri, setWindowShadow } from "@/services/api";
import { TitleBar } from "@/components/layout/TitleBar";
import { Sidebar } from "@/components/layout/Sidebar";
import { AppBackdrop } from "@/components/layout/AppBackdrop";
import { Toaster } from "@/components/ui/toaster";
import { TooltipProvider } from "@/components/ui/controls";
import { LaunchOverlay } from "@/components/launcher/LaunchOverlay";
import { BuildUpdatePrompt } from "@/components/launcher/TierBuilds";
import { StallGuard } from "@/components/launcher/StallGuard";
import { LOADING_BOX } from "@/components/SplashScreen";
import { Splash } from "@/pages/Splash";
import { Onboarding } from "@/pages/Onboarding";
import { Home } from "@/pages/Home";
import { Graphics } from "@/pages/Graphics";
import { Hardware } from "@/pages/Hardware";
import { ModMenu } from "@/pages/ModMenu";
import { Marketplace } from "@/pages/Marketplace";
import { Saves } from "@/pages/Saves";
import { Tools } from "@/pages/Tools";
import { Runs } from "@/pages/Runs";
import { Settings } from "@/pages/Settings";
import { Multiplayer } from "@/pages/Multiplayer";
import { MultiplayerPreview } from "@/pages/MultiplayerPreview";
import { Auth } from "@/pages/Auth";
import { useAuth } from "@/stores/auth";
import { GuestLocked } from "@/components/layout/GuestLocked";
import { cn } from "@/lib/cn";
import { DEMO } from "@/lib/demo";

import { tr } from "@/lib/i18n";
const PAGES = { home: Home, graphics: Graphics, hardware: Hardware, keybinds: Graphics, modmenu: ModMenu, marketplace: Marketplace, saves: Saves, tools: Tools, runs: Runs, multiplayer: Multiplayer, settings: Settings };
// Multiplayer: the squad page, with the server browser one click away (MultiplayerPreview)
PAGES.multiplayer = MultiplayerPreview;

/** Soft rise — between onboarding and the app, one slides in as the other drifts out. */
const phaseEase = [0.22, 1, 0.36, 1] as const;
/** The loading box growing into the window: an ease-out over a little over half a second. */
const GROW_S = 0.65;
const growEase = [0.33, 1, 0.68, 1] as const;

/** How a phase comes in: out of the loading box, rising (onboarding ⇄ app), or already there (the website's preview). */
type Enter = "grow" | "rise" | "none";

export default function App() {
  const phase = useApp((s) => s.phase);
  const screen = useApp((s) => s.screen);
  const savedTheme = useApp((s) => s.config?.app.theme);
  // the language: the saved choice, or the last one used (the settings may not be loaded yet). It is applied
  // before anything below draws, and the content is re-drawn (keyed) when it changes.
  const savedLang = useApp((s) => s.config?.app.language);
  const lang: Lang = isLang(savedLang) ? savedLang : rememberedLanguage();
  if (language() !== lang) setLanguage(lang);
  const rtl = !!LANGS.find((l) => l.id === lang)?.rtl;
  const theme = savedTheme ?? rememberedTheme();
  const reduceMotion = useApp((s) => s.config?.app.reduceMotion ?? false);
  const refreshRuntime = useApp((s) => s.refreshRuntime);
  const systemReduceMotion = useReducedMotion();
  const still = reduceMotion || !!systemReduceMotion;

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    // the glass controls follow a `dark` class (every theme but Arctic Frost is dark)
    document.documentElement.classList.toggle("dark", theme !== "frost");
    document.documentElement.dataset.reduceMotion = String(reduceMotion);
    if (savedTheme) rememberTheme(savedTheme);
  }, [theme, savedTheme, reduceMotion]);

  // the window fits the screen it opens on, before the loading box grows into it
  useEffect(() => void fitWindowToScreen(), []);

  // The phase the window came from, kept until the next change: the first phase after the splash grows out of its box.
  const [last, setLast] = useState({ phase, from: phase });
  if (last.phase !== phase) setLast({ phase, from: last.phase });
  const enter: Enter = last.from !== "splash" ? "rise" : DEMO ? "none" : "grow";

  // The Tauri window is see-through (tauri.conf.json "transparent") until the loading box has grown to fill it: only
  // the box paints, and index.css paints the page's background and grain once this says "solid". A browser can't be
  // see-through, so the preview keeps its dark page all along.
  const [filled, setFilled] = useState(false);
  const seeThrough = isTauri && !filled;
  useEffect(() => {
    document.documentElement.dataset.window = seeThrough ? "see-through" : "solid";
    // the window's shadow starts off (tauri.conf.json "shadow": false) and comes on with the filled window
    if (!seeThrough) void setWindowShadow(true);
  }, [seeThrough]);

  // After the splash, the sign-in screen stands in for setup and the app until someone is signed in with the
  // current terms accepted, or continues as a guest (the website's preview has no accounts).
  const authStatus = useAuth((s) => s.status);
  const guest = !DEMO && authStatus === "guest";
  const gated = !DEMO && phase !== "splash" && authStatus !== "in" && !guest;

  // Game process state for the whole app (status pill, PLAY, Tools).
  usePolling(refreshRuntime, 2000, phase === "app" && !gated);

  const Page = PAGES[screen];
  return (
    <MotionConfig reducedMotion={reduceMotion ? "always" : "user"}>
      <TooltipProvider>
        <div className={cn("relative h-full overflow-hidden", !seeThrough && "bg-base")}>
          <AnimatePresence mode="sync" initial={false}>
            {phase === "splash" && (
              <motion.div
                key="splash"
                className="absolute inset-0 z-30"
                initial={false}
                // the box's content gives way while the next phase grows out of it; the website's preview just fades
                exit={still || DEMO ? { opacity: 0, transition: { duration: 0.2 } } : { opacity: 0, scale: 1.1, transition: { duration: 0.2, ease: "easeOut" } }}
              >
                <Splash />
              </motion.div>
            )}

            {gated && (
              <PhaseLayer key="auth" enter={enter} still={still} rise={56} fall={24} duration={0.65} className="z-20" onFilled={() => setFilled(true)}>
                <Fragment key={lang}>
                  <Auth />
                </Fragment>
              </PhaseLayer>
            )}

            {phase === "onboarding" && !gated && (
              <PhaseLayer key="onboarding" enter={enter} still={still} rise={56} fall={24} duration={0.65} className="z-20" onFilled={() => setFilled(true)}>
                <Onboarding key={lang} />
              </PhaseLayer>
            )}

            {phase === "app" && !gated && (
              <PhaseLayer
                key="app"
                enter={enter}
                still={still}
                rise={40}
                fall={16}
                duration={0.55}
                className="z-10"
                // the window's frame (rail, title bar) keeps its places in right-to-left languages; the page flips
                innerClassName="flex [direction:ltr]"
                onFilled={() => setFilled(true)}
              >
                {/* the art under everything: rail, title bar and page are see-through over it */}
                <AppBackdrop hero={screen === "home"} />
                <Fragment key={lang}>
                <Sidebar />
                <div className="relative flex min-w-0 flex-1 flex-col">
                  <TitleBar />
                  <main className="relative min-h-0 flex-1 overflow-y-auto" dir={rtl ? "rtl" : "ltr"}>
                    <AnimatePresence mode="wait">
                      <motion.div
                        key={screen}
                        initial={{ opacity: 0, y: 8 }}
                        animate={{ opacity: 1, y: 0 }}
                        exit={{ opacity: 0, y: -6 }}
                        transition={{ duration: 0.18 }}
                        // every page spreads across the window, with side margins that grow with it (the title bar uses
                        // the same, so the edges line up)
                        className={
                          screen === "home"
                            ? "flex min-h-full flex-col px-[clamp(24px,2.8vw,56px)] pb-8"
                            : "flex min-h-full w-full flex-col px-[clamp(24px,2.8vw,56px)] pb-8 pt-2"
                        }
                      >
                        {guest && screen === "marketplace" ? <GuestLocked feature="marketplace" /> : guest && screen === "multiplayer" ? <GuestLocked feature="multiplayer" /> : <Page />}
                      </motion.div>
                    </AnimatePresence>
                  </main>
                </div>
                {/* full-window overlays read in the language's direction */}
                <div dir={rtl ? "rtl" : "ltr"} className="contents">
                  <LaunchOverlay />
                  <BuildUpdatePrompt />
                  <StallGuard />
                </div>
                </Fragment>
              </PhaseLayer>
            )}
          </AnimatePresence>
          <Toaster />
        </div>
      </TooltipProvider>
    </MotionConfig>
  );
}

/**
 * The growing clip: the loading box's rectangle (SplashScreen centres it in the window) opening to the whole window.
 * Its edges and its corner radius are separate variables, so the corners can stay round until the end.
 */
const GROW_CLIP = "inset(var(--grow-y) var(--grow-x) round var(--grow-r))";
function boxInsets() {
  const y = Math.max(0, (window.innerHeight - LOADING_BOX.height) / 2);
  const x = Math.max(0, (window.innerWidth - LOADING_BOX.width) / 2);
  return { "--grow-y": `${y}px`, "--grow-x": `${x}px`, "--grow-r": `${LOADING_BOX.radius}px` };
}
const OPEN = { "--grow-y": "0px", "--grow-x": "0px", "--grow-r": "0px" };

/**
 * One phase of the window under the app's AnimatePresence.
 * - Out of the loading box ("grow") it is one motion: a clip that starts on the box's rectangle and opens to the full
 *   window, painted in the launcher's base colour, while the phase's own content fades in as it fills. With reduced
 *   motion (the app's setting or the system's) it fades in quickly instead.
 * - Between onboarding and the app it rises and fades as before; the website's preview opens on it as is.
 */
function PhaseLayer({
  enter,
  still,
  rise,
  fall,
  duration,
  className,
  innerClassName,
  onFilled,
  children,
}: {
  enter: Enter;
  still: boolean;
  /** how far it rises when it comes in from the other phase, and drifts up when it leaves (px) */
  rise: number;
  fall: number;
  duration: number;
  className?: string;
  innerClassName?: string;
  /** it has filled the window, after coming out of the loading box */
  onFilled: () => void;
  children: ReactNode;
}) {
  const [mode] = useState(enter); // how this layer came in, fixed for its life
  const grow = mode === "grow" && !still;
  const fade = mode === "grow" && still;

  return (
    <motion.div
      className={cn("absolute inset-0", grow && "bg-base", className)}
      style={grow ? { clipPath: GROW_CLIP } : undefined}
      initial={mode === "none" ? false : grow ? boxInsets() : fade ? { opacity: 0 } : { opacity: 0, y: rise }}
      animate={grow ? { ...OPEN, transitionEnd: { clipPath: "none" } } : { opacity: 1, y: 0 }}
      transition={
        grow
          ? { duration: GROW_S, ease: growEase, "--grow-r": { duration: GROW_S, ease: [0.7, 0, 0.84, 0] } }
          : { duration: fade ? 0.2 : duration, ease: phaseEase }
      }
      exit={{ opacity: 0, y: -fall, transition: { duration, ease: phaseEase } }}
      onAnimationComplete={mode === "grow" ? onFilled : undefined}
    >
      <motion.div
        className={cn("relative h-full", innerClassName)}
        initial={grow ? { opacity: 0, scale: 0.95 } : false}
        animate={{ opacity: 1, scale: 1 }}
        transition={{ opacity: { duration: 0.42, delay: 0.12, ease: "easeOut" }, scale: { duration: GROW_S, ease: growEase } }}
      >
        {tr(children)}
      </motion.div>
    </motion.div>
  );
}
