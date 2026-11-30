import { tr } from "@/lib/i18n";
export function gbFromMb(mb: number | null | undefined, digits = 0): string {
  if (mb == null) return tr("Unknown");
  return `${(mb / 1024).toFixed(digits)} GB`;
}

export function yesNo(v: boolean | null | undefined, yes = "Yes", no = "No"): string {
  if (v == null) return tr("Unknown");
  return v ? yes : no;
}

export function timeAgo(iso: string | null | undefined, now: Date = new Date()): string {
  if (!iso) return tr("never");
  const t = new Date(iso).getTime();
  if (Number.isNaN(t)) return tr("unknown");
  const s = Math.max(0, Math.round((now.getTime() - t) / 1000));
  if (s < 60) return tr("just now");
  const m = Math.round(s / 60);
  if (m < 60) return tr("{0} min ago", m);
  const h = Math.round(m / 60);
  if (h < 24) return tr("{0} h ago", h);
  const d = Math.round(h / 24);
  return d === 1 ? tr("1 day ago") : tr("{0} days ago", d);
}

export function tierLabel(t: "mid" | "high"): string {
  return t === "mid" ? "MID" : "HIGH";
}

export function fmtNum(v: number | null | undefined, digits = 1): string {
  return v == null ? "—" : v.toFixed(digits);
}

export function shortPath(p: string, keep = 3): string {
  const parts = p.split(/[\\/]/).filter(Boolean);
  if (parts.length <= keep + 1) return p;
  return `${parts[0]}\\…\\${parts.slice(-keep).join("\\")}`;
}
