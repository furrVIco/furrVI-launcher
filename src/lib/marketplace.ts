// The Marketplace catalog, fetched from Supabase (public.market_items, supabase/migrations/20261207010000_marketplace.sql).
// Anyone can read it; only the dashboard can change it. Items without pictures get a cover the launcher draws from
// their colours and monogram.
import { AUTH_UNAVAILABLE, supabase } from "@/lib/supabase";

export type MarketCategory = "vehicles" | "emotes" | "clothing" | "mods";

export interface MarketItem {
  id: string;
  name: string;
  /** what the item is, in a line */
  tagline: string;
  category: MarketCategory;
  /** the make or the series, shown small above the name */
  brand: string;
  tags: string[];
  version: string;
  sizeMb: number;
  /** ISO date of the last update */
  updated: string;
  downloads: number;
  author: string;
  /** cover colours: the main glow and the light streaks */
  colors: [string, string];
  /** the big lettering on the cover */
  monogram: string;
  description: string;
  includes: string[];
  /** the builds it works with */
  builds: string[];
  featured?: boolean;
  /** in-game shots, the first one the cover (the drawn cover when there are none) */
  images?: string[];
  /** the point of the cover shot to centre on, "x% y%" of the picture (the car's middle) */
  focus?: string;
  /** how far the cover zooms in on `focus` (1 = the whole shot), so the car fills more of it with the scene still around it */
  zoom?: number;
  /** the pack the launcher downloads and patches the game with (private storage bucket market-packs); none = not
   * downloadable yet */
  pack?: { path: string; sha256: string; size: number };
}

export const CATEGORIES: { id: MarketCategory; label: string }[] = [
  { id: "vehicles", label: "Vehicles" },
  { id: "clothing", label: "Clothing" },
  { id: "emotes", label: "Emotes" },
  { id: "mods", label: "Mods" },
];

/** A row of public.market_items, as Supabase returns it. */
interface MarketRow {
  id: string;
  name: string;
  tagline: string;
  category: string;
  brand: string;
  tags: string[] | null;
  version: string;
  size_mb: number;
  updated: string;
  downloads: number;
  author: string;
  colors: string[] | null;
  monogram: string;
  description: string;
  includes: string[] | null;
  builds: string[] | null;
  featured: boolean;
  images: string[] | null;
  focus: string | null;
  zoom: number | null;
  pack?: string | null;
  pack_sha256?: string | null;
  pack_size?: number | null;
}

const isCategory = (c: string): c is MarketCategory => CATEGORIES.some((x) => x.id === c);

function fromRow(r: MarketRow): MarketItem | null {
  if (!isCategory(r.category)) return null; // a category this launcher doesn't know yet: skip it
  const [a = "#7c5cff", b = "#b221aa"] = r.colors ?? [];
  return {
    id: r.id,
    name: r.name,
    tagline: r.tagline,
    category: r.category,
    brand: r.brand,
    tags: r.tags ?? [],
    version: r.version,
    sizeMb: downloadMb(r),
    updated: r.updated,
    downloads: r.downloads,
    author: r.author,
    colors: [a, b],
    monogram: r.monogram,
    description: r.description,
    includes: r.includes ?? [],
    builds: r.builds ?? [],
    featured: r.featured,
    images: r.images?.length ? r.images : undefined,
    focus: r.focus ?? undefined,
    zoom: r.zoom && r.zoom > 1 ? Math.min(r.zoom, 3) : undefined,
    pack: r.pack ? { path: r.pack, sha256: r.pack_sha256 ?? "", size: r.pack_size ?? 0 } : undefined,
  };
}

/** Every published item, in the catalog's order. */
export async function fetchMarket(): Promise<MarketItem[]> {
  if (!supabase) throw new Error(AUTH_UNAVAILABLE ?? "The marketplace isn't available in this copy of FurrVI.");
  const { data, error } = await supabase.from("market_items").select("*").order("sort").order("name");
  if (error) throw new Error(error.message);
  return ((data ?? []) as MarketRow[]).flatMap((r) => fromRow(r) ?? []);
}

/**
 * What Install downloads, in MB: the pack's real size. size_mb only when it is far bigger than the pack, which is a
 * pack that fetches its files itself (Menyoo's holds 1 KB of settings, then the launcher downloads its 80 MB release).
 */
export function downloadMb(r: Pick<MarketRow, "size_mb" | "pack_size">): number {
  const pack = r.pack_size ? r.pack_size / 1048576 : 0;
  return pack && r.size_mb <= pack * 4 + 5 ? pack : r.size_mb;
}

export function formatSize(mb: number): string {
  if (mb >= 1000) return `${(mb / 1024).toFixed(1)} GB`;
  if (mb >= 10) return `${Math.round(mb)} MB`;
  if (mb >= 1) return `${mb.toFixed(1)} MB`;
  return `${Math.max(1, Math.round(mb * 1024))} KB`;
}

export function formatCount(n: number): string {
  return n >= 1000 ? `${(n / 1000).toFixed(n >= 10000 ? 0 : 1)}k` : String(n);
}
