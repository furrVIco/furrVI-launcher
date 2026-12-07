// Small building blocks: panels, badges, status dots, key/value rows, headings, states.
import { cva, type VariantProps } from "class-variance-authority";
import { useEffect, type ComponentType, type CSSProperties, type HTMLAttributes, type ReactNode } from "react";
import { AlertTriangle, CheckCircle2, CircleHelp, Info, Loader2, XCircle } from "lucide-react";
import { useApp } from "@/stores/app";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
export function Panel({ className, ...rest }: HTMLAttributes<HTMLDivElement>) {
  return <div className={cn("glass rounded-[20px] p-[clamp(20px,2.4vh,28px)]", className)} {...rest} />;
}

export function PanelTitle({ icon, title, hint, right }: { icon?: ReactNode; title: string; hint?: string; right?: ReactNode }) {
  return (
    <div className="mb-[clamp(12px,1.6vh,18px)] flex items-center justify-between gap-4">
      <div className="flex items-center gap-3">
        {icon && (
          <div className="flex h-[clamp(32px,3.7vh,40px)] w-[clamp(32px,3.7vh,40px)] shrink-0 items-center justify-center rounded-full bg-white/[0.06] text-white ring-1 ring-white/10">{tr(icon)}</div>
        )}
        <div>
          <h3 className="text-[clamp(15px,1.7vh,18px)] font-semibold tracking-[-0.015em] text-strong">{tr(title)}</h3>
          {hint && <p className="mt-0.5 text-[clamp(12px,1.25vh,13.5px)] text-muted">{tr(hint)}</p>}
        </div>
      </div>
      {tr(right)}
    </div>
  );
}

/** The website's uppercase micro label, used over each card or group. */
export function SectionLabel({ children, right, className }: { children: ReactNode; right?: ReactNode; className?: string }) {
  return (
    <div className={cn("mb-[clamp(12px,1.4vh,16px)] flex items-center justify-between gap-4", className)}>
      <p className="text-[12px] font-semibold uppercase leading-4 tracking-[0.14em] text-white/60 [text-shadow:0_1px_10px_rgb(0_0_0/0.6)]">{tr(children)}</p>
      {tr(right)}
    </div>
  );
}

const badge = cva("inline-flex items-center gap-1 whitespace-nowrap rounded-full px-2 py-0.5 text-[clamp(11px,1.05vh,12px)] font-semibold uppercase tracking-[0.08em] ring-1 ring-inset", {
  variants: {
    tone: {
      brand: "bg-brand/[0.1] text-brand-hi ring-brand/25",
      cyan: "bg-visual/[0.08] text-cyan-300 ring-visual/25",
      ok: "bg-ok/[0.07] text-ok ring-ok/20",
      warn: "bg-warn/[0.07] text-warn ring-warn/20",
      bad: "bg-bad/[0.07] text-bad ring-bad/20",
      muted: "bg-white/[0.05] text-white/60 ring-white/10",
    },
  },
  defaultVariants: { tone: "muted" },
});

export function Badge({ tone, className, title, children }: VariantProps<typeof badge> & { className?: string; title?: string; children: ReactNode }) {
  return (
    <span className={cn(badge({ tone }), className)} title={tr(title)}>
      {tr(children)}
    </span>
  );
}

export type Tone = "ok" | "warn" | "bad" | "muted" | "brand" | "cyan";

export function StatusDot({ tone, pulse }: { tone: Tone; pulse?: boolean }) {
  const color = {
    ok: "bg-ok",
    warn: "bg-warn",
    bad: "bg-bad",
    muted: "bg-white/25",
    brand: "bg-brand-hi",
    cyan: "bg-visual",
  }[tone];
  return <span className={cn("inline-block h-2 w-2 shrink-0 rounded-full", color, pulse && "animate-pulse-soft")} />;
}

export function StatusIcon({ status, className }: { status: "pass" | "ok" | "warn" | "fail" | "bad" | "unknown" | "loading"; className?: string }) {
  const c = cn("h-4 w-4 shrink-0", className);
  switch (status) {
    case "pass":
    case "ok":
      return <CheckCircle2 className={cn(c, "text-ok")} aria-label={tr("OK")} />;
    case "warn":
      return <AlertTriangle className={cn(c, "text-warn")} aria-label={tr("Warning")} />;
    case "fail":
    case "bad":
      return <XCircle className={cn(c, "text-bad")} aria-label={tr("Failed")} />;
    case "loading":
      return <Loader2 className={cn(c, "animate-spin text-white/70")} aria-label={tr("Working")} />;
    default:
      return <CircleHelp className={cn(c, "text-muted")} aria-label={tr("Unknown")} />;
  }
}

export function KV({ k, v, mono, tone }: { k: ReactNode; v: ReactNode; mono?: boolean; tone?: Tone }) {
  return (
    <div className="flex items-baseline justify-between gap-4 py-[clamp(6px,0.9vh,10px)] text-[clamp(14px,1.45vh,16px)]">
      <span className="shrink-0 text-muted">{tr(k)}</span>
      <span
        className={cn(
          "text-right text-strong",
          mono && "font-mono text-[clamp(12px,1.25vh,13.5px)]",
          tone === "ok" && "text-ok",
          tone === "warn" && "text-warn",
          tone === "bad" && "text-bad",
          tone === "muted" && "text-muted",
        )}
      >
        {tr(v)}
      </span>
    </div>
  );
}

/**
 * A length that follows the window the way the Launch page's do: `a` px in a 960x720 window, `b` px at 1448x1086,
 * linear in between and on up to a 1440px-tall window. min(100vh, 75vw) keeps a tall narrow window on the small sizes.
 */
function fluid(a: number, b: number) {
  const k = (b - a) / 366;
  const base = a - k * 720;
  return `clamp(${a}px, calc(min(100vh, 75vw) * ${k.toFixed(5)} + ${base.toFixed(2)}px), ${(base + k * 1440).toFixed(1)}px)`;
}

const HERO = {
  "--ph-min-h": fluid(180, 300),
  "--ph-pb": fluid(20, 34),
  "--ph-eyebrow": fluid(11, 13),
  "--ph-title": fluid(50, 84),
  "--ph-gap": fluid(10, 17),
  "--ph-lead": fluid(15, 18),
  "--ph-lead-w": fluid(480, 660),
  "--ph-actions-mt": fluid(16, 24),
} as CSSProperties;

/**
 * The page's hero, after the Launch page: eyebrow, a big title and one line of copy on the left over the art, with the
 * page's main actions as pills under it (where PLAY sits on Launch). The right side stays open for the characters.
 */
export function PageHeader({
  eyebrow,
  title,
  description,
  right,
  image = "/assets/hero-bg.webp",
  compact,
}: {
  /** no tall hero space above the title (pages with little in the header) */
  compact?: boolean;
  eyebrow?: string;
  title: string;
  description?: ReactNode;
  right?: ReactNode;
  image?: string;
}) {
  // The header draws no picture of its own: each page's art becomes the window backdrop behind everything.
  const setBackdrop = useApp((s) => s.setBackdrop);
  useEffect(() => setBackdrop(image), [image, setBackdrop]);

  return (
    <header style={HERO} className={cn("flex shrink-0 flex-col items-start justify-end pb-[var(--ph-pb)] [text-shadow:0_1px_18px_rgb(0_0_0/0.35)]", !compact && "min-h-[var(--ph-min-h)]")}>
      {eyebrow && <p className="text-[length:var(--ph-eyebrow)] font-semibold uppercase leading-none tracking-[0.14em] text-white/75">{tr(eyebrow)}</p>}
      <h1 className="-ml-[0.04em] mt-[var(--ph-gap)] text-[length:var(--ph-title)] font-semibold leading-[0.92] tracking-[-0.045em] text-white">{tr(title)}</h1>
      {description && <p className="mt-[var(--ph-gap)] max-w-[var(--ph-lead-w)] text-[length:var(--ph-lead)] leading-relaxed text-white/70">{tr(description)}</p>}
      {right && <div className="mt-[var(--ph-actions-mt)] flex flex-wrap items-center gap-3 [text-shadow:none]">{tr(right)}</div>}
    </header>
  );
}

/** Pill tabs for a hero's actions (Settings' sections, Graphics/Hardware, Tools/Saves): the chosen one is the white pill. */
export function PageTabs<T extends string>({
  tabs,
  value,
  onChange,
  label,
}: {
  tabs: { id: T; label: string; icon?: ComponentType<{ className?: string }> }[];
  value: T;
  onChange: (id: T) => void;
  label: string;
}) {
  return (
    <div role="group" aria-label={tr(label)} className="flex gap-1 rounded-full bg-[rgb(var(--shade)/0.45)] p-1.5 ring-1 ring-inset ring-white/[0.12] backdrop-blur-xl">
      {tabs.map((t) => (
        <button
          key={t.id}
          type="button"
          onClick={() => onChange(t.id)}
          aria-pressed={value === t.id}
          className={cn(
            "flex h-[clamp(40px,4.6vh,52px)] cursor-pointer items-center gap-2 rounded-full px-[clamp(18px,2.1vh,26px)] text-[clamp(14px,1.55vh,17px)] font-medium tracking-[-0.01em] transition-colors",
            value === t.id ? "bg-white text-ink" : "text-white/65 hover:text-white",
          )}
        >
          {t.icon && <t.icon className="h-[clamp(16px,1.6vh,18px)] w-[clamp(16px,1.6vh,18px)]" />} {tr(t.label)}
        </button>
      ))}
    </div>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return (
    <div
      className={cn(
        "animate-shimmer rounded-lg bg-[linear-gradient(90deg,rgb(255_255_255/0.04),rgb(255_255_255/0.09),rgb(255_255_255/0.04))] bg-[length:200%_100%]",
        className,
      )}
    />
  );
}

export function Spinner({ label }: { label?: string }) {
  return (
    <div className="flex items-center gap-2 text-sm text-muted">
      <Loader2 className="h-4 w-4 animate-spin text-white/70" />
      {tr(label)}
    </div>
  );
}

export function ErrorState({ title, detail, action }: { title: string; detail?: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-start gap-3 rounded-[20px] bg-bad/[0.06] p-5 ring-1 ring-inset ring-bad/20 backdrop-blur-xl">
      <div className="flex items-center gap-2 font-medium text-bad">
        <XCircle className="h-4 w-4" />
        {tr(title)}
      </div>
      {detail && <p className="selectable whitespace-pre-wrap text-sm text-soft">{tr(detail)}</p>}
      {tr(action)}
    </div>
  );
}

export function Callout({ tone = "warn", icon, children, className }: { tone?: "warn" | "info" | "bad" | "ok"; icon?: ReactNode; children: ReactNode; className?: string }) {
  const styles = {
    warn: "bg-warn/[0.06] ring-warn/20 text-warn",
    info: "bg-white/[0.045] ring-white/[0.08] text-white/60",
    bad: "bg-bad/[0.06] ring-bad/20 text-bad",
    ok: "bg-ok/[0.06] ring-ok/20 text-ok",
  }[tone];
  return (
    <div className={cn("flex gap-3 rounded-2xl p-[clamp(14px,1.55vh,18px)] text-[clamp(14px,1.4vh,15px)] ring-1 ring-inset", styles, className)}>
      <div className="mt-0.5 shrink-0">{icon ?? (tone === "info" ? <Info className="h-4 w-4" /> : <AlertTriangle className="h-4 w-4" />)}</div>
      <div className="text-soft">{tr(children)}</div>
    </div>
  );
}
