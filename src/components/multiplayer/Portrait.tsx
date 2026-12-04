// A character's portrait, rendered from the game's own model (FurrVI-mp\portraits\<model>.webp); loaded once and
// cached, only when it scrolls into view. Initials while it isn't rendered yet.
import { useEffect, useRef, useState } from "react";
import { api, isTauri } from "@/services/api";
import { cn } from "@/lib/cn";

const cache = new Map<string, string | null>();
const pending = new Map<string, Promise<string | null>>();

function load(model: string): Promise<string | null> {
  if (cache.has(model)) return Promise.resolve(cache.get(model) ?? null);
  let p = pending.get(model);
  if (!p) {
    p = (isTauri ? api.mpPortrait(model) : Promise.resolve(null))
      .catch(() => null)
      .then((url) => {
        cache.set(model, url);
        pending.delete(model);
        return url;
      });
    pending.set(model, p);
  }
  return p;
}

/** Forget a model's cached "no portrait yet", so a newly rendered one is picked up. */
export function refreshPortraits() {
  for (const [k, v] of cache) if (v === null) cache.delete(k);
}

export function Portrait({ model, name, className, eager }: { model: string; name: string; className?: string; eager?: boolean }) {
  const [url, setUrl] = useState<string | null>(cache.get(model) ?? null);
  const el = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let alive = true;
    if (!model) {
      setUrl(null);
      return;
    }
    const go = () => void load(model).then((u) => alive && setUrl(u));
    if (eager || !el.current || typeof IntersectionObserver === "undefined") {
      go();
      return () => {
        alive = false;
      };
    }
    const io = new IntersectionObserver((es) => {
      if (es.some((e) => e.isIntersecting)) {
        io.disconnect();
        go();
      }
    });
    io.observe(el.current);
    return () => {
      alive = false;
      io.disconnect();
    };
  }, [model, eager]);

  const initials = name
    .split(/\s+/)
    .map((w) => w[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();
  return (
    <div ref={el} className={cn("relative overflow-hidden bg-gradient-to-b from-white/[0.08] to-white/[0.02]", className)}>
      {url ? (
        <img src={url} alt={name} draggable={false} className="h-full w-full object-cover" />
      ) : (
        <div className="flex h-full w-full items-center justify-center text-[clamp(16px,2.2vh,26px)] font-semibold tracking-tight text-white/25">{initials || "?"}</div>
      )}
    </div>
  );
}
