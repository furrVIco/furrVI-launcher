import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import { ArrowUpRight, ChevronRight, Newspaper, RefreshCw } from "lucide-react";
import { Dialog } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { isTauri, openExternalUrl } from "@/services/api";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

/**
 * Home's "What's new": the latest releases of the launcher and the builds, straight from their GitHub release notes
 * (src-tauri/src/news.rs; cached 30 minutes, the saved copy when offline). Publishing a release is posting the news.
 */
export interface NewsItem {
  source: "launcher" | "high" | "max" | "astra" | "potato" | string;
  label: string;
  tag: string;
  title: string;
  publishedAt: string;
  body: string;
  url: string;
  prerelease: boolean;
}
interface NewsFeed {
  items: NewsItem[];
  fetchedAt: string;
  stale: boolean;
}

/** each source in its card's colour */
const TINT: Record<string, string> = {
  launcher: "bg-cyan-300/15 text-cyan-200 ring-cyan-300/25",
  high: "bg-sky-400/15 text-sky-200 ring-sky-400/25",
  max: "bg-red-400/15 text-red-200 ring-red-400/25",
  astra: "bg-emerald-400/15 text-emerald-200 ring-emerald-400/25",
  potato: "bg-violet-400/15 text-violet-200 ring-violet-400/25",
  vodka: "bg-amber-400/15 text-amber-200 ring-amber-400/25",
  kelvarok: "bg-teal-400/15 text-teal-200 ring-teal-400/25",
};

const useNews = create<{ feed: NewsFeed | null; loading: boolean; load: (force?: boolean) => Promise<void> }>((set, get) => ({
  feed: null,
  loading: false,
  load: async (force = false) => {
    if (get().loading) return;
    set({ loading: true });
    try {
      const feed = isTauri ? await invoke<NewsFeed>("news_feed", { force }) : SAMPLE;
      set({ feed });
    } catch {
      // keep what's shown
    } finally {
      set({ loading: false });
    }
  },
}));

/** "## FurrVI 1.0.53" at the top repeats the title: dropped */
function notesOf(item: NewsItem) {
  return item.body.replace(/^\s*#{1,3} [^\n]*\n+/, "").trim();
}

/**
 * The headline of a release, as plain text: an opening sentence when the notes start with one ("Stability fixes
 * from three open upstream larp PRs"), else the first bullet's bold lead ("POTATO draws less at a distance"), else
 * that bullet's first sentence (when its lead is just "#595:").
 */
function headline(item: NewsItem): string {
  const notes = notesOf(item);
  const block = notes.split(/\n\s*\n/)[0] ?? "";
  if (block && !/^\s*[-*#]/.test(block)) return sentence(block);
  const bullet = /^\s*[-*] (.*)$/m.exec(notes)?.[1] ?? "";
  const bold = /^\*\*([^*]+)\*\*/.exec(bullet)?.[1];
  if (bold && plain(bold).split(" ").length >= 3) return sentence(bold);
  return sentence(bullet.replace(/^\*\*#?\d+:?\*\*:?\s*/, ""));
}

function sentence(s: string) {
  const t = plain(s).replace(/^#?\d+:\s*/, "");
  const first = /^(.+?[.!?:])(\s|$)/.exec(t)?.[1] ?? t;
  const out = first.replace(/[.:]\s*$/, "");
  return out.charAt(0).toUpperCase() + out.slice(1);
}

const plain = (s: string) =>
  s
    .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
    .replace(/[*_`#>]/g, "")
    .replace(/^\s*-\s+/gm, "")
    .replace(/\s+/g, " ")
    .trim();

function when(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const days = Math.floor((Date.now() - d.getTime()) / 86400000);
  if (days < 1) return tr("Today");
  if (days < 2) return tr("Yesterday");
  if (days < 7) return tr("{0} days ago", days);
  return d.toLocaleDateString(undefined, { day: "numeric", month: "short" });
}

function Chip({ item }: { item: NewsItem }) {
  return (
    <span className={cn("rounded-full px-2 py-0.5 text-[10px] font-bold uppercase tracking-[0.12em] ring-1 ring-inset", TINT[item.source] ?? TINT.launcher)}>
      {item.label}
    </span>
  );
}

/** The panel beside the hero: the three latest releases; any of them (or "All") opens the notes. */
export function NewsPanel({ className }: { className?: string }) {
  const feed = useNews((s) => s.feed);
  const load = useNews((s) => s.load);
  const [open, setOpen] = useState<NewsItem | null>(null);
  useEffect(() => {
    void load();
    // the cache decides when GitHub is asked again
    const t = window.setInterval(() => void load(), 30 * 60_000);
    return () => window.clearInterval(t);
  }, [load]);
  const items = feed?.items ?? [];
  if (!items.length) return null;
  return (
    <aside className={cn("glass w-[clamp(300px,24vw,400px)] shrink-0 flex-col rounded-[24px] p-2", className)} aria-label={tr("What's new")}>
      <div className="flex items-center justify-between px-3 pb-1.5 pt-2">
        <span className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.16em] text-white/80">
          <Newspaper className="h-3.5 w-3.5 text-cyan-300" /> {tr("What's new")}
        </span>
        <button type="button" onClick={() => setOpen(items[0])} className="flex cursor-pointer items-center gap-0.5 text-xs text-muted transition-colors hover:text-white">
          {tr("All updates")} <ChevronRight className="h-3.5 w-3.5" />
        </button>
      </div>
      <ul>
        {items.slice(0, 3).map((it) => (
          <li key={it.url}>
            <button type="button" onClick={() => setOpen(it)} className="w-full cursor-pointer rounded-2xl px-3 py-2.5 text-left transition-colors hover:bg-white/[0.06]">
              <span className="flex items-center gap-2">
                <Chip item={it} />
                <span className="text-[11px] text-muted">
                  {it.tag} · {when(it.publishedAt)}
                </span>
              </span>
              <span className="mt-1.5 line-clamp-2 block text-[13px] font-medium leading-snug text-white/90">{headline(it)}</span>
            </button>
          </li>
        ))}
      </ul>
      <NewsDialog item={open} onPick={setOpen} onClose={() => setOpen(null)} />
    </aside>
  );
}

/** Every release on the left, the picked one's notes on the right. */
function NewsDialog({ item, onPick, onClose }: { item: NewsItem | null; onPick: (i: NewsItem) => void; onClose: () => void }) {
  const feed = useNews((s) => s.feed);
  const loading = useNews((s) => s.loading);
  const load = useNews((s) => s.load);
  const items = feed?.items ?? [];
  return (
    <Dialog open={!!item} onOpenChange={(o) => !o && onClose()} title="What's new" description={feed?.stale ? tr("Offline: showing the updates saved last time.") : tr("Release notes of the launcher and every build.")} wide>
      <div className="grid h-[min(62vh,560px)] grid-cols-[240px_1fr] gap-4">
        <ul className="-ml-1 overflow-y-auto pr-1">
          {items.map((it) => (
            <li key={it.url}>
              <button
                type="button"
                onClick={() => onPick(it)}
                className={cn("w-full cursor-pointer rounded-xl px-3 py-2 text-left transition-colors", it.url === item?.url ? "bg-white/[0.09]" : "hover:bg-white/[0.05]")}
              >
                <span className="flex items-center gap-2">
                  <Chip item={it} />
                  <span className="text-[11px] text-muted">{when(it.publishedAt)}</span>
                </span>
                <span className="mt-1 block truncate text-[13px] font-medium text-white/90">{it.title}</span>
              </button>
            </li>
          ))}
        </ul>
        {item && (
          <article className="selectable min-w-0 overflow-y-auto rounded-2xl bg-white/[0.03] p-5 ring-1 ring-white/[0.06]">
            <div className="flex items-center gap-2">
              <Chip item={item} />
              <span className="text-xs text-muted">
                {item.tag} · {new Date(item.publishedAt).toLocaleDateString(undefined, { day: "numeric", month: "long", year: "numeric" })}
                {item.prerelease && ` · ${tr("pre-release")}`}
              </span>
            </div>
            <h3 className="mt-2 text-lg font-bold tracking-[-0.01em] text-white">{item.title}</h3>
            <div className="mt-3 text-sm leading-relaxed text-soft">
              <Notes text={notesOf(item)} />
            </div>
          </article>
        )}
      </div>
      <div className="mt-4 flex items-center justify-between">
        <Button variant="ghost" size="sm" loading={loading} onClick={() => void load(true)}>
          <RefreshCw className="h-3.5 w-3.5" /> {tr("Refresh")}
        </Button>
        {item && (
          <Button size="sm" onClick={() => void openExternalUrl(item.url)}>
            {tr("View on GitHub")} <ArrowUpRight className="h-3.5 w-3.5" />
          </Button>
        )}
      </div>
    </Dialog>
  );
}

/** Release-note markdown: ## / ### headings, - lists, paragraphs, **bold**, `code`, [links](https://…). */
function Notes({ text }: { text: string }) {
  const out: ReactNode[] = [];
  let list: string[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length) out.push(<p key={out.length} className="my-2">{inline(para.join(" "))}</p>);
    if (list.length) out.push(<ul key={out.length} className="my-2 list-disc space-y-1.5 pl-5 marker:text-white/30">{list.map((l, i) => <li key={i}>{inline(l)}</li>)}</ul>);
    para = [];
    list = [];
  };
  for (const raw of text.split("\n")) {
    const line = raw.trimEnd();
    const h = /^(#{1,4})\s+(.*)$/.exec(line);
    const li = /^\s*[-*]\s+(.*)$/.exec(line);
    if (h) {
      flush();
      out.push(<h4 key={out.length} className="mb-1 mt-4 text-[13px] font-semibold uppercase tracking-[0.1em] text-white">{inline(h[2])}</h4>);
    } else if (li) {
      if (para.length) flush();
      list.push(li[1]);
    } else if (!line.trim()) {
      flush();
    } else if (list.length && /^\s{2,}/.test(raw)) {
      list[list.length - 1] += " " + line.trim();
    } else {
      if (list.length) flush();
      para.push(line.trim());
    }
  }
  flush();
  return <>{out}</>;
}

function inline(s: string): ReactNode[] {
  return s.split(/(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\(https?:\/\/[^)\s]+\))/).map((p, i) => {
    if (p.startsWith("**") && p.endsWith("**")) return <strong key={i} className="font-semibold text-white">{p.slice(2, -2)}</strong>;
    if (p.startsWith("`") && p.endsWith("`")) return <code key={i} className="rounded bg-white/[0.08] px-1 py-px font-mono text-[12px] text-white/85">{p.slice(1, -1)}</code>;
    const link = /^\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)$/.exec(p);
    if (link) {
      return (
        <button key={i} type="button" className="cursor-pointer text-cyan-300 underline-offset-2 hover:underline" onClick={() => void openExternalUrl(link[2])}>
          {link[1]}
        </button>
      );
    }
    return p;
  });
}

/** the browser preview: two real notes, shortened */
const SAMPLE: NewsFeed = {
  fetchedAt: "",
  stale: false,
  items: [
    {
      source: "launcher",
      label: "Launcher",
      tag: "v1.0.53",
      title: "FurrVI 1.0.53",
      publishedAt: new Date(Date.now() - 3600_000).toISOString(),
      body: "## FurrVI 1.0.53\n\n- **POTATO draws less at a distance.** Object and grass detail distance go to 0.25 on RTX 30-series PCs.\n- **The Hardware page shows your RAM speed**, and flags when it runs below its rating.",
      url: "https://github.com/furrVIco/furrVI-launcher/releases/tag/v1.0.53",
      prerelease: false,
    },
    {
      source: "astra",
      label: "ASTRA",
      tag: "v1.1.3",
      title: "FurrVI ASTRA v1.1.3",
      publishedAt: new Date(Date.now() - 26 * 3600_000).toISOString(),
      body: "## FurrVI ASTRA v1.1.3\n\nStability fixes from three open upstream larp PRs:\n\n- **#595:** fewer \"GPU device removed\" crashes.\n- **#553:** no more hang when the game looks up a tint that isn't there.\n- **#464:** ray-tracing barriers only where they're needed.",
      url: "https://github.com/furrVIco/furrVI-astra/releases/tag/v1.1.3",
      prerelease: false,
    },
  ],
};
