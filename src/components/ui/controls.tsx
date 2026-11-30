// Form controls built on Radix primitives: Switch, Slider, Select, Segmented, Tooltip.
import * as RSwitch from "@radix-ui/react-switch";
import * as RSlider from "@radix-ui/react-slider";
import * as RSelect from "@radix-ui/react-select";
import * as RTooltip from "@radix-ui/react-tooltip";
import { Check, ChevronDown, Info } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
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
  return (
    <RSwitch.Root
      checked={checked}
      onCheckedChange={onChange}
      disabled={disabled}
      aria-label={tr(label)}
      className={cn(
        "relative h-6 w-11 shrink-0 cursor-pointer rounded-full bg-white/10 ring-1 ring-inset ring-white/10 transition-colors disabled:cursor-not-allowed disabled:opacity-40 data-[state=checked]:ring-transparent",
        accent === "brand" ? "data-[state=checked]:fv-gradient" : "data-[state=checked]:bg-cyan-400",
      )}
    >
      <RSwitch.Thumb className="block h-5 w-5 translate-x-0.5 rounded-full bg-white shadow-[0_1px_3px_rgb(0_0_0/0.35)] transition-transform duration-150 data-[state=checked]:translate-x-[22px]" />
    </RSwitch.Root>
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
        checked ? "fv-gradient ring-transparent" : "bg-white/[0.06] ring-white/20 hover:bg-white/[0.12]",
      )}
    >
      {checked && <Check className="h-4 w-4 text-white" strokeWidth={3} />}
    </button>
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
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);

  return (
    <div className={cn("flex w-full items-center gap-4", disabled && "opacity-40")}>
      <RSlider.Root
        className="relative flex h-5 w-full touch-none select-none items-center"
        value={[draft]}
        min={min}
        max={max}
        step={step}
        disabled={disabled}
        onValueChange={(v) => setDraft(v[0])}
        onValueCommit={(v) => onChange(v[0])}
        aria-label={tr(label)}
      >
        <RSlider.Track className="relative h-1.5 grow overflow-hidden rounded-full bg-white/10">
          <RSlider.Range className="fv-gradient absolute h-full rounded-full" />
        </RSlider.Track>
        <RSlider.Thumb className="block h-4 w-4 cursor-grab rounded-full bg-white shadow-[0_1px_4px_rgb(0_0_0/0.45)] focus:outline-none focus-visible:ring-2 focus-visible:ring-white/60 focus-visible:ring-offset-2 focus-visible:ring-offset-[#111113]" />
      </RSlider.Root>
      <span className="w-12 text-right text-[clamp(14px,1.45vh,16px)] font-medium tabular-nums text-strong">{format(draft)}</span>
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
  const shown = value ?? start ?? min;
  const [draft, setDraft] = useState(shown);
  const [text, setText] = useState<string | null>(null);
  useEffect(() => setDraft(shown), [shown]);
  const commitText = () => {
    if (text === null) return;
    const n = Number(text.replace(",", "."));
    setText(null);
    if (Number.isFinite(n)) onChange(Math.min(max, Math.max(min, n)));
  };

  return (
    <div className={cn("flex w-full items-center gap-3", disabled && "opacity-40")}>
      <RSlider.Root
        className="relative flex h-5 w-full touch-none select-none items-center"
        value={[draft]}
        min={min}
        max={max}
        step={step}
        disabled={disabled}
        onValueChange={(v) => setDraft(v[0])}
        onValueCommit={(v) => onChange(v[0])}
        aria-label={tr(label)}
      >
        <RSlider.Track className="relative h-1.5 grow overflow-hidden rounded-full bg-white/10">
          <RSlider.Range className={cn("absolute h-full rounded-full", value === null ? "bg-white/25" : "fv-gradient")} />
        </RSlider.Track>
        <RSlider.Thumb className="block h-4 w-4 cursor-grab rounded-full bg-white shadow-[0_1px_4px_rgb(0_0_0/0.45)] focus:outline-none focus-visible:ring-2 focus-visible:ring-white/60 focus-visible:ring-offset-2 focus-visible:ring-offset-[#111113]" />
      </RSlider.Root>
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
        className="h-8 w-[84px] shrink-0 cursor-text rounded-lg bg-white/[0.06] px-2 text-right text-[clamp(13px,1.35vh,15px)] font-medium tabular-nums text-strong ring-1 ring-inset ring-white/[0.1] outline-none transition-colors hover:bg-white/[0.1] focus:ring-white/40"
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
  const current = options.find((o) => o.value === value);
  return (
    <RSelect.Root value={value} onValueChange={onChange} disabled={disabled}>
      <RSelect.Trigger
        aria-label={tr(label)}
        className={cn(
          "inline-flex h-[clamp(40px,4.15vh,46px)] min-w-[clamp(190px,16vw,240px)] cursor-pointer items-center justify-between gap-2 rounded-full bg-white/[0.07] pl-[clamp(16px,1.6vh,20px)] pr-3 text-[clamp(14px,1.45vh,15.5px)] text-strong ring-1 ring-inset ring-white/[0.12] backdrop-blur-xl transition-colors hover:bg-white/[0.12] disabled:cursor-not-allowed disabled:opacity-40 data-[state=open]:bg-white/[0.12]",
          className,
        )}
      >
        <RSelect.Value>{current?.label ?? value}</RSelect.Value>
        <RSelect.Icon>
          <ChevronDown className="h-4 w-4 text-white/50" />
        </RSelect.Icon>
      </RSelect.Trigger>
      <RSelect.Portal>
        <RSelect.Content
          position="popper"
          sideOffset={6}
          className="z-50 min-w-[var(--radix-select-trigger-width)] overflow-hidden rounded-2xl bg-[#111113]/85 p-1.5 shadow-[0_24px_60px_-20px_rgb(0_0_0/0.85)] ring-1 ring-white/10 backdrop-blur-2xl"
        >
          <RSelect.Viewport>
            {options.map((o) => (
              <RSelect.Item
                key={o.value}
                value={o.value}
                disabled={o.disabled}
                className="relative flex cursor-pointer select-none items-center justify-between gap-3 rounded-xl py-[clamp(8px,1vh,10px)] pl-8 pr-3 text-[clamp(14px,1.45vh,15.5px)] text-soft outline-none data-[disabled]:cursor-not-allowed data-[highlighted]:bg-white/10 data-[highlighted]:text-strong data-[state=checked]:text-strong data-[disabled]:opacity-40"
              >
                <RSelect.ItemIndicator className="absolute left-2.5">
                  <Check className="h-3.5 w-3.5 text-white" />
                </RSelect.ItemIndicator>
                <div>
                  <RSelect.ItemText>{tr(o.label)}</RSelect.ItemText>
                  {o.hint && <div className="text-2xs text-muted">{tr(o.hint)}</div>}
                </div>
                {tr(o.badge)}
              </RSelect.Item>
            ))}
          </RSelect.Viewport>
        </RSelect.Content>
      </RSelect.Portal>
    </RSelect.Root>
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
  return (
    <div role="radiogroup" aria-label={tr(label)} className={cn("glass-tile inline-flex rounded-full p-1", disabled && "opacity-40")}>
      {options.map((o) => (
        <button
          key={o.value}
          role="radio"
          aria-checked={value === o.value}
          title={tr(o.title)}
          disabled={disabled || o.disabled}
          onClick={() => onChange(o.value)}
          className={cn(
            "h-[clamp(32px,3.4vh,38px)] cursor-pointer rounded-full px-[clamp(14px,1.5vh,18px)] text-[clamp(12px,1.3vh,14px)] font-medium tracking-[-0.005em] transition-colors disabled:cursor-not-allowed disabled:opacity-40",
            value === o.value ? "bg-white text-ink" : "text-soft hover:text-strong",
          )}
        >
          {tr(o.label)}
        </button>
      ))}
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
