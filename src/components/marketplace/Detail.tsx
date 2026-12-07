// An item's own page, over the Marketplace: the cover, what it is and what's in it, and on the side the install card
// (the download's progress, speed and time left; Uninstall once it's in) with the item's facts. ← and → step through
// the items.
import { useEffect, useState } from "react";
import * as RDialog from "@radix-ui/react-dialog";
import { AnimatePresence, motion } from "framer-motion";
import { Check, ChevronLeft, ChevronRight, Download, Trash2, X } from "lucide-react";
import { Cover, FramedImage, InstallButton, StarButton } from "./parts";
import { SendGiftButton } from "./Gifts";
import { formatCount, formatSize, type MarketItem } from "@/lib/marketplace";
import { useMarket } from "@/stores/marketplace";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

export function ItemDetail() {
  const open = useMarket((s) => s.open);
  const setOpen = useMarket((s) => s.setOpen);
  const MARKET = useMarket((s) => s.items);
  const index = MARKET.findIndex((m) => m.id === open);
  const item = MARKET[index];
  const step = (d: number) => setOpen(MARKET[(index + d + MARKET.length) % MARKET.length].id);

  return (
    <RDialog.Root open={!!item} onOpenChange={(o) => !o && setOpen(null)}>
      <AnimatePresence>
        {item && (
          <RDialog.Portal forceMount>
            <RDialog.Overlay asChild forceMount>
              <motion.div className="fixed inset-0 z-40 bg-black/60 backdrop-blur-md" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} />
            </RDialog.Overlay>
            <RDialog.Content
              asChild
              forceMount
              aria-describedby={undefined}
              onKeyDown={(e) => {
                if ((e.target as HTMLElement).closest("input,textarea")) return;
                if (e.key === "ArrowRight") step(1);
                if (e.key === "ArrowLeft") step(-1);
              }}
            >
              <motion.div
                className="no-drag fixed left-1/2 top-1/2 z-50 flex max-h-[min(88vh,820px)] w-[min(980px,94vw)] -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden rounded-[28px] bg-[color-mix(in_srgb,var(--surface-1)_96%,transparent)] shadow-[0_50px_120px_-30px_rgb(0_0_0/0.95)] ring-1 ring-[var(--surface-line)] backdrop-blur-2xl"
                initial={{ opacity: 0, scale: 0.96, y: 12 }}
                animate={{ opacity: 1, scale: 1, y: 0 }}
                exit={{ opacity: 0, scale: 0.97, y: 8 }}
                transition={{ type: "spring", stiffness: 420, damping: 34 }}
                style={{ outline: "none" }}
              >
                <Body item={item} onStep={step} />
              </motion.div>
            </RDialog.Content>
          </RDialog.Portal>
        )}
      </AnimatePresence>
    </RDialog.Root>
  );
}

function Body({ item, onStep }: { item: MarketItem; onStep: (d: number) => void }) {
  const items = useMarket((s) => s.items);
  // the shot on show, for an item with pictures (back to the first for each item)
  const [shot, setShot] = useState(0);
  // the picture open full size (null: none)
  const [view, setView] = useState<number | null>(null);
  useEffect(() => (setShot(0), setView(null)), [item.id]);
  const shots = item.images ?? [];
  const round = "grid size-10 cursor-pointer place-items-center rounded-full bg-black/45 text-white/85 ring-1 ring-white/15 backdrop-blur-md transition-colors hover:bg-black/65 hover:text-white";
  return (
    <>
      <div className="relative aspect-[21/8] shrink-0 overflow-hidden">
        <AnimatePresence initial={false} mode="popLayout">
          <motion.div
            key={`${item.id}-${shot}`}
            className={cn("absolute inset-0", shots.length > 0 && "cursor-zoom-in")}
            onClick={() => shots.length && setView(shot)}
            initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.35 }}>
            {shots.length && shot > 0 ? <FramedImage src={shots[shot]} /> : <Cover item={item} wide />}
          </motion.div>
        </AnimatePresence>
        <div className="pointer-events-none absolute inset-0 bg-[linear-gradient(180deg,transparent_35%,color-mix(in_srgb,var(--surface-1)_96%,transparent)_100%)]" />
        <div className="absolute right-4 top-4 flex gap-2">
          <StarButton id={item.id} className="size-10" />
          <RDialog.Close className={round} aria-label={tr("Close")} style={{ outline: "none" }}>
            <X className="size-[18px]" />
          </RDialog.Close>
        </div>
        <div className="absolute left-4 top-4 flex gap-2">
          <button type="button" className={round} aria-label={tr("Previous")} onClick={() => onStep(-1)} style={{ outline: "none" }}>
            <ChevronLeft className="size-[18px]" />
          </button>
          <button type="button" className={round} aria-label={tr("Next")} onClick={() => onStep(1)} style={{ outline: "none" }}>
            <ChevronRight className="size-[18px]" />
          </button>
        </div>
        {shots.length > 1 && (
          <div className="absolute bottom-3 right-[clamp(20px,2.6vw,32px)] z-10 flex gap-1.5" role="tablist" aria-label={tr("Pictures")}>
            {shots.map((src, n) => (
              <button
                key={src}
                type="button"
                role="tab"
                aria-selected={n === shot}
                aria-label={tr("Open picture {0}", n + 1)}
                onClick={() => (setShot(n), setView(n))}
                className={cn(
                  "h-[38px] w-[64px] cursor-pointer overflow-hidden rounded-lg ring-2 transition-all",
                  n === shot ? "ring-white" : "opacity-60 ring-transparent hover:opacity-100",
                )}
                style={{ outline: "none" }}
              >
                <img src={src} alt="" draggable={false} className="h-full w-full object-cover" />
              </button>
            ))}
          </div>
        )}
        <div className="pointer-events-none absolute inset-x-0 bottom-0 px-[clamp(20px,2.6vw,32px)] pb-3">
          <div className="text-[12px] font-semibold uppercase tracking-[0.16em] text-white/55">{item.brand}</div>
          <RDialog.Title className="mt-1 text-[clamp(24px,2.8vw,34px)] font-semibold leading-tight tracking-[-0.03em] text-white">{item.name}</RDialog.Title>
        </div>
      </div>

      <Lightbox
        title={item.name}
        images={shots}
        index={view}
        onIndex={(n) => (setView(n), setShot(n))}
        onClose={() => setView(null)}
      />

      <div className="min-h-0 overflow-y-auto">
        <div className="grid gap-[clamp(18px,2.4vw,32px)] px-[clamp(20px,2.6vw,32px)] pb-[clamp(20px,2.6vw,32px)] pt-3 md:grid-cols-[minmax(0,1fr)_300px]">
          <div className="min-w-0">
            <div className="flex flex-wrap gap-1.5">
              {item.tags.map((t) => (
                <span key={t} className="rounded-full bg-white/[0.07] px-2.5 py-1 text-[12px] text-white/75 ring-1 ring-inset ring-white/10">
                  {tr(t)}
                </span>
              ))}
            </div>
            <p className="mt-4 text-[14.5px] leading-relaxed text-white/75">{tr(item.description)}</p>

            <h3 className="mt-6 text-[11px] font-semibold uppercase tracking-[0.14em] text-white/45">{tr("What's included")}</h3>
            <ul className="mt-2.5 grid gap-2 sm:grid-cols-2">
              {item.includes.map((x) => (
                <li key={x} className="flex items-start gap-2.5 rounded-xl bg-white/[0.035] px-3 py-2.5 text-[13.5px] text-white/80 ring-1 ring-inset ring-white/[0.06]">
                  <span className="mt-0.5 grid size-4 shrink-0 place-items-center rounded-full bg-[color-mix(in_srgb,var(--accent)_30%,transparent)] text-[var(--accent-hi)]">
                    <Check className="size-3" strokeWidth={3} />
                  </span>
                  {tr(x)}
                </li>
              ))}
            </ul>

            <h3 className="mt-6 text-[11px] font-semibold uppercase tracking-[0.14em] text-white/45">{tr("More like this")}</h3>
            <div className="mt-2.5 grid grid-cols-3 gap-2.5">
              {[...items.filter((m) => m.id !== item.id && m.category === item.category), ...items.filter((m) => m.category !== item.category)]
                .slice(0, 3)
                .map((m) => (
                  <MoreCard key={m.id} item={m} />
                ))}
            </div>
          </div>

          <aside className="flex flex-col gap-3 md:sticky md:top-3 md:self-start">
            <InstallCard item={item} />
            <dl className="rounded-2xl bg-white/[0.035] px-4 py-1.5 text-[13px] ring-1 ring-inset ring-white/[0.07]">
              {[
                ["Version", item.version],
                ["Size", formatSize(item.sizeMb)],
                ["Updated", new Date(`${item.updated}T12:00:00`).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" })],
                ["Downloads", formatCount(item.downloads)],
                ["By", item.author],
              ].map(([k, v]) => (
                <div key={k} className="flex items-center justify-between gap-3 border-b border-white/[0.06] py-2 last:border-0">
                  <dt className="text-white/50">{tr(k)}</dt>
                  <dd className="font-medium tabular-nums text-white/90">{v}</dd>
                </div>
              ))}
            </dl>
            <div className="rounded-2xl bg-white/[0.035] px-4 py-3 ring-1 ring-inset ring-white/[0.07]">
              <div className="text-[11px] font-semibold uppercase tracking-[0.14em] text-white/45">{tr("Works with")}</div>
              <div className="mt-2 flex flex-wrap gap-1.5">
                {item.builds.map((b) => (
                  <span key={b} className="rounded-md bg-white/[0.08] px-2 py-0.5 text-[12px] font-semibold tracking-wide text-white/85">
                    {b}
                  </span>
                ))}
              </div>
            </div>
          </aside>
        </div>
      </div>
    </>
  );
}

/** Install, the download as it goes (how much, how fast, how long), and Uninstall once it's in. */
function InstallCard({ item }: { item: MarketItem }) {
  const d = useMarket((s) => s.downloads[item.id]);
  const uninstall = useMarket((s) => s.uninstall);
  const err = useMarket((s) => s.errors[item.id]);
  const [sure, setSure] = useState(false);
  useEffect(() => setSure(false), [item.id, d?.state]);
  const done = d?.state === "downloading" ? Math.round(d.progress * item.sizeMb) : 0;
  const left = d?.state === "downloading" && d.mbps > 0 ? Math.max(1, Math.round((item.sizeMb - done) / d.mbps)) : null;

  return (
    <div className="rounded-2xl bg-white/[0.05] p-4 ring-1 ring-inset ring-white/[0.09]">
      <InstallButton item={item} size="lg" className="w-full" />
      <SendGiftButton item={item} />
      <AnimatePresence initial={false} mode="wait">
        {d?.state === "downloading" && (
          <motion.div key="dl" initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} className="overflow-hidden">
            <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-white/10">
              <div className="h-full rounded-full bg-[var(--accent-hi)] transition-[width] duration-200 ease-linear" style={{ width: `${d.progress * 100}%` }} />
            </div>
            <div className="mt-2 flex justify-between text-[12px] tabular-nums text-white/55">
              <span>
                {formatSize(done)} / {formatSize(item.sizeMb)}
              </span>
              <span>
                {Math.round(d.mbps)} MB/s{left !== null && ` · ${tr("{0} s left", left)}`}
              </span>
            </div>
          </motion.div>
        )}
        {d?.state === "installing" && (
          <motion.p key="in" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} className="mt-3 text-center text-[12.5px] text-white/55">
            {tr("Adding it to your game files…")}
          </motion.p>
        )}
        {d?.state === "installed" && (
          <motion.div key="ok" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} className="mt-3 flex items-center justify-between gap-2 text-[12.5px]">
            <span className="text-white/55">{tr("Version {0} · loads on next start", d.version)}</span>
            {sure ? (
              <span className="flex items-center gap-1.5">
                <button type="button" onClick={() => uninstall(item.id)} className="h-7 cursor-pointer rounded-full bg-red-500/85 px-2.5 text-[12px] font-semibold text-white hover:bg-red-500">
                  {tr("Remove")}
                </button>
                <button type="button" onClick={() => setSure(false)} className="h-7 cursor-pointer rounded-full bg-white/10 px-2.5 text-[12px] text-white/80 hover:bg-white/15">
                  {tr("Keep")}
                </button>
              </span>
            ) : (
              <button type="button" onClick={() => setSure(true)} className="flex cursor-pointer items-center gap-1.5 text-white/60 transition-colors hover:text-red-300">
                <Trash2 className="size-3.5" />
                {tr("Uninstall")}
              </button>
            )}
          </motion.div>
        )}
        {!d && (
          <motion.p key="idle" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} className="mt-3 flex items-center justify-center gap-1.5 text-[12.5px] text-white/50">
            <Download className="size-3.5" />
            {tr("{0} download", formatSize(item.sizeMb))}
          </motion.p>
        )}
      </AnimatePresence>
      {err && <p className="mt-3 text-center text-[12.5px] leading-snug text-red-300">{err}</p>}
    </div>
  );
}

function MoreCard({ item }: { item: MarketItem }) {
  const setOpen = useMarket((s) => s.setOpen);
  return (
    <button
      type="button"
      onClick={() => setOpen(item.id)}
      className={cn("group overflow-hidden rounded-xl text-left ring-1 ring-white/[0.08] transition hover:ring-white/25")}
      style={{ outline: "none" }}
    >
      <div className="aspect-[16/9] overflow-hidden">
        <div className="h-full w-full transition-transform duration-500 group-hover:scale-105">
          <Cover item={item} still />
        </div>
      </div>
      <div className="truncate bg-white/[0.035] px-2.5 py-2 text-[12.5px] font-medium text-white/85">{item.name}</div>
    </button>
  );
}

/**
 * An item's pictures full size over everything: ← and → (or the arrows, or the strip below) step through them, Esc or
 * a click outside the picture closes it.
 */
function Lightbox({ title, images, index, onIndex, onClose }: { title: string; images: string[]; index: number | null; onIndex: (n: number) => void; onClose: () => void }) {
  const open = index !== null && images.length > 0;
  const n = images.length;
  const at = index ?? 0;
  const go = (d: number) => onIndex((at + d + n) % n);
  const round = "grid size-12 cursor-pointer place-items-center rounded-full bg-white/10 text-white ring-1 ring-white/15 backdrop-blur-md transition-colors hover:bg-white/20";
  return (
    <RDialog.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <AnimatePresence>
        {open && (
          <RDialog.Portal forceMount>
            <RDialog.Overlay asChild forceMount>
              <motion.div className="fixed inset-0 z-[60] bg-black/90 backdrop-blur-md" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.2 }} />
            </RDialog.Overlay>
            <RDialog.Content
              asChild
              forceMount
              aria-describedby={undefined}
              onKeyDown={(e) => {
                // kept here, so the item page behind doesn't step to another item too
                if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
                  e.stopPropagation();
                  if (n > 1) go(e.key === "ArrowRight" ? 1 : -1);
                }
              }}
            >
              <motion.div
                className="no-drag fixed inset-0 z-[61] flex flex-col items-center justify-center gap-4 px-[clamp(72px,7vw,110px)] pb-6 pt-14"
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                exit={{ opacity: 0 }}
                transition={{ duration: 0.2 }}
                onClick={(e) => e.target === e.currentTarget && onClose()}
                style={{ outline: "none" }}
              >
                <RDialog.Title className="sr-only">{title}</RDialog.Title>
                <div className="pointer-events-none absolute left-6 top-5 text-[13px] font-medium text-white/70">
                  <span className="font-semibold text-white">{title}</span>
                  {n > 1 && <span className="ml-2 tabular-nums text-white/50">{at + 1} / {n}</span>}
                </div>
                <RDialog.Close className={cn(round, "absolute right-5 top-4 size-10")} aria-label={tr("Close")} style={{ outline: "none" }}>
                  <X className="size-[18px]" />
                </RDialog.Close>

                <div className="relative grid min-h-0 w-full flex-1 place-items-center" onClick={(e) => e.target === e.currentTarget && onClose()}>
                  <AnimatePresence initial={false} mode="popLayout">
                    <motion.img
                      key={images[at]}
                      src={images[at]}
                      alt=""
                      draggable={false}
                      className="max-h-full max-w-full select-none rounded-2xl object-contain shadow-[0_40px_120px_-30px_rgb(0_0_0/0.9)]"
                      initial={{ opacity: 0, scale: 0.98 }}
                      animate={{ opacity: 1, scale: 1 }}
                      exit={{ opacity: 0 }}
                      transition={{ duration: 0.22 }}
                    />
                  </AnimatePresence>
                </div>

                {n > 1 && (
                  <>
                    <button type="button" className={cn(round, "absolute left-5 top-1/2 -translate-y-1/2")} aria-label={tr("Previous picture")} onClick={() => go(-1)} style={{ outline: "none" }}>
                      <ChevronLeft className="size-5" />
                    </button>
                    <button type="button" className={cn(round, "absolute right-5 top-1/2 -translate-y-1/2")} aria-label={tr("Next picture")} onClick={() => go(1)} style={{ outline: "none" }}>
                      <ChevronRight className="size-5" />
                    </button>
                    <div className="flex shrink-0 gap-2" role="tablist" aria-label={tr("Pictures")}>
                      {images.map((src, i) => (
                        <button
                          key={src}
                          type="button"
                          role="tab"
                          aria-selected={i === at}
                          aria-label={tr("Picture {0}", i + 1)}
                          onClick={() => onIndex(i)}
                          className={cn(
                            "h-[48px] w-[80px] cursor-pointer overflow-hidden rounded-lg ring-2 transition-all",
                            i === at ? "ring-white" : "opacity-50 ring-transparent hover:opacity-100",
                          )}
                          style={{ outline: "none" }}
                        >
                          <img src={src} alt="" draggable={false} className="h-full w-full object-cover" />
                        </button>
                      ))}
                    </div>
                  </>
                )}
              </motion.div>
            </RDialog.Content>
          </RDialog.Portal>
        )}
      </AnimatePresence>
    </RDialog.Root>
  );
}
