// The settings layout every build's options share (ASTRA's): cards of short rows, each a name and a control at a
// fixed width, the explanation kept in the row's tooltip.
import { Switch } from "@/components/ui/controls";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

export function Group({ title, right, children }: { title: string; right?: React.ReactNode; children: React.ReactNode }) {
  return (
    <section className="rounded-2xl bg-white/[0.03] px-4 py-3 ring-1 ring-white/[0.06]">
      <div className="mb-1 flex items-center justify-between gap-3">
        <h3 className="label-micro text-white/50">{tr(title)}</h3>
        {right}
      </div>
      <div className="divide-y divide-white/[0.05]">{children}</div>
    </section>
  );
}

/** A setting: its name, and the control at a fixed width; the explanation is the row's tooltip. */
export function Row({ label, hint, strong, children }: { label: React.ReactNode; hint?: string; strong?: boolean; children: React.ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4 py-1.5" title={hint ? tr(hint) : undefined}>
      <span className={cn("min-w-0 text-[13px]", strong ? "text-strong" : "text-soft")}>{typeof label === "string" ? tr(label) : label}</span>
      <div className="w-[min(240px,55%)] shrink-0">{children}</div>
    </div>
  );
}

export function Toggle({ label, hint, checked, onChange }: { label: string; hint?: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <div className="flex items-center justify-between gap-4 py-2" title={hint ? tr(hint) : undefined}>
      <span className="text-[13px] text-soft">{tr(label)}</span>
      <Switch checked={checked} onChange={onChange} label={label} />
    </div>
  );
}

/** A wide field (paths) under its label. */
export function Stacked({ label, hint, children }: { label: string; hint?: string; children: React.ReactNode }) {
  return (
    <label className="block py-2" title={hint ? tr(hint) : undefined}>
      <span className="mb-1 block text-[12px] text-muted">{tr(label)}</span>
      {children}
    </label>
  );
}

