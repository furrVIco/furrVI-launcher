import { useState } from "react";
import { ChevronDown, RotateCcw, Settings2 } from "lucide-react";
import type { AdvancedSettings, Tier } from "@/types/api";
import { useApp } from "@/stores/app";
import { useLaunchPlan } from "@/hooks";
import { Badge, Callout, Panel, PanelTitle } from "@/components/ui/primitives";
import { Checkbox, Select, SliderInput } from "@/components/ui/controls";
import { Button } from "@/components/ui/button";
import { SettingRow } from "@/components/settings/SettingRow";
import { tierLabel } from "@/lib/format";
import { cn } from "@/lib/cn";
import {
  apply,
  applyPreset,
  boolValue,
  emptyAdvanced,
  enumValue,
  GROUPS,
  isChanged,
  itemsFor,
  numberValue,
  PRESETS,
  reset,
  type Item,
} from "@/lib/buildSettings";

import { tr } from "@/lib/i18n";

/**
 * The game's own graphics options and the host's switches for one build, beyond the basic settings above.
 * Tickboxes for on / off, dropdowns for the known values, sliders with a number box for counts. Only what was
 * changed goes to the build at launch (-SettingsFile).
 */
export function BuildSettings({ tier }: { tier: Tier | "custom" }) {
  const adv = useApp((s) => s.config!.advanced?.[tier]);
  const update = useApp((s) => s.update);
  const { plan } = useLaunchPlan(tier === "custom" ? "mid" : tier);
  const [open, setOpen] = useState<Record<string, boolean>>({ detail: true });
  // custom builds: the game's own settings.xml options (their host switches are in each build's gear)
  const items = tier === "custom" ? itemsFor("mid").filter((i) => i.target === "game") : itemsFor(tier);
  const changed = items.filter((i) => isChanged(adv, i)).length;
  const old = tier === "custom" ? undefined : plan?.checks.find((c) => c.id === "advanced-settings" && !c.ok);
  const label = tier === "custom" ? "custom builds" : tierLabel(tier);

  const edit = (fn: (a: AdvancedSettings) => void) =>
    update((c) => {
      c.advanced ??= { mid: emptyAdvanced(), high: emptyAdvanced() };
      const a = (c.advanced[tier] ??= emptyAdvanced());
      a.game ??= {};
      a.env ??= {};
      fn(a);
    });

  return (
    <Panel className="mt-[clamp(16px,1.8vh,24px)]">
      <PanelTitle
        icon={<Settings2 className="h-4 w-4" />}
        title={tier === "custom" ? tr("Game settings") : tr("Game and host settings")}
        hint={tier === "custom"
          ? tr("The game's own graphics options, written into each custom build's settings.xml at launch. Only what you change is sent. Host switches are per build, in its gear.")
          : tr("Passed to {0} at each launch. Only what you change is sent; everything else keeps the build's default.", label)}
        right={
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-2xs text-muted">{tr("Preset")}</span>
            {PRESETS.map((p) => (
              <Button key={p.id} size="sm" variant="ghost" title={tr(p.hint)} onClick={() => edit((a) => applyPreset(a, p))}>
                {tr(p.label)}
              </Button>
            ))}
            <span aria-hidden className="mx-1 h-6 w-px bg-white/15" />
            <Button size="sm" variant="ghost" disabled={!changed} onClick={() => edit((a) => items.forEach((i) => isChanged(a, i) && reset(a, i)))}>
              <RotateCcw className="h-3.5 w-3.5" /> {tr("Reset all")}
            </Button>
          </div>
        }
      />
      {old && <Callout className="mb-3">{tr("Your {0} build is older than these settings: they apply once it is updated (Settings → Updates).", label)}</Callout>}
      <div className="grid items-start gap-x-8 @min-[1000px]:grid-cols-2">
        {GROUPS.map((g) => {
          const list = items.filter((i) => i.group === g.id);
          if (!list.length) return null;
          const n = list.filter((i) => isChanged(adv, i)).length;
          const isOpen = !!open[g.id];
          return (
            <section key={g.id} className="border-t border-white/[0.07] py-1 first:border-t-0 @min-[1000px]:[&:nth-child(2)]:border-t-0">
              <button
                type="button"
                aria-expanded={isOpen}
                onClick={() => setOpen((o) => ({ ...o, [g.id]: !o[g.id] }))}
                className="flex w-full cursor-pointer items-center justify-between gap-3 py-3 text-left"
              >
                <span className="flex items-center gap-2">
                  <span className="text-[clamp(14px,1.5vh,16px)] font-semibold text-strong">{tr(g.title)}</span>
                  <span className="text-2xs text-muted">{tr(g.hint)}</span>
                  {n > 0 && <Badge tone="cyan">{tr("{0} changed", n)}</Badge>}
                </span>
                <ChevronDown className={cn("h-4 w-4 text-white/50 transition-transform", isOpen && "rotate-180")} />
              </button>
              {isOpen && (
                <div className="pb-2">
                  {list.map((item) => (
                    <Row key={item.key} item={item} adv={adv} edit={edit} />
                  ))}
                </div>
              )}
            </section>
          );
        })}
      </div>
    </Panel>
  );
}

function Row({ item, adv, edit }: { item: Item; adv: AdvancedSettings | undefined; edit: (fn: (a: AdvancedSettings) => void) => void }) {
  const changed = isChanged(adv, item);
  const set = (v: boolean | string | number | null) => edit((a) => apply(a, item, v));
  let control;
  if (item.kind === "bool") {
    control = <Checkbox label={item.title} checked={boolValue(adv, item)} onChange={set} />;
  } else if (item.kind === "enum") {
    control = <Select label={item.title} value={enumValue(adv, item)} onChange={set} options={item.options.map((o) => ({ value: o.value, label: o.label }))} className="min-w-[170px]" />;
  } else {
    const fmt = (v: number) => item.label?.(v) ?? (item.decimals ? String(Math.round(v * 100) / 100) : String(Math.round(v)));
    control = (
      <div className="w-[clamp(230px,22vw,300px)]">
        <SliderInput label={item.title} value={numberValue(adv, item)} onChange={set} min={item.min} max={item.max} step={item.step} start={item.start} empty="Auto" unit={item.unit} format={fmt} />
      </div>
    );
  }
  return (
    <SettingRow
      title={item.title}
      tip={item.tip}
      tags={item.experimental ? <Badge tone="brand" className="normal-case tracking-normal">{tr("Experimental")}</Badge> : undefined}
      control={
        <div className="flex items-center gap-2">
          {control}
          <button
            type="button"
            aria-label={tr("Reset {0}", tr(item.title))}
            title={tr("Back to the default")}
            disabled={!changed}
            onClick={() => edit((a) => reset(a, item))}
            className="grid h-7 w-7 shrink-0 cursor-pointer place-items-center rounded-full text-white/60 transition-colors hover:bg-white/10 hover:text-white disabled:invisible"
          >
            <RotateCcw className="h-3.5 w-3.5" />
          </button>
        </div>
      }
    />
  );
}
