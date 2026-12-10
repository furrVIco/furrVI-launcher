// Form controls. Switch, Slider, Select and Segmented are Liquid Glass UI's (components/liquid-glass, kept as copied);
// Checkbox and Tooltip stay on Radix.
import * as RTooltip from "@radix-ui/react-tooltip";
import { Check, Info } from "lucide-react";
import { useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { cn } from "@/lib/cn";
import { Switch as GlassSwitch } from "@/components/liquid-glass/controls/Switch";
import { RangeSlider } from "@/components/liquid-glass/controls/RangeSlider";
import { GlassSelect } from "@/components/liquid-glass/glass-select";
import { GlassTabs } from "@/components/liquid-glass/glass-tabs";

import { tr } from "@/lib/i18n";

// The glass draws its fill from a real colour, not a CSS variable: read the theme's accent, again when the theme changes.
const readAccent = () => getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() || "#9a3cff";
let accent = typeof document === "undefined" ? "#9a3cff" : readAccent();
const accentListeners = new Set<() => void>();
if (typeof document !== "undefined") {
  new MutationObserver(() => {
    const next = readAccent();
    if (next !== accent) {
      accent = next;
      accentListeners.forEach((l) => l());
    }
  }).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "style", "class"] });
}
export function useAccent() {
  return useSyncExternalStore(
    (l) => {
      accentListeners.add(l);
      return () => accentListeners.delete(l);
    },
    () => accent,
  );
}

/** Calls `onChange` once the value has rested for a moment (or the pointer lets go), not on every step of a drag. */
function useSettled(onChange: (v: number) => void) {
  const timer = useRef<number | undefined>(undefined);
  const pending = useRef<number | null>(null);
  const latest = useRef(onChange);
  latest.current = onChange;
  const flush = () => {
    window.clearTimeout(timer.current);
    if (pending.current !== null) latest.current(pending.current);
    pending.current = null;
  };
  useEffect(() => flush, []);
  const push = (v: number) => {
    pending.current = v;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(flush, 250);
  };
  return { push, flush };
}

export function Switch({
  checked,
  onChange,
  disabled,
  label,
  accent = "brand",
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  label: string;
  accent?: "brand" | "cyan";
}) {
  const brand = useAccent();
  // the row says what the switch is: its own label stays for screen readers only
  return (
    <span className="inline-flex shrink-0 [&_label]:sr-only">
      <GlassSwitch checked={checked} onChange={onChange} disabled={disabled} label={tr(label)} color={accent === "cyan" ? "#22d3ee" : brand} size="md" />
    </span>
  );
}

/** A tickbox (on / off settings of the advanced list). */
export function Checkbox({ checked, onChange, disabled, label }: { checked: boolean; onChange: (v: boolean) => void; disabled?: boolean; label: string }) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={checked}
      aria-label={tr(label)}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cn(
        "grid h-6 w-6 shrink-0 cursor-pointer place-items-center rounded-md ring-1 ring-inset transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-white/60 disabled:cursor-not-allowed disabled:opacity-40",
        checked ? "bg-brand ring-transparent" : "bg-white/[0.06] ring-white/20 hover:bg-white/[0.12]",
      )}
    >
      {checked && <Check className="h-4 w-4 text-white" strokeWidth={3} />}
    </button>
  );
}

/** The glass slider with its own label hidden (the row names it); takes the width it is given. */
function GlassTrack({ value, onMove, onRelease, min, max, step, label, color }: { value: number; onMove: (v: number) => void; onRelease: () => void; min: number; max: number; step: number; label: string; color: string }) {
  return (
    <div className="min-w-0 flex-1 [&>*]:max-w-none [&>*>:first-child]:sr-only" onPointerUp={onRelease} onPointerCancel={onRelease} onKeyUp={onRelease}>
      <RangeSlider value={value} onChange={onMove} min={min} max={max} step={step} label={tr(label)} showValue={false} color={color} size="sm" />
    </div>
  );
}

export function Slider({
  value,
  onChange,
  min,
  max,
  step,
  disabled,
  label,
  format = (v) => String(v),
}: {
  value: number;
  onChange: (v: number) => void;
  min: number;
  max: number;
  step: number;
  disabled?: boolean;
  label: string;
  format?: (v: number) => string;
}) {
  const brand = useAccent();
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const settle = useSettled(onChange);

  return (
    <div className={cn("flex w-full items-center gap-4", disabled && "pointer-events-none opacity-40")} aria-disabled={disabled || undefined}>
      <GlassTrack
        value={draft}
        onMove={(v) => {
          setDraft(v);
          settle.push(v);
        }}
        onRelease={settle.flush}
        min={min}
        max={max}
        step={step}
        label={label}
        color={brand}
      />
      <span className="w-12 text-right text-[14px] font-medium tabular-nums text-strong">{format(draft)}</span>
    </div>
  );
}

/**
 * A slider whose number updates while sliding, plus a number box: click the number to type a value
 * (Enter or leaving the box takes it, Escape goes back). `empty` is shown while no value is set.
 */
export function SliderInput({
  value,
  onChange,
  min,
  max,
  step,
  disabled,
  label,
  empty,
  start,
  unit,
  format = (v) => String(v),
}: {
  value: number | null;
  onChange: (v: number) => void;
  min: number;
  max: number;
  step: number;
  disabled?: boolean;
  label: string;
  empty?: string;
  start?: number;
  unit?: string;
  format?: (v: number) => string;
}) {
  const brand = useAccent();
  const shown = value ?? start ?? min;
  const [draft, setDraft] = useState(shown);
  const [text, setText] = useState<string | null>(null);
  useEffect(() => setDraft(shown), [shown]);
  const settle = useSettled(onChange);
  const commitText = () => {
    if (text === null) return;
    const n = Number(text.replace(",", "."));
    setText(null);
    if (Number.isFinite(n)) onChange(Math.min(max, Math.max(min, n)));
  };

  return (
    <div className={cn("flex w-full items-center gap-3", disabled && "pointer-events-none opacity-40")} aria-disabled={disabled || undefined}>
      <GlassTrack
        value={draft}
        onMove={(v) => {
          setDraft(v);
          settle.push(v);
        }}
        onRelease={settle.flush}
        min={min}
        max={max}
        step={step}
        label={label}
        color={value === null ? "#6b6b73" : brand}
      />
      <input
        type="text"
        inputMode="decimal"
        aria-label={tr("{0} value", tr(label))}
        disabled={disabled}
        value={text ?? (value === null && draft === shown && empty ? tr(empty) : format(draft))}
        onFocus={(e) => {
          setText(String(value ?? draft));
          requestAnimationFrame(() => e.target.select());
        }}
        onChange={(e) => setText(e.target.value)}
        onBlur={commitText}
        onKeyDown={(e) => {
          if (e.key === "Enter") (e.target as HTMLInputElement).blur();
          if (e.key === "Escape") {
            setText(null);
            requestAnimationFrame(() => (e.target as HTMLInputElement).blur());
          }
        }}
        className="h-8 w-[84px] shrink-0 cursor-text rounded-lg bg-white/[0.06] px-2 text-right text-[14px] font-medium tabular-nums text-strong outline-none transition-colors hover:bg-white/[0.1] focus:bg-white/[0.1]"
      />
      {unit && <span className="w-8 shrink-0 text-2xs text-muted">{tr(unit)}</span>}
    </div>
  );
}

export interface SelectOption {
  value: string;
  label: string;
  disabled?: boolean;
  hint?: string;
  badge?: ReactNode;
}

export function Select({
  value,
  onChange,
  options,
  disabled,
  label,
  className,
}: {
  value: string;
  onChange: (v: string) => void;
  options: SelectOption[];
  disabled?: boolean;
  label: string;
  className?: string;
}) {
  // the row names it, so the glass select's own label is for screen readers only; `!w-*` beats its built-in width
  return (
    <GlassSelect
      label={tr(label)}
      value={value}
      onValueChange={(v) => v !== null && onChange(v)}
      disabled={disabled}
      options={options.map((o) => ({
        value: o.value,
        disabled: o.disabled,
        label: o.badge ? (
          <span className="inline-flex items-center gap-2">
            {tr(o.label)}
            {o.badge}
          </span>
        ) : (
          tr(o.label)
        ),
      }))}
      className={cn("!w-60 [&>:first-child]:sr-only", className)}
    />
  );
}

export function Segmented<T extends string>({
  value,
  onChange,
  options,
  disabled,
  label,
}: {
  value: T;
  onChange: (v: T) => void;
  options: { value: T; label: string; disabled?: boolean; title?: string }[];
  disabled?: boolean;
  label: string;
}) {
  // an option that cannot be picked here is left out rather than shown faded
  const shown = options.filter((o) => !o.disabled || o.value === value);
  return (
    <div className={cn("inline-flex", disabled && "pointer-events-none opacity-40")} aria-disabled={disabled || undefined}>
      <GlassTabs<T>
        aria-label={tr(label)}
        value={value}
        onValueChange={onChange}
        options={shown.map((o) => ({ value: o.value, label: tr(o.label) }))}
      />
    </div>
  );
}

export function TooltipProvider({ children }: { children: ReactNode }) {
  return <RTooltip.Provider delayDuration={250}>{tr(children)}</RTooltip.Provider>;
}

export function Tip({ content, children, side }: { content: ReactNode; children?: ReactNode; side?: "top" | "right" | "bottom" | "left" }) {
  return (
    <RTooltip.Root>
      <RTooltip.Trigger asChild>
        {children ?? (
          <button type="button" aria-label={tr("More information")} className="inline-flex cursor-help text-muted hover:text-soft">
            <Info className="h-3.5 w-3.5" />
          </button>
        )}
      </RTooltip.Trigger>
      <RTooltip.Portal>
        <RTooltip.Content
          side={side}
          sideOffset={side === "right" ? 10 : 6}
          className="z-50 max-w-xs rounded-xl bg-[#111113]/90 px-3 py-2 text-xs leading-relaxed text-soft shadow-[0_16px_40px_-16px_rgb(0_0_0/0.8)] ring-1 ring-white/10 backdrop-blur-2xl"
        >
          {tr(content)}
          <RTooltip.Arrow className="fill-[#111113]/90" />
        </RTooltip.Content>
      </RTooltip.Portal>
    </RTooltip.Root>
  );
}
