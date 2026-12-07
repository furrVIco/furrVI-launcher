// The art behind the whole window, as in the reference: full-bleed under the rail, the title bar and the page. Each
// page names its own picture (PageHeader, Home) through the store, and a change crossfades. A page's own picture
// lives at public/assets/pages/<page>.webp; until one is there (or if it can't load), the Launch art stands in.
//
// Every page is shaded like Launch: the art clear on the right, a dark side for the title and the panels, a dark
// foot. Pages other than Launch carry more text, so their shade is a step deeper.
import { useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { useApp } from "@/stores/app";
import { cn } from "@/lib/cn";
import { themedArt } from "@/lib/themes";
import { useActiveCustomArt } from "@/lib/customThemes";
import { LANGS, language } from "@/lib/i18n";

/** the Launch art, shown for any page whose own picture is missing */
export const FALLBACK_ART = "/assets/home-hero.webp";

const fade = "absolute inset-0 transition-opacity duration-700";

export function AppBackdrop({ hero }: { hero: boolean }) {
  const theme = useApp((s) => s.config?.app.theme);
  const custom = useActiveCustomArt();
  const themed = themedArt(theme, useApp((s) => s.backdrop));
  // a custom theme shows the player's own picture behind every page
  const wanted = custom ?? themed;
  const [missing, setMissing] = useState<string | null>(null);
  const src = wanted === missing ? FALLBACK_ART : wanted;
  // the character art keeps its subjects in view on the right as the window narrows
  // right-to-left languages put the page on the right, so the dark side is mirrored to sit under it
  const side = LANGS.find((l) => l.id === language())?.rtl ? "270deg" : "90deg";
  const characters = !custom && (src === FALLBACK_ART || src.includes("/assets/pages/") || src.includes("/assets/themes/hero"));

  return (
    <div className="pointer-events-none absolute inset-0 overflow-hidden bg-base" aria-hidden>
      <AnimatePresence initial={false}>
        <motion.img
          key={src}
          src={src}
          alt=""
          draggable={false}
          className="theme-art backdrop-camera absolute inset-0 h-full w-full select-none object-cover"
          // the camera zooms about the subjects, so they stay in view while it moves
          style={{ objectPosition: characters ? "72% 30%" : "center", transformOrigin: characters ? "72% 30%" : "center" }}
          onError={() => src !== FALLBACK_ART && setMissing(src)}
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.6 }}
        />
      </AnimatePresence>

      {/* a light veil over the bright art (deeper on pages with more text) */}
      <div className={fade} style={{ background: `rgb(var(--shade) / ${hero ? 0.26 : 0.42})` }} />
      {/* a dark side for the title and the panels */}
      <div
        className={fade}
        style={{
          background: hero
            ? `linear-gradient(${side}, rgb(var(--shade) / 0.94) 0%, rgb(var(--shade) / 0.72) 30%, rgb(var(--shade) / 0.18) 58%, transparent 78%)`
            : `linear-gradient(${side}, rgb(var(--shade) / 0.95) 0%, rgb(var(--shade) / 0.8) 38%, rgb(var(--shade) / 0.3) 66%, rgb(var(--shade) / 0.1) 100%)`,
        }}
      />
      {/* a dark top and foot */}
      <div
        className={cn(fade)}
        style={{
          background:
            "linear-gradient(180deg, rgb(var(--shade) / 0.5) 0%, transparent 18%, transparent 46%, rgb(var(--shade) / 0.78) 70%, rgb(var(--shade) / 0.97) 100%)",
        }}
      />
    </div>
  );
}
