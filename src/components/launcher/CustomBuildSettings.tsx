import { useEffect, useMemo, useState } from "react";
import { ChevronDown, RotateCcw, Search } from "lucide-react";
import type { BuildSetting, BuildSettings } from "@/types/api";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { Select } from "@/components/ui/controls";
import { Spinner } from "@/components/ui/primitives";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
const DEFAULT = "__build_default__";
const EMPTY = "__empty__";
const GROUPS: { id: BuildSetting["group"]; title: string; note: string }[] = [
  { id: "menu", title: "This build's menu", note: "The settings its in-game menu offers." },
  { id: "preset", title: "Presets", note: "Flags FurrVI knows from MID and HIGH that this build also reads." },
  { id: "detected", title: "Other flags this build reads", note: "Found in its source. Set a value only if you know what it does; empty uses the build's default." },
];

const nice = (s: string) => (s === s.toUpperCase() ? s.charAt(0) + s.slice(1).toLowerCase() : s);

/** A custom build's settings, found in its own source (any fork), applied at its next launch. */
export function CustomBuildSettings({ id, name, open, onOpenChange }: { id: string; name: string; open: boolean; onOpenChange: (o: boolean) => void }) {
  const toast = useApp((s) => s.toast);
  const [data, setData] = useState<BuildSettings | null>(null);
  const [values, setValues] = useState<Record<string, string>>({});
  const [filter, setFilter] = useState("");
  const [showOther, setShowOther] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!open) return;
    setData(null);
    setFilter("");
    setShowOther(false);
    api
      .customSettings(id)
      .then((d) => {
        setData(d);
        setValues(d.values);
      })
      .catch((e) => toast({ kind: "error", title: tr("Could not read the build's settings"), body: String(e instanceof Error ? e.message : e) }));
  }, [open, id, toast]);

  const f = filter.trim().toLowerCase();
  const match = (s: BuildSetting) => !f || s.label.toLowerCase().includes(f) || s.var.toLowerCase().includes(f);
  const groups = useMemo(() => GROUPS.map((g) => ({ ...g, rows: (data?.settings ?? []).filter((s) => s.group === g.id) })).filter((g) => g.rows.length > 0), [data]);
  const changed = Object.keys(values).length;
  const set = (v: string, value: string | null) =>
    setValues((cur) => {
      const next = { ...cur };
      if (value == null) delete next[v];
      else next[v] = value;
      return next;
    });

  const save = async () => {
    setSaving(true);
    try {
      await api.customSaveSettings(id, values);
      toast({ kind: "ok", title: tr("{0} settings saved", name), body: tr("They apply at the build's next launch.") });
      onOpenChange(false);
    } catch (e) {
      toast({ kind: "error", title: tr("Settings not saved"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setSaving(false);
    }
  };

  const row = (s: BuildSetting) => (
    <div key={s.var} className="flex items-center justify-between gap-4 rounded-lg px-2 py-1.5 hover:bg-white/[0.03]">
      <div className="min-w-0">
        <div className="text-sm text-strong">
          {nice(s.label)}
          {s.var in values && <span className="ml-2 text-2xs text-brand-hi">{tr("changed")}</span>}
          {!s.read && (
            <span className="ml-2 rounded-full bg-warn/15 px-2 py-0.5 text-2xs text-warn ring-1 ring-warn/30" title={tr("This build's game executable doesn't read this variable: only the fork's own launch script does, so FurrVI can't apply it.")}>{tr("Not read by the game exe")}</span>
          )}
        </div>
        <div className="truncate text-2xs text-muted" title={s.hint ?? s.var}>
          <span className="font-mono">{tr(s.var)}</span>
          {s.hint && <span> · {tr(s.hint)}</span>}
        </div>
      </div>
      {s.kind === "text" ? (
        <input
          value={values[s.var] ?? ""}
          onChange={(e) => set(s.var, e.target.value === "" ? null : e.target.value)}
          placeholder={tr("Build default")}
          spellCheck={false}
          className="h-9 w-[190px] shrink-0 rounded-full bg-white/[0.06] px-4 font-mono text-xs text-strong ring-1 ring-white/10 outline-none placeholder:text-muted focus:ring-brand/50"
        />
      ) : (
        <Select
          label={tr(s.label)}
          className="min-w-[190px]"
          value={s.var in values ? values[s.var] || EMPTY : DEFAULT}
          onChange={(v) => set(s.var, v === DEFAULT ? null : v === EMPTY ? "" : v)}
          options={[{ value: DEFAULT, label: tr("Build default") }, ...s.options.map((o) => ({ value: o.value === "" ? EMPTY : o.value, label: nice(o.label) }))]}
        />
      )}
    </div>
  );

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={`${name} settings`}
      description={data ? tr("Found in the build's source (it reads {0} VICTORY_ flags). Applied when FurrVI launches it.", data.flagsRead) : tr("Reading the build's source…")}
      wide
      footer={
        data && data.settings.length > 0 ? (
          <>
            <Button variant="ghost" disabled={!changed} onClick={() => setValues({})}>
              <RotateCcw className="h-4 w-4" />{" "}{tr("All build defaults")}</Button>
            <Button variant="primary" loading={saving} onClick={() => void save()}>{tr("Save")}</Button>
          </>
        ) : undefined
      }
    >
      {!data ? (
        <Spinner label={tr("Reading the build's settings…")} />
      ) : data.settings.length === 0 ? (
        <p className="text-sm text-muted">{tr("FurrVI found no settings in this build's source, so it runs with its own defaults.")}</p>
      ) : (
        <div className="space-y-3">
          <label className="flex h-9 items-center gap-2 rounded-full bg-white/[0.06] px-4 ring-1 ring-white/10 focus-within:ring-brand/50">
            <Search className="h-4 w-4 text-muted" />
            <input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder={tr("Search {0} settings", data.settings.length)} className="w-full bg-transparent text-sm text-strong outline-none placeholder:text-muted" />
          </label>
          <div className="max-h-[55vh] space-y-4 overflow-auto pr-1">
            {groups.map((g) => {
              const rows = g.rows.filter(match);
              const collapsible = g.id === "detected";
              const expanded = !collapsible || showOther || !!f;
              if (!rows.length) return null;
              return (
                <section key={g.id}>
                  <button
                    type="button"
                    disabled={!collapsible}
                    onClick={() => setShowOther((o) => !o)}
                    className={cn("mb-1 flex w-full items-center justify-between px-2 text-left", collapsible && "cursor-pointer")}
                  >
                    <span>
                      <span className="text-2xs font-semibold uppercase tracking-widest text-soft">
                        {tr(g.title)} · {tr(rows.length)}
                      </span>
                      <span className="block text-2xs text-muted">{tr(g.note)}</span>
                    </span>
                    {collapsible && <ChevronDown className={cn("h-4 w-4 text-muted transition-transform", expanded && "rotate-180")} />}
                  </button>
                  {expanded && rows.map(row)}
                </section>
              );
            })}
          </div>
          {data.source && <div className="truncate font-mono text-2xs text-muted" title={tr(data.source)}>{tr("Menu read from {0}", tr(data.source))}</div>}
        </div>
      )}
    </Dialog>
  );
}
