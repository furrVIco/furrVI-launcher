import { useEffect, useRef, useState } from "react";
import { Archive, ArchiveRestore } from "lucide-react";
import { AnimatePresence, motion } from "framer-motion";
import { useApp } from "@/stores/app";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

/** The Home cards a build menu can archive (hide from Home; files and settings stay). */
export type BuildKey = "max" | "astra" | "vodka" | "kelvarok";
const LABEL: Record<BuildKey, string> = { max: "MAX", astra: "ASTRA", vodka: "VODKA", kelvarok: "KELVAROK" };
const NONE: string[] = [];

/** The archived cards (a stable empty list, so the selector never makes a new array). */
export function useArchived(): string[] {
  return useApp((s) => s.config?.app.archived ?? NONE);
}

export function setArchived(build: BuildKey, on: boolean) {
  useApp.getState().update((c) => {
    const a = new Set(c.app.archived ?? []);
    if (on) a.add(build);
    else a.delete(build);
    c.app.archived = [...a];
  });
}

/** "Archive" in a card's ⋯ menu: the card leaves Home (Home's "Archived" button brings it back). */
export function ArchiveItem({ build, className, onDone }: { build: BuildKey; className: string; onDone: () => void }) {
  return (
    <button
      role="menuitem"
      type="button"
      className={className}
      title={tr("Hides {0} from Home. Its files and settings stay; restore it from Archived.", LABEL[build])}
      onClick={(e) => {
        e.stopPropagation();
        onDone();
        setArchived(build, true);
      }}
    >
      <Archive className="size-4 text-white/60" />
      {tr("Archive")}
    </button>
  );
}

/** Home's archive bubble, bottom right (only when something is archived): it springs open into the archived builds,
 *  each with Restore. */
export function ArchivedButton({ className }: { className?: string }) {
  const archived = useArchived().filter((k): k is BuildKey => k in LABEL);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", esc);
    return () => (window.removeEventListener("mousedown", close), window.removeEventListener("keydown", esc));
  }, [open]);
  useEffect(() => void (!archived.length && setOpen(false)), [archived.length]);
  return (
    <AnimatePresence>
      {archived.length > 0 && (
        <motion.div
          ref={ref}
          className={cn("no-drag fixed bottom-6 right-6 z-40", className)}
          initial={{ scale: 0, opacity: 0 }}
          animate={{ scale: 1, opacity: 1 }}
          exit={{ scale: 0, opacity: 0 }}
          transition={{ type: "spring", stiffness: 420, damping: 26 }}
        >
          <AnimatePresence>
            {open && (
              <motion.div
                role="menu"
                aria-label={tr("Archived builds")}
                className="absolute bottom-[calc(100%+12px)] right-0 w-60 origin-bottom-right rounded-2xl bg-[color-mix(in_srgb,var(--surface-1)_94%,transparent)] p-1.5 shadow-[0_24px_60px_-20px_rgb(0_0_0/0.85)] ring-1 ring-[var(--surface-line)] backdrop-blur-2xl"
                initial={{ scale: 0.6, opacity: 0, y: 12 }}
                animate={{ scale: 1, opacity: 1, y: 0 }}
                exit={{ scale: 0.6, opacity: 0, y: 12 }}
                transition={{ type: "spring", stiffness: 480, damping: 30 }}
              >
                <div className="label-micro px-2.5 pb-1 pt-1.5 text-[11px] text-white/50">{tr("Archived")}</div>
                {archived.map((k, n) => (
                  <motion.button
                    key={k}
                    role="menuitem"
                    type="button"
                    initial={{ opacity: 0, x: 8 }}
                    animate={{ opacity: 1, x: 0 }}
                    transition={{ delay: 0.04 * n + 0.05 }}
                    onClick={() => setArchived(k, false)}
                    className="flex w-full items-center justify-between gap-2.5 rounded-xl px-2.5 py-2 text-left text-[13px] text-white/85 transition-colors hover:bg-white/[0.08]"
                    style={{ outline: "none" }}
                  >
                    <span className="font-semibold">{LABEL[k]}</span>
                    <span className="flex items-center gap-1.5 text-white/60">
                      <ArchiveRestore className="size-4" />
                      {tr("Restore")}
                    </span>
                  </motion.button>
                ))}
              </motion.div>
            )}
          </AnimatePresence>
          <motion.button
            type="button"
            aria-haspopup="menu"
            aria-expanded={open}
            aria-label={tr("Archived ({0})", archived.length)}
            title={tr("Archived ({0})", archived.length)}
            onClick={() => setOpen((o) => !o)}
            whileHover={{ scale: 1.06 }}
            whileTap={{ scale: 0.94 }}
            className="relative grid size-[52px] place-items-center rounded-full bg-[color-mix(in_srgb,var(--surface-1)_88%,transparent)] text-white/85 shadow-[0_12px_32px_-10px_rgb(0_0_0/0.8)] ring-1 ring-[var(--surface-line)] backdrop-blur-xl transition-colors hover:text-white"
            style={{ outline: "none" }}
          >
            <motion.span animate={{ rotate: open ? -12 : 0 }} transition={{ type: "spring", stiffness: 400, damping: 18 }}>
              <Archive className="size-5" />
            </motion.span>
            <span className="absolute -right-0.5 -top-0.5 grid min-w-5 place-items-center rounded-full bg-[var(--accent)] px-1 text-[11px] font-bold leading-5 text-white">
              {archived.length}
            </span>
          </motion.button>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
