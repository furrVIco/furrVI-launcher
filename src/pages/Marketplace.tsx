// Marketplace: FurrVI's own mods to install with one click. A featured carousel, then every item as a card you can
// filter, sort, search and star; a card (or Details) opens the item's page.
import { useEffect, useMemo, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { ArrowRight, CheckCircle2, ChevronLeft, ChevronRight, CloudOff, Download, LayoutGrid, RotateCw, Search, Shirt, Smile, Star, X, Car } from "lucide-react";
import { PageHeader } from "@/components/ui/primitives";
import { Select } from "@/components/ui/controls";
import { Cover, InstallButton, StarButton } from "@/components/marketplace/parts";
import { ItemDetail } from "@/components/marketplace/Detail";
import { GiftInbox } from "@/components/marketplace/Gifts";
import { CATEGORIES, formatCount, formatSize, type MarketCategory, type MarketItem } from "@/lib/marketplace";
import { useMarket } from "@/stores/marketplace";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

type Filter = "all" | MarketCategory | "starred" | "installed";
type Sort = "popular" | "newest" | "name" | "size";

const ICONS: Record<MarketCategory, typeof Car> = { vehicles: Car, emotes: Smile, clothing: Shirt };

export function Marketplace() {
  const [q, setQ] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [sort, setSort] = useState<Sort>("popular");
  const stars = useMarket((s) => s.stars);
  const downloads = useMarket((s) => s.downloads);
  const setOpen = useMarket((s) => s.setOpen);
  const MARKET = useMarket((s) => s.items);
  const catalog = useMarket((s) => s.catalog);
  const loadCatalog = useMarket((s) => s.loadCatalog);
  useEffect(() => void loadCatalog(), [loadCatalog]);
  // what I own and the gifts waiting for me: now, then every minute while the page is open
  const loadAccess = useMarket((s) => s.loadAccess);
  const loadInstalled = useMarket((s) => s.loadInstalled);
  useEffect(() => void loadInstalled(), [loadInstalled]);
  useEffect(() => {
    void loadAccess();
    const t = window.setInterval(() => void loadAccess(), 60_000);
    return () => window.clearInterval(t);
  }, [loadAccess]);
  const active = Object.values(downloads).filter((d) => d.state !== "installed").length;

  const shown = useMemo(() => {
    const words = q.toLowerCase().split(/\s+/).filter(Boolean);
    const list = MARKET.filter((m) => {
      if (filter === "starred" && !stars.includes(m.id)) return false;
      if (filter === "installed" && downloads[m.id]?.state !== "installed") return false;
      if (CATEGORIES.some((c) => c.id === filter) && m.category !== filter) return false;
      const hay = [m.name, m.brand, m.tagline, ...m.tags].join(" ").toLowerCase();
      return words.every((w) => hay.includes(w));
    });
    const by: Record<Sort, (a: MarketItem, b: MarketItem) => number> = {
      popular: (a, b) => b.downloads - a.downloads,
      newest: (a, b) => b.updated.localeCompare(a.updated),
      name: (a, b) => a.name.localeCompare(b.name),
      size: (a, b) => a.sizeMb - b.sizeMb,
    };
    return [...list].sort(by[sort]);
  }, [MARKET, q, filter, sort, stars, downloads]);

  const count = (f: Filter) =>
    f === "all" ? MARKET.length : f === "starred" ? stars.length : f === "installed" ? Object.values(downloads).filter((d) => d.state === "installed").length : MARKET.filter((m) => m.category === f).length;
  const chips: { id: Filter; label: string; icon: typeof Car }[] = [
    { id: "all", label: "All", icon: LayoutGrid },
    ...CATEGORIES.map((c) => ({ id: c.id as Filter, label: c.label, icon: ICONS[c.id] })),
    { id: "starred", label: "Starred", icon: Star },
    { id: "installed", label: "Installed", icon: CheckCircle2 },
  ];

  return (
    <div className="flex flex-1 flex-col">
      <PageHeader
        compact
        image="/assets/pages/mods.webp"
        eyebrow={tr("Pick. Install. Drive.")}
        title={tr("Marketplace")}
        description={tr("FurrVI's own cars and add-ons, one click away.")}
      />

      <div className="flex flex-col gap-[clamp(16px,2vh,24px)]">
        <GiftInbox />
        <Featured />

        {/* the filters, sort and search on one bar */}
        <div className="flex flex-wrap items-center gap-2">
          <div role="tablist" aria-label={tr("Filter")} className="flex flex-wrap items-center gap-1.5">
            {chips.map((c) => {
              const on = filter === c.id;
              const n = count(c.id);
              return (
                <button
                  key={c.id}
                  role="tab"
                  type="button"
                  aria-selected={on}
                  onClick={() => setFilter(c.id)}
                  className={cn(
                    "flex h-9 cursor-pointer items-center gap-2 rounded-full px-3.5 text-[13px] font-medium transition-colors",
                    on ? "bg-white text-ink" : "bg-white/[0.06] text-white/75 ring-1 ring-inset ring-white/10 hover:bg-white/[0.1] hover:text-white",
                  )}
                  style={{ outline: "none" }}
                >
                  <c.icon className={cn("size-4", c.id === "starred" && on && "fill-current")} />
                  {tr(c.label)}
                  {n > 0 && <span className={cn("tabular-nums text-[11.5px]", on ? "text-ink/55" : "text-white/40")}>{n}</span>}
                </button>
              );
            })}
          </div>
          <span className="flex-1" />
          {active > 0 && (
            <span className="flex h-9 items-center gap-2 rounded-full bg-[color-mix(in_srgb,var(--accent)_18%,transparent)] px-3.5 text-[13px] font-medium text-white ring-1 ring-inset ring-[color-mix(in_srgb,var(--accent-hi)_35%,transparent)]">
              <Download className="size-4 animate-pulse" />
              {active === 1 ? tr("1 download") : tr("{0} downloads", active)}
            </span>
          )}
          <label className="flex h-9 w-[min(260px,40vw)] items-center gap-2 rounded-full bg-white/[0.06] px-3.5 ring-1 ring-inset ring-white/10 transition-shadow focus-within:ring-[color-mix(in_srgb,var(--accent-hi)_70%,transparent)]">
            <Search className="size-4 shrink-0 text-white/45" />
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={tr("Search the marketplace")} spellCheck={false} className="w-full bg-transparent text-[13px] text-white placeholder:text-white/40" style={{ outline: "none" }} />
            {q && (
              <button type="button" aria-label={tr("Clear")} onClick={() => setQ("")} className="cursor-pointer text-white/50 hover:text-white">
                <X className="size-3.5" />
              </button>
            )}
          </label>
          <Select
            label="Sort"
            className="!h-9 !min-w-[150px] text-[13px]"
            value={sort}
            onChange={(v) => setSort(v as Sort)}
            options={[
              { value: "popular", label: tr("Most popular") },
              { value: "newest", label: tr("Newest") },
              { value: "name", label: tr("Name") },
              { value: "size", label: tr("Smallest first") },
            ]}
          />
        </div>

        {catalog === "error" && <CatalogError saved={MARKET.length > 0} onRetry={() => void loadCatalog()} />}

        {!MARKET.length && catalog !== "error" ? (
          <ul aria-label={tr("Loading")} className="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-[clamp(12px,1.4vw,18px)]">
            {Array.from({ length: 6 }, (_, n) => (
              <li key={n} className="h-[290px] animate-pulse rounded-[20px] bg-white/[0.05] ring-1 ring-inset ring-white/[0.06]" />
            ))}
          </ul>
        ) : !MARKET.length ? null : shown.length ? (
          <motion.ul layout className="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-[clamp(12px,1.4vw,18px)]">
            <AnimatePresence initial={false}>
              {shown.map((m) => (
                <motion.li key={m.id} layout initial={{ opacity: 0, scale: 0.96 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.96 }} transition={{ duration: 0.18 }}>
                  <ItemCard item={m} onOpen={() => setOpen(m.id)} />
                </motion.li>
              ))}
            </AnimatePresence>
          </motion.ul>
        ) : (
          <Empty filter={filter} q={q} onReset={() => (setQ(""), setFilter("all"))} />
        )}
      </div>

      <ItemDetail />
    </div>
  );
}

function ItemCard({ item, onOpen }: { item: MarketItem; onOpen: () => void }) {
  const Icon = ICONS[item.category];
  return (
    <article
      role="button"
      tabIndex={0}
      aria-label={item.name}
      onClick={onOpen}
      onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), onOpen())}
      className="group flex h-full cursor-pointer flex-col overflow-hidden rounded-[20px] bg-[color-mix(in_srgb,var(--surface-1)_70%,transparent)] ring-1 ring-white/[0.08] backdrop-blur-xl transition-[box-shadow,transform] duration-200 hover:-translate-y-1 hover:shadow-[0_24px_50px_-24px_rgb(0_0_0/0.9)] hover:ring-white/20 focus-visible:ring-2 focus-visible:ring-white"
      style={{ outline: "none" }}
    >
      <div className="relative aspect-[16/9] overflow-hidden">
        <div className="h-full w-full transition-transform duration-500 group-hover:scale-[1.04]">
          <Cover item={item} still />
        </div>
        <span className="absolute left-3 top-3 flex items-center gap-1.5 rounded-full bg-black/45 px-2.5 py-1 text-[11px] font-semibold uppercase tracking-[0.1em] text-white/85 ring-1 ring-white/10 backdrop-blur-md">
          <Icon className="size-3.5" />
          {tr(CATEGORIES.find((c) => c.id === item.category)!.label)}
        </span>
        <StarButton id={item.id} className="absolute right-3 top-3" />
      </div>
      <div className="flex flex-1 flex-col p-4">
        <span className="text-[11px] font-semibold uppercase tracking-[0.14em] text-white/45">{item.brand}</span>
        <h3 className="mt-0.5 truncate text-[16px] font-semibold text-white">{item.name}</h3>
        <p className="mt-1 line-clamp-2 text-[13px] leading-snug text-white/55">{tr(item.tagline)}</p>
        <div className="mt-auto flex items-center justify-between gap-3 pt-4">
          <span className="flex min-w-0 items-center gap-3 whitespace-nowrap text-[12px] tabular-nums text-white/50">
            <span>{formatSize(item.sizeMb)}</span>
            <span className="flex items-center gap-1">
              <Download className="size-3.5" />
              {formatCount(item.downloads)}
            </span>
          </span>
          <InstallButton item={item} size="sm" />
        </div>
      </div>
    </article>
  );
}

/** The featured items, one at a time on a wide cover; turns by itself until the pointer is on it. */
function Featured() {
  const all = useMarket((s) => s.items);
  const items = useMemo(() => all.filter((m) => m.featured), [all]);
  const [i, setI] = useState(0);
  const [hold, setHold] = useState(false);
  const setOpen = useMarket((s) => s.setOpen);
  useEffect(() => {
    if (hold || items.length < 2) return;
    const t = window.setTimeout(() => setI((n) => (n + 1) % items.length), 7000);
    return () => window.clearTimeout(t);
  }, [i, hold, items.length]);
  const item = items[i] ?? items[0];
  if (!item) return null;
  const go = (d: number) => setI((n) => (n + d + items.length) % items.length);

  return (
    <section
      aria-roledescription="carousel"
      aria-label={tr("Featured")}
      onMouseEnter={() => setHold(true)}
      onMouseLeave={() => setHold(false)}
      className="relative h-[clamp(230px,32vh,340px)] overflow-hidden rounded-[26px] ring-1 ring-white/10 shadow-[0_30px_80px_-40px_rgb(0_0_0/0.9)]"
    >
      <AnimatePresence initial={false} mode="popLayout">
        <motion.div key={item.id} className="absolute inset-0" initial={{ opacity: 0, scale: 1.04 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.6, ease: [0.2, 0.7, 0.2, 1] }}>
          <Cover item={item} wide center={0.64} />
        </motion.div>
      </AnimatePresence>
      {/* a dark side for the text */}
      <div className="pointer-events-none absolute inset-0 bg-[linear-gradient(90deg,rgb(4_5_9/0.88)_0%,rgb(4_5_9/0.6)_38%,transparent_70%)]" />

      <AnimatePresence mode="wait" initial={false}>
        <motion.div
          key={item.id}
          className="absolute inset-y-0 left-0 flex w-[min(520px,60%)] flex-col justify-center gap-3 px-[clamp(22px,3vw,44px)]"
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -6 }}
          transition={{ duration: 0.3 }}
        >
          <span className="flex w-fit items-center gap-1.5 rounded-full bg-white/10 px-2.5 py-1 text-[11px] font-semibold uppercase tracking-[0.14em] text-white/90 ring-1 ring-white/15 backdrop-blur-md">
            <Star className="size-3.5 fill-amber-300 text-amber-300" />
            {tr("Featured")}
          </span>
          <div>
            <div className="text-[12px] font-semibold uppercase tracking-[0.16em] text-white/55">{item.brand}</div>
            <h2 className="mt-1 text-[clamp(24px,3vw,38px)] font-semibold leading-[1.05] tracking-[-0.03em] text-white">{item.name}</h2>
            <p className="mt-2 max-w-[44ch] text-[14px] leading-snug text-white/70">{tr(item.tagline)}</p>
          </div>
          <div className="mt-1 flex flex-wrap items-center gap-2">
            <InstallButton item={item} size="md" />
            <button
              type="button"
              onClick={() => setOpen(item.id)}
              className="flex h-10 cursor-pointer items-center gap-1.5 rounded-full bg-white/10 px-4 text-[14px] font-semibold text-white ring-1 ring-inset ring-white/15 backdrop-blur-md transition-colors hover:bg-white/[0.16]"
              style={{ outline: "none" }}
            >
              {tr("Details")}
              <ArrowRight className="size-4" />
            </button>
            <StarButton id={item.id} className="size-10" />
          </div>
        </motion.div>
      </AnimatePresence>

      {items.length > 1 && (
        <div className="absolute bottom-4 right-4 flex items-center gap-3">
          <div className="flex items-center gap-1.5" role="tablist" aria-label={tr("Featured items")}>
            {items.map((m, n) => (
              <button
                key={m.id}
                type="button"
                role="tab"
                aria-selected={n === i}
                aria-label={m.name}
                onClick={() => setI(n)}
                className={cn("h-1.5 cursor-pointer rounded-full transition-all duration-300", n === i ? "w-6 bg-white" : "w-1.5 bg-white/40 hover:bg-white/70")}
              />
            ))}
          </div>
          <div className="flex gap-1.5">
            {[
              [ChevronLeft, -1, "Previous"],
              [ChevronRight, 1, "Next"],
            ].map(([I, d, l]) => {
              const Ico = I as typeof ChevronLeft;
              return (
                <button
                  key={l as string}
                  type="button"
                  aria-label={tr(l as string)}
                  onClick={() => go(d as number)}
                  className="grid size-9 cursor-pointer place-items-center rounded-full bg-black/40 text-white/85 ring-1 ring-white/15 backdrop-blur-md transition-colors hover:bg-black/60 hover:text-white"
                  style={{ outline: "none" }}
                >
                  <Ico className="size-4" />
                </button>
              );
            })}
          </div>
        </div>
      )}
    </section>
  );
}

function Empty({ filter, q, onReset }: { filter: Filter; q: string; onReset: () => void }) {
  const starred = filter === "starred" && !q;
  const installed = filter === "installed" && !q;
  const Icon = starred ? Star : installed ? CheckCircle2 : Search;
  return (
    <div className="flex flex-col items-center rounded-[22px] bg-white/[0.03] px-6 py-12 text-center ring-1 ring-inset ring-white/[0.08]">
      <span className="grid size-14 place-items-center rounded-full bg-[color-mix(in_srgb,var(--accent)_20%,transparent)] text-[var(--accent-hi)] ring-1 ring-inset ring-[color-mix(in_srgb,var(--accent-hi)_35%,transparent)]">
        <Icon className="size-6" />
      </span>
      <p className="mt-3 text-[16px] font-semibold text-white">{starred ? tr("Nothing starred yet") : installed ? tr("Nothing installed yet") : tr("No matches")}</p>
      <p className="mt-1 max-w-[42ch] text-[13px] text-white/55">
        {starred ? tr("Star the items you like and they gather here.") : installed ? tr("What you install from the Marketplace shows here.") : tr("Nothing matches “{0}”. Try another name or category.", q)}
      </p>
      <button type="button" onClick={onReset} className="mt-4 h-9 cursor-pointer rounded-full bg-white px-4 text-[13px] font-semibold text-ink transition-colors hover:bg-white/90">
        {tr("Browse everything")}
      </button>
    </div>
  );
}

/** The catalog didn't load: with a saved copy on show, a slim note; with nothing to show, the whole message. */
function CatalogError({ saved, onRetry }: { saved: boolean; onRetry: () => void }) {
  const retry = (
    <button
      type="button"
      onClick={onRetry}
      className="flex h-9 cursor-pointer items-center gap-1.5 rounded-full bg-white px-4 text-[13px] font-semibold text-ink transition-colors hover:bg-white/90"
      style={{ outline: "none" }}
    >
      <RotateCw className="size-4" />
      {tr("Try again")}
    </button>
  );
  if (saved)
    return (
      <div className="flex items-center gap-3 rounded-2xl bg-amber-400/[0.08] px-4 py-2.5 text-[13px] text-amber-100/85 ring-1 ring-inset ring-amber-300/20">
        <CloudOff className="size-4 shrink-0 text-amber-300" />
        <span className="flex-1">{tr("Couldn't reach the marketplace, so this is the list from your last visit.")}</span>
        {retry}
      </div>
    );
  return (
    <div className="flex flex-col items-center rounded-[22px] bg-white/[0.03] px-6 py-12 text-center ring-1 ring-inset ring-white/[0.08]">
      <span className="grid size-14 place-items-center rounded-full bg-amber-400/15 text-amber-300 ring-1 ring-inset ring-amber-300/30">
        <CloudOff className="size-6" />
      </span>
      <p className="mt-3 text-[16px] font-semibold text-white">{tr("Couldn't load the marketplace")}</p>
      <p className="mt-1 max-w-[42ch] text-[13px] text-white/55">{tr("Check your connection and try again.")}</p>
      <div className="mt-4">{retry}</div>
    </div>
  );
}
