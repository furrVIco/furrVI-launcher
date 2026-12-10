import { useCallback, useEffect, useMemo, useRef, useState, type ComponentType, type ReactNode } from "react";
import {
  AlertTriangle,
  Braces,
  Car,
  ChevronDown,
  ChevronUp,
  CircleCheck,
  Clock,
  Coins,
  Database,
  Globe,
  Heart,
  Landmark,
  Map as MapIcon,
  MapPin,
  Mars,
  Package,
  RefreshCw,
  Save,
  Search,
  Shield,
  Sparkles,
  Venus,
  Wallet,
} from "lucide-react";
import type { SaveCharacter, SaveEditorState, SaveEditRequest, SaveItem, SaveLocation, SavePlace, SaveStatRow } from "@/types/api";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import { Callout, Spinner } from "@/components/ui/primitives";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/controls";
import { GlassTabs } from "@/components/liquid-glass/glass-tabs";
import { Dialog } from "@/components/ui/dialog";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

const usd = (n: number) => `$${Math.round(n).toLocaleString("en-US")}`;
const who = (c: number) => (c === 1 ? "Lucia" : "Jason");
type Tab = "money" | "world" | "character" | "inventory" | "stats" | "advanced";
type Icon = ComponentType<{ className?: string }>;
const TIERS = ["Standard", "Silver", "Gold", "Black"];
const GROWTH = ["Health capacity", "Stamina capacity", "Melee stamina capacity", "Focus capacity"];

// ---- building blocks ------------------------------------------------------------------------------

/** Lucia (female) or Jason (male). */
function CharIcon({ c, className }: { c: number; className?: string }) {
  const I = c === 1 ? Venus : Mars;
  return <I className={cn("h-4 w-4 text-brand-hi", className)} />;
}

function IconBox({ icon: I, className }: { icon: Icon; className?: string }) {
  return (
    <div className={cn("flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-brand/15 text-brand-hi ring-1 ring-inset ring-brand/25", className)}>
      <I className="h-[18px] w-[18px]" />
    </div>
  );
}

function Card({ icon, title, hint, right, children, className }: { icon?: Icon; title: string; hint?: ReactNode; right?: ReactNode; children?: ReactNode; className?: string }) {
  return (
    <section className={cn("rounded-2xl bg-[#0e0c12]/80 p-5 ring-1 ring-inset ring-white/[0.08] backdrop-blur-xl", className)}>
      <header className="mb-4 flex items-start gap-3.5">
        {icon && <IconBox icon={icon} />}
        <div className="min-w-0 flex-1">
          <h3 className="text-[17px] font-semibold tracking-[-0.01em] text-strong">{tr(title)}</h3>
          {hint && <p className="mt-0.5 text-[12.5px] leading-snug text-muted">{typeof hint === "string" ? tr(hint) : hint}</p>}
        </div>
        {right}
      </header>
      {children}
    </section>
  );
}

/** A number box with up/down arrows. */
function Stepper({ value, onChange, min = 0, max, step = 1, decimals = 0, label, className, disabled }: { value: number; onChange: (v: number) => void; min?: number; max?: number; step?: number; decimals?: number; label: string; className?: string; disabled?: boolean }) {
  const show = (v: number) => (decimals ? String(Math.round(v * 10 ** decimals) / 10 ** decimals) : String(v));
  const [text, setText] = useState(show(value));
  useEffect(() => setText(show(value)), [value]); // eslint-disable-line react-hooks/exhaustive-deps
  const clamp = (n: number) => {
    const r = decimals ? Math.round(n * 10 ** decimals) / 10 ** decimals : Math.round(n);
    return Math.min(max ?? Infinity, Math.max(min, r));
  };
  const commit = (s: string) => {
    const n = Number(s.replace(/[,$\s]/g, ""));
    if (!Number.isFinite(n)) return setText(show(value));
    const v = clamp(n);
    setText(show(v));
    if (v !== value) onChange(v);
  };
  const bump = (d: number) => onChange(clamp(value + d * step));
  return (
    <div className={cn("flex h-10 w-[150px] items-center rounded-xl bg-black/30 ring-1 ring-inset ring-white/[0.12] focus-within:ring-brand/60", disabled && "pointer-events-none opacity-45", className)}>
      <input
        aria-label={tr(label)}
        inputMode="decimal"
        disabled={disabled}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={(e) => commit(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit((e.target as HTMLInputElement).value);
          if (e.key === "ArrowUp") {
            e.preventDefault();
            bump(1);
          }
          if (e.key === "ArrowDown") {
            e.preventDefault();
            bump(-1);
          }
        }}
        className="h-full w-full min-w-0 bg-transparent pl-3.5 font-mono text-[14px] text-strong"
        style={{ outline: "none" }}
      />
      <div className="mr-1.5 flex flex-col text-white/45">
        <button type="button" tabIndex={-1} aria-label={tr("More")} onClick={() => bump(1)} className="cursor-pointer leading-none hover:text-white">
          <ChevronUp className="h-3.5 w-3.5" />
        </button>
        <button type="button" tabIndex={-1} aria-label={tr("Less")} onClick={() => bump(-1)} className="cursor-pointer leading-none hover:text-white">
          <ChevronDown className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
}

function MaxButton({ onClick, disabled, children = "Max" }: { onClick: () => void; disabled?: boolean; children?: string }) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className="h-10 shrink-0 cursor-pointer rounded-xl bg-white/[0.06] px-4 text-[13px] font-medium text-strong ring-1 ring-inset ring-white/[0.12] transition-colors hover:bg-white/[0.11] disabled:cursor-default disabled:opacity-40"
    >
      {tr(children)}
    </button>
  );
}

function Bar({ value, max, label }: { value: number; max: number; label?: string }) {
  const pct = max > 0 ? Math.max(0, Math.min(100, (value / max) * 100)) : 0;
  return (
    <div className="flex items-center gap-4">
      <div className="h-2 flex-1 overflow-hidden rounded-full bg-white/[0.08]">
        <div className="h-full rounded-full bg-brand transition-[width] duration-300" style={{ width: `${pct}%` }} />
      </div>
      <span className="w-[92px] text-right font-mono text-[12px] text-soft">{label ?? `${value} / ${max}`}</span>
    </div>
  );
}

function Chip({ on, onClick, children, title }: { on?: boolean; onClick: () => void; children: ReactNode; title?: string }) {
  return (
    <button
      type="button"
      title={title}
      onClick={onClick}
      className={cn(
        "h-8 shrink-0 cursor-pointer rounded-lg px-3 text-[12px] font-medium ring-1 ring-inset transition-colors",
        on ? "bg-brand/20 text-strong ring-brand/50" : "bg-white/[0.04] text-soft ring-white/[0.1] hover:bg-white/[0.09] hover:text-strong",
      )}
    >
      {children}
    </button>
  );
}

/** One labelled row of a card: icon, label and hint on the left, controls on the right. */
function Line({ icon: I, label, hint, children, edited }: { icon?: Icon; label: string; hint?: ReactNode; children: ReactNode; edited?: boolean }) {
  return (
    <div className="grid items-center gap-x-6 gap-y-2 border-t border-white/[0.06] py-4 first:border-0 first:pt-1 @min-[760px]:grid-cols-[minmax(190px,0.8fr)_minmax(300px,1.6fr)]">
      <div className="flex items-start gap-3">
        {I && <I className="mt-0.5 h-[18px] w-[18px] shrink-0 text-brand-hi" />}
        <div>
          <div className="flex items-center gap-2 text-[14px] font-medium text-strong">
            {tr(label)}
            {edited && <span className="h-1.5 w-1.5 rounded-full bg-brand" title={tr("Edited")} />}
          </div>
          {hint && <div className="mt-0.5 text-[12px] leading-snug text-muted">{typeof hint === "string" ? tr(hint) : hint}</div>}
        </div>
      </div>
      <div className="min-w-0">{children}</div>
    </div>
  );
}

function Tabs({ value, onChange, tabs }: { value: Tab; onChange: (t: Tab) => void; tabs: { id: Tab; label: string }[] }) {
  return (
    <GlassTabs<Tab>
      aria-label={tr("Editor sections")}
      className="self-start"
      size="lg"
      value={value}
      onValueChange={onChange}
      options={tabs.map((t) => ({ value: t.id, label: tr(t.label) }))}
    />
  );
}

// ---- the draft --------------------------------------------------------------------------------------

interface CharDraft {
  meter: number;
  skills: number;
  growth: number[];
  profile: number;
}
interface StatDraft {
  group: string;
  row: number;
  old: string;
  value: string;
  label: string;
}
interface Draft {
  bankTier: number;
  bank: number;
  savings: number;
  cash: Record<number, number>;
  hour: number;
  minute: number;
  health: number;
  armour: number;
  pos: [number, number, number] | null;
  revealMap: boolean;
  chars: Record<number, CharDraft>;
  items: Record<string, number>;
  stats: Record<string, StatDraft>;
  raw: { section: string; path: string[]; value: string }[];
}

const itemKey = (i: { character: number; item: string }) => `${i.character}:${i.item}`;
const round1 = (n: number) => Math.round(n * 10) / 10;

function draftOf(s: SaveEditorState): Draft {
  return {
    bankTier: Math.max(1, TIERS.indexOf(s.bank?.tier ?? "Standard") + 1),
    bank: s.bank?.value ?? 0,
    savings: s.savings?.value ?? 0,
    cash: Object.fromEntries(s.cash.map((c) => [c.character, c.value])),
    hour: s.world?.hour ?? 0,
    minute: s.world?.minute ?? 0,
    health: round1(s.world?.health ?? 0),
    armour: round1(s.world?.armour ?? 0),
    pos: s.position ? [s.position.x, s.position.y, s.position.z] : null,
    revealMap: false,
    chars: Object.fromEntries(s.characters.map((c) => [c.character, { meter: c.meter, skills: c.skills, growth: [...c.growth], profile: Math.round(c.profile * 100) / 100 }])),
    items: Object.fromEntries([...s.items, ...s.missingItems].map((i) => [itemKey(i), i.value])),
    stats: {},
    raw: [],
  };
}

function requestOf(s: SaveEditorState, d: Draft, b: Draft): SaveEditRequest {
  const r: SaveEditRequest = {};
  if (s.bank && d.bankTier > b.bankTier) r.bankTier = d.bankTier;
  if (s.bank && d.bank !== b.bank) r.bank = d.bank;
  if (s.savings && d.savings !== b.savings) r.savings = d.savings;
  const cash = s.cash.filter((c) => d.cash[c.character] !== c.value).map((c) => ({ character: c.character, value: d.cash[c.character] }));
  if (cash.length) r.cash = cash;
  if (s.world && (d.hour !== b.hour || d.minute !== b.minute)) {
    r.hour = d.hour;
    r.minute = d.minute;
  }
  if (s.world && d.health !== b.health) r.health = d.health;
  if (s.world && d.armour !== b.armour) r.armour = d.armour;
  if (d.pos && b.pos && d.pos.some((v, i) => v !== b.pos![i])) r.teleport = d.pos;
  if (d.revealMap) r.revealMap = true;
  const chars: NonNullable<SaveEditRequest["characters"]> = [];
  for (const c of s.characters) {
    const x = d.chars[c.character];
    const y = b.chars[c.character];
    const e: NonNullable<SaveEditRequest["characters"]>[number] = { character: c.character };
    if (x.meter !== y.meter) e.meter = x.meter;
    if (x.skills !== y.skills) e.skills = x.skills;
    if (x.growth.some((g, i) => g !== y.growth[i])) e.growth = x.growth.map((g, i) => (g !== y.growth[i] ? g : null));
    if (x.profile !== y.profile) e.profile = x.profile;
    if (Object.keys(e).length > 1) chars.push(e);
  }
  if (chars.length) r.characters = chars;
  const items = Object.entries(d.items)
    .filter(([k, v]) => v !== b.items[k])
    .map(([k, v]) => ({ character: Number(k.split(":")[0]), item: k.split(":")[1], value: v }));
  if (items.length) r.items = items;
  const stats = Object.values(d.stats).filter((x) => x.value !== x.old);
  if (stats.length) r.stats = stats.map(({ group, row, old, value }) => ({ group, row, old, value }));
  if (d.raw.length) r.raw = d.raw;
  return r;
}

function describe(r: SaveEditRequest, s: SaveEditorState, d: Draft): string[] {
  const out: string[] = [];
  if (r.bankTier) out.push(`Buck Me limit → ${TIERS[r.bankTier - 1]} (${usd(s.bank!.boxes[r.bankTier - 1].limitWith)})`);
  if (r.bank != null) out.push(`Buck Me balance → ${usd(r.bank)}`);
  if (r.savings != null) out.push(`Family Savings → ${usd(r.savings)}`);
  for (const c of r.cash ?? []) out.push(`${who(c.character)}'s cash → ${usd(c.value)}`);
  if (r.hour != null) out.push(`Time of day → ${String(r.hour).padStart(2, "0")}:${String(r.minute).padStart(2, "0")}`);
  if (r.health != null) out.push(`Health → ${r.health}`);
  if (r.armour != null) out.push(`Armour → ${r.armour}`);
  if (r.teleport) out.push(`Load-in position → ${r.teleport.map((v) => v.toFixed(1)).join(", ")}`);
  if (r.revealMap) out.push("Reveal the whole map");
  for (const c of r.characters ?? []) {
    const parts = [c.meter != null && `meter ${c.meter}`, c.skills != null && `skills ${c.skills}`, c.growth && `capacities ${c.growth.map((g) => g ?? "–").join("/")}`, c.profile != null && `profile ${c.profile}`].filter(Boolean);
    out.push(`${who(c.character)}: ${parts.join(", ")}`);
  }
  const items = r.items ?? [];
  if (items.length) {
    const added = items.filter((i) => i.value > 0 && s.missingItems.some((m) => itemKey(m) === itemKey(i))).length;
    out.push(`${items.length} item amount${items.length === 1 ? "" : "s"}${added ? ` (${added} added)` : ""}`);
  }
  for (const x of Object.values(d.stats).filter((x) => x.value !== x.old)) out.push(`Stat ${x.label} → ${x.value}`);
  for (const x of r.raw ?? []) out.push(`${x.section} ${x.path.join(" / ")} → ${x.value}`);
  return out;
}

// ---- the editor -------------------------------------------------------------------------------------

/** The Editor tab of Saves: edit one story save, signed the way the game writes it. */
export function SaveEditor({ locations }: { locations: SaveLocation[] }) {
  const toast = useApp((s) => s.toast);
  const running = useApp((s) => s.runtime?.running ?? false);
  const usable = locations.filter((l) => l.importable && l.slots.some((s) => s.kind === "save"));
  const [loc, setLoc] = useState(() => usable.find((l) => l.id === "astra")?.id ?? usable[0]?.id ?? "");
  const slots = useMemo(() => locations.find((l) => l.id === loc)?.slots.filter((s) => s.kind === "save") ?? [], [locations, loc]);
  const [slot, setSlot] = useState("");
  const [state, setState] = useState<SaveEditorState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [base, setBase] = useState<Draft | null>(null);
  const [tab, setTab] = useState<Tab>("money");
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const err = (e: unknown) => String(e instanceof Error ? e.message : e);

  useEffect(() => {
    const newest = [...slots].sort((a, b) => (b.modified ?? "").localeCompare(a.modified ?? ""))[0];
    setSlot((cur) => (slots.some((s) => s.folder === cur) ? cur : (newest?.folder ?? "")));
  }, [slots]);

  const load = useCallback(async () => {
    if (!loc || !slot) return;
    setLoading(true);
    setError(null);
    try {
      const s = await api.saveEditorOpen(loc, slot);
      setState(s);
      const d = draftOf(s);
      setDraft(d);
      setBase(d);
    } catch (e) {
      setState(null);
      setError(err(e));
    } finally {
      setLoading(false);
    }
  }, [loc, slot]);
  useEffect(() => void load(), [load]);

  const req = state && draft && base ? requestOf(state, draft, base) : {};
  const changes = state && draft ? describe(req, state, draft) : [];
  const set = useCallback((p: Partial<Draft>) => setDraft((d) => (d ? { ...d, ...p } : d)), []);

  const apply = async () => {
    setBusy(true);
    try {
      const r = await api.saveEditorApply(loc, slot, req);
      toast({ kind: "ok", title: tr("Save edited: revision {0}", tr(r.revision)), body: tr("{0} changes. The saves were backed up first.", tr(r.changes.length)) });
      setConfirm(false);
      await load();
    } catch (e) {
      toast({ kind: "error", title: tr("The save was not changed"), body: err(e) });
    } finally {
      setBusy(false);
    }
  };

  if (!usable.length) return <Callout tone="info">{tr("No build has a story save yet. Play once, then come back.")}</Callout>;

  const slotLabel = (s: (typeof slots)[number]) => {
    const n = /^SARC0*(\d+)/.exec(s.folder)?.[1];
    return s.label && !/^SARC/.test(s.label) ? s.label : n ? `Save slot ${n}` : s.folder;
  };

  return (
    <div className="@container space-y-4">
      {running && <Callout>{tr("Close the game to edit saves: it writes its save files while it runs.")}</Callout>}

      <div className="flex flex-wrap items-center gap-3">
        <Select label="Build" value={loc} onChange={setLoc} className="rounded-xl" options={usable.map((l) => ({ value: l.id, label: l.label }))} />
        <Select label="Save" value={slot} onChange={setSlot} className="rounded-xl" options={slots.map((s) => ({ value: s.folder, label: slotLabel(s) }))} />
        <button type="button" title={tr("Read the save again")} onClick={() => void load()} className="flex h-10 w-10 cursor-pointer items-center justify-center rounded-xl text-soft hover:bg-white/[0.06] hover:text-strong">
          <RefreshCw className={cn("h-[18px] w-[18px]", loading && "animate-spin")} />
        </button>
      </div>

      {error && <Callout tone="bad">{tr(error)}</Callout>}
      {!state && !error && <Spinner label={tr("Reading the save…")} />}

      {state && draft && base && (
        <>
          <div className="flex flex-wrap items-center gap-x-6 gap-y-3 rounded-2xl bg-[#0e0c12]/80 bg-gradient-to-r from-brand/[0.14] to-transparent px-5 py-4 ring-1 ring-inset ring-brand/35 backdrop-blur-xl">
            <IconBox icon={Car} className="h-11 w-11" />
            <div className="min-w-0 flex-1">
              <div className="truncate text-[18px] font-semibold tracking-[-0.01em] text-strong">{state.title || state.slot}</div>
              <div className="text-[12.5px] text-muted">
                {state.savedAt ? new Date(state.savedAt).toLocaleString() : "—"} • {tr("revision {0}", tr(state.revision))}
              </div>
            </div>
            <div className="text-center">
              <div className="text-[18px] font-semibold text-strong">{state.completion.toFixed(2)}%</div>
              <div className="text-[11.5px] text-muted">{tr("Completion")}</div>
            </div>
            <span aria-hidden className="h-10 w-px bg-white/10" />
            <div
              className={cn("flex items-center gap-1.5 text-[13.5px] font-medium", state.canWrite ? "text-emerald-300" : "text-amber-300")}
              title={state.canWrite ? tr("The save's signature checks out: edits are signed the way the game writes them.") : (state.writeBlocker ?? "")}
            >
              {state.canWrite ? <CircleCheck className="h-[18px] w-[18px]" /> : <AlertTriangle className="h-[18px] w-[18px]" />}
              {state.canWrite ? tr("Verified") : tr("Read only")}
            </div>
            <button
              type="button"
              disabled={!changes.length || !state.canWrite || running}
              onClick={() => setConfirm(true)}
              className="flex h-11 cursor-pointer items-center gap-2 rounded-xl bg-brand px-5 text-[14px] font-semibold text-white shadow-[0_10px_30px_-12px_var(--color-brand)] transition-[filter,opacity] hover:brightness-110 disabled:cursor-default disabled:opacity-45"
            >
              <Save className="h-[18px] w-[18px]" />
              {changes.length ? tr("Save {0} change{1}", tr(changes.length), changes.length === 1 ? "" : "s") : tr("Save changes")}
            </button>
          </div>
          {state.writeBlocker && <Callout>{tr(state.writeBlocker)}</Callout>}

          <Tabs
            value={tab}
            onChange={setTab}
            tabs={[
              { id: "money", label: "Money" },
              { id: "world", label: "World" },
              { id: "character", label: "Character" },
              { id: "inventory", label: "Inventory" },
              { id: "stats", label: "Stats" },
              { id: "advanced", label: "Advanced" },
            ]}
          />

          {tab === "money" && <MoneyTab state={state} draft={draft} base={base} set={set} />}
          {tab === "world" && <WorldTab state={state} draft={draft} base={base} set={set} loc={loc} slot={slot} />}
          {tab === "character" && <CharacterTab state={state} draft={draft} base={base} set={set} />}
          {tab === "inventory" && <InventoryTab state={state} draft={draft} base={base} set={set} />}
          {tab === "stats" && <StatsTab loc={loc} slot={slot} state={state} draft={draft} set={set} />}
          {tab === "advanced" && <AdvancedTab loc={loc} slot={slot} state={state} pending={draft.raw} onAdd={(r) => set({ raw: [...draft.raw, r] })} onClear={() => set({ raw: [] })} />}

          <Dialog
            open={confirm}
            onOpenChange={(o) => !o && setConfirm(false)}
            title={tr("Write these changes?")}
            description={tr("{0} · {1}", state.title || state.slot, locations.find((l) => l.id === loc)?.label ?? loc)}
            footer={
              <>
                <Button variant="ghost" onClick={() => setConfirm(false)}>
                  {tr("Cancel")}
                </Button>
                <Button variant="primary" loading={busy} disabled={running} onClick={() => void apply()}>
                  <Save className="h-4 w-4" /> {tr("Write save")}
                </Button>
              </>
            }
          >
            <ul className="max-h-[40vh] space-y-1.5 overflow-auto text-[13px] text-strong">
              {changes.map((c) => (
                <li key={c} className="flex gap-2">
                  <span className="text-brand-hi">•</span> {tr(c)}
                </li>
              ))}
            </ul>
            <p className="mt-4 text-xs text-muted">{tr("The build's saves are backed up first (Backups on the Manage tab). The edit is signed, read back and checked, then becomes the slot's next revision, so the game loads it next time.")}</p>
          </Dialog>
        </>
      )}
    </div>
  );
}

interface TabProps {
  state: SaveEditorState;
  draft: Draft;
  base: Draft;
  set: (p: Partial<Draft>) => void;
}

// ---- Money ------------------------------------------------------------------------------------------

function MoneyTab({ state, draft, base, set }: TabProps) {
  const bank = state.bank;
  const tierLimit = bank ? (bank.boxes[draft.bankTier - 1]?.limitWith ?? bank.limit) : 0;
  const bankMax = bank ? Math.max(bank.limit, tierLimit) : 0;
  return (
    <div className="grid items-start gap-4 @min-[900px]:grid-cols-[1.45fr_1fr]">
      <Card icon={Database} title="Buck Me" hint="Checking. The limit is the money boxes the account holds, one per tier.">
        {!bank ? (
          <p className="text-xs text-muted">{tr("This save has no Buck Me account yet.")}</p>
        ) : (
          <>
            <div className="mb-5 grid grid-cols-2 gap-2.5 @min-[560px]:grid-cols-4">
              {bank.boxes.map((b, i) => {
                const on = i < draft.bankTier;
                const was = b.status === "active";
                return (
                  <button
                    key={b.label}
                    type="button"
                    disabled={was || bank.extraRows > 0}
                    onClick={() => set({ bankTier: i + 1 > base.bankTier ? i + 1 : base.bankTier })}
                    title={was ? tr("Buck Me holds this box") : b.status === "spare" ? tr("The save holds this box elsewhere: it is moved into Buck Me") : tr("This box is added to Buck Me")}
                    className={cn(
                      "rounded-xl px-3.5 py-3 text-left ring-1 ring-inset transition-colors disabled:cursor-default",
                      on ? "bg-brand/[0.12] ring-brand/55" : "cursor-pointer bg-white/[0.03] ring-white/[0.1] hover:bg-white/[0.07]",
                    )}
                  >
                    <div className="text-[13.5px] font-semibold text-strong">{tr(b.label)}</div>
                    <div className="font-mono text-[12.5px] text-soft">{usd(b.limitWith)}</div>
                  </button>
                );
              })}
            </div>
            <div className="flex flex-wrap items-center gap-4">
              <div className="flex-1">
                <div className="flex items-center gap-2 text-[14px] font-medium text-strong">
                  {tr("Balance")}
                  {(draft.bank !== base.bank || draft.bankTier !== base.bankTier) && <span className="h-1.5 w-1.5 rounded-full bg-brand" />}
                </div>
                <div className="text-[12px] text-muted">{tr("Limit {0}", usd(bankMax))}</div>
              </div>
              <Stepper label="Buck Me balance" className="w-[160px]" value={draft.bank} max={bankMax} step={1000} onChange={(v) => set({ bank: v })} />
              <MaxButton onClick={() => set({ bank: bankMax })} disabled={draft.bank === bankMax} />
            </div>
            {bank.extraRows > 0 && (
              <div className="mt-4 flex items-start gap-3 rounded-xl bg-amber-400/[0.07] px-4 py-3 text-[13px] text-amber-100/90 ring-1 ring-inset ring-amber-400/35">
                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-300" />
                {tr("Buck Me holds {0} extra money stacks the game doesn't spend; FurrVI leaves this bank alone.", tr(bank.extraRows))}
              </div>
            )}
          </>
        )}
      </Card>

      <div className="space-y-4">
        <Card icon={Landmark} title="Family Savings" hint="Up to $2,000,000; the boxes it needs are added.">
          {state.savings ? (
            <div className="flex items-center gap-3">
              <span className="flex-1 text-[14px] font-medium text-strong">{tr("Balance")}</span>
              <Stepper label="Family Savings" value={draft.savings} max={state.savings.max} step={1000} onChange={(v) => set({ savings: v })} />
              <MaxButton onClick={() => set({ savings: state.savings!.max })} disabled={draft.savings === state.savings.max} />
            </div>
          ) : (
            <p className="text-xs text-muted">{tr("This save has no Family Savings yet.")}</p>
          )}
        </Card>
        <Card icon={Wallet} title="Cash" hint="What each character carries. The wallet holds up to $20,000.">
          <div className="space-y-2.5">
            {state.cash.map((c) => (
              <div key={c.character} className="flex items-center gap-3">
                <CharIcon c={c.character} />
                <span className="flex-1 text-[14px] font-medium text-strong">{tr(c.label)}</span>
                <Stepper label={`${c.label} cash`} value={draft.cash[c.character]} max={c.max} step={100} onChange={(v) => set({ cash: { ...draft.cash, [c.character]: v } })} />
                <MaxButton onClick={() => set({ cash: { ...draft.cash, [c.character]: c.max } })} disabled={draft.cash[c.character] === c.max} />
              </div>
            ))}
          </div>
        </Card>
        <p className="px-1 text-[12px] text-muted">{tr("Money edits also update the money stats and the newest bank ledger entry, so the phone, the stats screen and Buck Me agree.")}</p>
      </div>
    </div>
  );
}

// ---- World ------------------------------------------------------------------------------------------

const PRESETS: [string, number, number][] = [
  ["Morning", 8, 0],
  ["Noon", 12, 0],
  ["Evening", 18, 0],
  ["Night", 23, 0],
];

function WorldTab({ state, draft, base, set, loc, slot }: TabProps & { loc: string; slot: string }) {
  const w = state.world;
  const [places, setPlaces] = useState<SavePlace[] | null>(null);
  useEffect(() => {
    void api.saveEditorPlaces(loc).then(setPlaces, () => setPlaces([]));
  }, [loc]);
  const pos = draft.pos;
  const others = (places ?? []).filter((p) => p.slot !== slot);
  return (
    <div className="space-y-4">
      <Card icon={Globe} title="World" hint="Where the save picks up. The date and the game's timers stay as they are.">
        {!w ? (
          <p className="text-xs text-muted">{tr("This save's world data isn't shaped as expected.")}</p>
        ) : (
          <div>
            <Line icon={Clock} label="Time of day" edited={draft.hour !== base.hour || draft.minute !== base.minute}>
              <div className="flex flex-wrap items-center gap-2">
                <Stepper label="Hour" className="w-[74px]" value={draft.hour} min={0} max={23} onChange={(v) => set({ hour: v })} />
                <span className="text-muted">:</span>
                <Stepper label="Minute" className="w-[74px]" value={draft.minute} min={0} max={59} onChange={(v) => set({ minute: v })} />
                <div className="ml-auto flex flex-wrap gap-1.5">
                  {PRESETS.map(([l, h, m]) => (
                    <Chip key={l} on={draft.hour === h && draft.minute === m} onClick={() => set({ hour: h, minute: m })}>
                      {tr(l)}
                    </Chip>
                  ))}
                </div>
              </div>
            </Line>
            <Line icon={Heart} label="Health" hint="Up to 250 (the game's overpowered health)" edited={draft.health !== base.health}>
              <div className="space-y-2.5">
                <div className="flex items-center justify-between gap-3">
                  <Stepper label="Health" value={draft.health} min={1} max={w.healthMax} step={1} decimals={1} onChange={(v) => set({ health: v })} />
                  <MaxButton onClick={() => set({ health: w.healthMax })} disabled={draft.health === w.healthMax} />
                </div>
                <Bar value={draft.health} max={w.healthMax} />
              </div>
            </Line>
            <Line icon={Shield} label="Armour" hint={w.armourMax > 0 ? tr("{0} of {1}", tr(round1(w.armour)), tr(round1(w.armourMax))) : "The saved outfits have no armour parts."} edited={draft.armour !== base.armour}>
              <div className="space-y-2.5">
                <div className="flex items-center justify-between gap-3">
                  <Stepper label="Armour" value={draft.armour} min={0} max={w.armourMax} step={5} decimals={1} disabled={w.armourMax <= 0} onChange={(v) => set({ armour: v })} />
                  <MaxButton onClick={() => set({ armour: w.armourMax })} disabled={w.armourMax <= 0 || draft.armour === w.armourMax} />
                </div>
                <Bar value={draft.armour} max={w.armourMax} />
              </div>
            </Line>
          </div>
        )}
      </Card>

      <div className="grid items-start gap-4 @min-[900px]:grid-cols-[1.3fr_1fr]">
        <Card
          icon={MapPin}
          title="Load-in position"
          hint={state.position ? tr("Where {0} stands when the save loads (world metres: east, north, up). Only the character the save was made as has one.", who(state.position.character)) : "This save keeps no player position."}
        >
          {pos && base.pos && (
            <>
              <div className="flex flex-wrap items-center gap-2.5">
                {(["East (x)", "North (y)", "Up (z)"] as const).map((l, i) => (
                  <label key={l} className="flex items-center gap-2 text-[12px] text-muted">
                    {tr(l)}
                    <Stepper
                      label={l}
                      className="w-[130px]"
                      value={pos[i]}
                      min={i === 2 ? -100 : -12000}
                      max={i === 2 ? 1500 : 12000}
                      step={i === 2 ? 1 : 10}
                      decimals={2}
                      onChange={(v) => set({ pos: pos.map((p, k) => (k === i ? v : p)) as [number, number, number] })}
                    />
                  </label>
                ))}
                {pos.some((v, i) => v !== base.pos![i]) && (
                  <button type="button" onClick={() => set({ pos: base.pos })} className="cursor-pointer text-[12px] text-soft underline-offset-2 hover:underline">
                    {tr("Reset")}
                  </button>
                )}
              </div>
              <div className="mt-4">
                <div className="mb-2 text-[11.5px] font-medium uppercase tracking-[0.12em] text-white/45">{tr("Places from this build's saves")}</div>
                {places == null ? (
                  <Spinner />
                ) : (
                  <div className="flex flex-wrap gap-1.5">
                    {others.map((p) => (
                      <Chip key={p.slot} on={pos[0] === p.x && pos[1] === p.y && pos[2] === p.z} title={`${p.x.toFixed(1)}, ${p.y.toFixed(1)}, ${p.z.toFixed(1)}`} onClick={() => set({ pos: [p.x, p.y, p.z] })}>
                        <span className="inline-flex items-center gap-1.5">
                          <CharIcon c={p.character} className="h-3.5 w-3.5" />
                          {p.label}
                        </span>
                      </Chip>
                    ))}
                    {!others.length && <span className="text-[12px] text-muted">{tr("No other saves in this build.")}</span>}
                  </div>
                )}
              </div>
              <p className="mt-3 text-[11.5px] text-muted">{tr("A point inside a building or under the ground can leave the player stuck: the safest spots are where one of your saves already stood.")}</p>
            </>
          )}
        </Card>

        <Card icon={MapIcon} title="Map" hint="The fog of war over Leonida.">
          {state.map ? (
            <div className="space-y-3">
              <div>
                <div className="mb-1.5 text-[12.5px] text-soft">{tr("Regions uncovered")}</div>
                <Bar value={draft.revealMap ? state.map.total : state.map.revealed} max={state.map.total} />
              </div>
              <div>
                <div className="mb-1.5 text-[12.5px] text-soft">{tr("Named regions visited")}</div>
                <Bar value={draft.revealMap ? state.map.visitedTotal : state.map.visited} max={state.map.visitedTotal} />
              </div>
              <div className="flex items-center justify-between gap-3 pt-1">
                <span className="text-[12px] text-muted">{tr("Adds every region the save lacks, as a save with the whole map uncovered lists them, and marks each named region visited.")}</span>
                <Chip on={draft.revealMap} onClick={() => set({ revealMap: !draft.revealMap })}>
                  {draft.revealMap ? tr("Will reveal") : tr("Reveal all")}
                </Chip>
              </div>
            </div>
          ) : (
            <p className="text-xs text-muted">{tr("This save's map data isn't shaped as expected.")}</p>
          )}
        </Card>
      </div>
    </div>
  );
}

// ---- Character --------------------------------------------------------------------------------------

function CharacterTab({ state, draft, base, set }: TabProps) {
  if (!state.characters.length) return <Callout tone="info">{tr("This save's character attributes aren't shaped as expected.")}</Callout>;
  const edit = (c: number, p: Partial<CharDraft>) => set({ chars: { ...draft.chars, [c]: { ...draft.chars[c], ...p } } });
  return (
    <div className="grid items-start gap-4 @min-[1000px]:grid-cols-2">
      {state.characters.map((c: SaveCharacter) => {
        const d = draft.chars[c.character];
        const b = base.chars[c.character];
        const level = (label: string, hint: string, icon: Icon, v: number, bv: number, max: number, min: number, on: (v: number) => void) => (
          <Line icon={icon} label={label} hint={hint} edited={v !== bv}>
            <div className="space-y-2.5">
              <div className="flex items-center justify-between gap-3">
                <Stepper label={label} value={v} min={min} max={max} onChange={on} />
                <MaxButton onClick={() => on(max)} disabled={v === max} />
              </div>
              <Bar value={v} max={max} />
            </div>
          </Line>
        );
        return (
          <Card key={c.character} icon={c.character === 1 ? Venus : Mars} title={c.label} hint="Abilities and skills as the save keeps them.">
            {level("Special meter", "The special ability's charge, 0 to 100", Sparkles, d.meter, b.meter, 100, 0, (v) => edit(c.character, { meter: v }))}
            {level("Skills", "The skills the game raises together, 1 to 99", Sparkles, d.skills, b.skills, 99, 1, (v) => edit(c.character, { skills: v }))}
            {GROWTH.map((g, i) => (
              <div key={g}>{level(g, "The bar's length, 0 to 100 (experimental)", Heart, d.growth[i], b.growth[i], 100, 0, (v) => edit(c.character, { growth: d.growth.map((x, k) => (k === i ? v : x)) }))}</div>
            ))}
            <Line icon={Shield} label="Criminal profile" hint="-100 to 4. On a PS5, +4 read as Professional and about -25 as Hardened (experimental)" edited={d.profile !== b.profile}>
              <div className="flex flex-wrap items-center gap-2">
                <Stepper label="Criminal profile" value={d.profile} min={-100} max={4} step={0.25} decimals={2} onChange={(v) => edit(c.character, { profile: v })} />
                <Chip on={d.profile === 4} onClick={() => edit(c.character, { profile: 4 })}>
                  {tr("Professional")}
                </Chip>
                <Chip on={d.profile === -25} onClick={() => edit(c.character, { profile: -25 })}>
                  {tr("Hardened")}
                </Chip>
              </div>
            </Line>
          </Card>
        );
      })}
    </div>
  );
}

// ---- Inventory --------------------------------------------------------------------------------------

type Bulk = "all" | "ammo" | "consumable" | "everything";

function AmountCell({ item, value, onChange, missing }: { item: SaveItem; value: number; onChange: (v: number) => void; missing?: boolean }) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const commit = (s: string) => {
    const n = Math.round(Number(s));
    const v = Number.isFinite(n) ? Math.min(item.max, Math.max(0, n)) : value;
    setText(String(v));
    if (v !== value) onChange(v);
  };
  return (
    <span className="inline-flex items-baseline justify-end gap-1 font-mono text-[13px]">
      <input
        aria-label={tr(item.label)}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={(e) => commit(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && commit((e.target as HTMLInputElement).value)}
        className={cn("w-[52px] rounded-md bg-transparent px-1 text-right font-semibold hover:bg-white/[0.06] focus:bg-black/40", missing && value === 0 ? "text-muted" : "text-strong")}
        style={{ outline: "none" }}
      />
      <span className="text-muted">/ {item.max}</span>
    </span>
  );
}

function ItemTable({ title, icon: I, rows, draft, base, set, showWho }: { title: string; icon: Icon; rows: { item: SaveItem; missing: boolean }[]; draft: Draft; base: Draft; set: TabProps["set"]; showWho?: boolean }) {
  return (
    <section className="rounded-2xl bg-[#0e0c12]/80 p-4 ring-1 ring-inset ring-white/[0.08] backdrop-blur-xl">
      <h3 className="mb-3 flex items-center gap-2 text-[16px] font-semibold text-strong">
        <I className="h-[18px] w-[18px] text-brand-hi" />
        {tr(title)}
      </h3>
      {!rows.length ? (
        <p className="py-3 text-xs text-muted">{tr("Nothing carried.")}</p>
      ) : (
        <table className="w-full text-[13px]">
          <thead>
            <tr className="text-left text-[11.5px] text-muted">
              {showWho && <th className="pb-2 font-medium">{tr("Character")}</th>}
              <th className="pb-2 font-medium">{tr("Item")}</th>
              <th className="pb-2 text-right font-medium">{tr("Amount")}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(({ item, missing }) => {
              const k = itemKey(item);
              const v = draft.items[k] ?? item.value;
              const edited = v !== base.items[k];
              return (
                <tr key={k} className={cn("border-t border-white/[0.06]", missing && v === 0 && "opacity-55")}>
                  {showWho && <td className="py-1.5 text-soft">{tr(who(item.character))}</td>}
                  <td className="py-1.5 text-strong">
                    <span className="inline-flex items-center gap-1.5">
                      {tr(item.label)}
                      {edited && <span className="h-1.5 w-1.5 rounded-full bg-brand" />}
                      {missing && <span className="rounded bg-white/[0.06] px-1.5 text-[10px] uppercase tracking-wide text-muted">{v > 0 ? tr("new") : tr("not carried")}</span>}
                    </span>
                  </td>
                  <td className="py-1 text-right">
                    <AmountCell item={item} missing={missing} value={v} onChange={(x) => set({ items: { ...draft.items, [k]: x } })} />
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </section>
  );
}

function InventoryTab({ state, draft, base, set }: TabProps) {
  const [bulk, setBulk] = useState<Record<number, Bulk>>({ 1: "all", 2: "all" });
  const all = [...state.items.map((item) => ({ item, missing: false })), ...state.missingItems.map((item) => ({ item, missing: true }))];
  const fill = (c: number) => {
    const mode = bulk[c];
    const next = { ...draft.items };
    for (const { item, missing } of all) {
      if (item.character !== c) continue;
      if (missing && mode !== "everything") continue;
      if (mode === "ammo" && item.kind !== "ammo") continue;
      if (mode === "consumable" && item.kind !== "consumable") continue;
      next[itemKey(item)] = item.max;
    }
    set({ items: next });
  };
  const chars = [1, 2].filter((c) => all.some((r) => r.item.character === c));
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2">
        {chars.map((c, i) => (
          <div key={c} className="flex items-center gap-2">
            {i > 0 && <span aria-hidden className="mr-3 h-6 w-px bg-white/10" />}
            <span className="text-[12.5px] text-soft">{tr("Bulk refill ({0})", who(c))}</span>
            <Select
              label={`Bulk refill ${who(c)}`}
              className="h-9 min-w-[150px] rounded-lg text-[13px]"
              value={bulk[c]}
              onChange={(v) => setBulk({ ...bulk, [c]: v as Bulk })}
              options={[
                { value: "all", label: "All items" },
                { value: "ammo", label: "Ammo" },
                { value: "consumable", label: "Consumables" },
                { value: "everything", label: "Everything (adds missing)" },
              ]}
            />
            <button type="button" onClick={() => fill(c)} className="h-9 cursor-pointer rounded-lg bg-white/[0.06] px-3.5 text-[13px] font-medium text-strong ring-1 ring-inset ring-white/[0.12] hover:bg-white/[0.11]">
              {tr("Max")}
            </button>
          </div>
        ))}
      </div>
      <div className="grid items-start gap-4 @min-[700px]:grid-cols-2 @min-[1100px]:grid-cols-3">
        {chars.map((c) => (
          <ItemTable key={c} title={who(c)} icon={c === 1 ? Venus : Mars} rows={all.filter((r) => r.item.character === c && r.item.kind === "ammo")} draft={draft} base={base} set={set} />
        ))}
        <ItemTable title="Consumables" icon={Package} rows={all.filter((r) => r.item.kind === "consumable")} draft={draft} base={base} set={set} showWho />
      </div>
      <p className="text-[12px] text-muted">{tr("Amounts stop at the most the game keeps. An item a character doesn't carry yet is added beside one of the same kind; the game may drop ammo for a gun the character doesn't own.")}</p>
    </div>
  );
}

// ---- Stats ------------------------------------------------------------------------------------------

const OWNERS: [string, number | null][] = [
  ["All", null],
  ["Story", 0],
  ["Lucia", 1],
  ["Jason", 2],
];

function StatsTab({ loc, slot, state, draft, set }: { loc: string; slot: string; state: SaveEditorState; draft: Draft; set: TabProps["set"] }) {
  const [query, setQuery] = useState("");
  const [owner, setOwner] = useState<number | null>(null);
  const [page, setPage] = useState<{ total: number; matched: number; rows: SaveStatRow[] } | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    const t = window.setTimeout(() => {
      setBusy(true);
      void api
        .saveEditorStats(loc, slot, query, owner)
        .then(setPage, () => setPage({ total: 0, matched: 0, rows: [] }))
        .finally(() => setBusy(false));
    }, 250);
    return () => window.clearTimeout(t);
  }, [loc, slot, query, owner]);
  const key = (r: SaveStatRow) => `${r.group}:${r.row}`;
  const pending = Object.values(draft.stats).filter((x) => x.value !== x.old);
  return (
    <Card
      icon={Coins}
      title="Stats"
      hint={tr("Every one of the save's {0} stats. The save stores names as hashes: type a stat's name (for example moneyownednowbank) or a hash to find it; empty lists every stat that isn't zero.", state.statCount.toLocaleString("en-US"))}
    >
      <div className="mb-3 flex flex-wrap items-center gap-3">
        <label className="flex h-10 min-w-[260px] flex-1 items-center gap-2 rounded-xl bg-black/30 px-3.5 ring-1 ring-inset ring-white/[0.12] focus-within:ring-brand/60">
          <Search className="h-4 w-4 text-muted" />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={tr("Stat name or hash")} spellCheck={false} className="w-full bg-transparent font-mono text-[13px] text-strong placeholder:text-white/35" style={{ outline: "none" }} />
          {busy && <RefreshCw className="h-3.5 w-3.5 animate-spin text-muted" />}
        </label>
        <div className="flex gap-1">
          {OWNERS.map(([l, o]) => (
            <Chip key={l} on={owner === o} onClick={() => setOwner(o)}>
              {tr(l)}
            </Chip>
          ))}
        </div>
      </div>
      {page && (
        <div className="mb-2 text-[12px] text-muted">
          {tr("{0} match", page.matched.toLocaleString("en-US"))}
          {page.matched > page.rows.length ? tr(" (first {0} shown)", tr(page.rows.length)) : ""}
          {pending.length > 0 && <span className="ml-3 text-brand-hi">{tr("{0} stat change{1} waiting to be saved", tr(pending.length), pending.length === 1 ? "" : "s")}</span>}
        </div>
      )}
      <div className="max-h-[52vh] overflow-auto rounded-xl ring-1 ring-inset ring-white/[0.06]">
        <table className="w-full text-[12.5px]">
          <thead className="sticky top-0 bg-[#141217]/95 backdrop-blur">
            <tr className="text-left text-[11.5px] text-muted">
              <th className="px-3 py-2 font-medium">{tr("Stat")}</th>
              <th className="px-3 py-2 font-medium">{tr("Qualifier")}</th>
              <th className="px-3 py-2 font-medium">{tr("Owner")}</th>
              <th className="px-3 py-2 font-medium">{tr("Type")}</th>
              <th className="px-3 py-2 text-right font-medium">{tr("Value")}</th>
            </tr>
          </thead>
          <tbody>
            {page?.rows.map((r) => {
              const k = key(r);
              const cur = draft.stats[k]?.value ?? r.value;
              return (
                <tr key={k} className="border-t border-white/[0.05]">
                  <td className="px-3 py-1.5 text-strong">
                    {r.label ? tr(r.label) : <span className="font-mono text-soft">0x{r.name}</span>}
                    {draft.stats[k] && draft.stats[k].value !== r.value && <span className="ml-1.5 inline-block h-1.5 w-1.5 rounded-full bg-brand" />}
                  </td>
                  <td className="px-3 py-1.5 font-mono text-muted">{r.qualifier === "00000000" ? "—" : `0x${r.qualifier}`}</td>
                  <td className="px-3 py-1.5 text-soft">{tr(r.owner === 0 ? "Story" : who(r.owner))}</td>
                  <td className="px-3 py-1.5 text-muted">{r.kind.replace("_array", "")}</td>
                  <td className="px-3 py-1 text-right">
                    <StatValue row={r} value={cur} onChange={(v) => set({ stats: { ...draft.stats, [k]: { group: r.group, row: r.row, old: r.value, value: v, label: r.label ?? `0x${r.name}` } } })} />
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        {page && !page.rows.length && <p className="p-4 text-center text-[12.5px] text-muted">{tr("No stat matches.")}</p>}
      </div>
      <p className="mt-3 text-[11.5px] text-muted">{tr("Stats are what the game counts; a few also drive the game (money, regions visited). Values are checked against the stat's type before they are written.")}</p>
    </Card>
  );
}

function StatValue({ row, value, onChange }: { row: SaveStatRow; value: string; onChange: (v: string) => void }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  if (row.kind === "bool")
    return (
      <button
        type="button"
        onClick={() => onChange(value === "true" ? "false" : "true")}
        className={cn("cursor-pointer rounded-md px-2 py-0.5 font-mono text-[12px] ring-1 ring-inset", value === "true" ? "bg-brand/20 text-strong ring-brand/45" : "text-soft ring-white/[0.12]")}
      >
        {value}
      </button>
    );
  const ok = (s: string) => (row.kind === "float_array" ? s.trim() !== "" && Number.isFinite(Number(s)) : /^-?\d+$/.test(s.trim()));
  return (
    <input
      value={text}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => (ok(text) ? text.trim() !== value && onChange(text.trim()) : setText(value))}
      onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
      className="w-[130px] rounded-md bg-transparent px-1.5 py-0.5 text-right font-mono text-[12.5px] text-strong hover:bg-white/[0.06] focus:bg-black/40"
      style={{ outline: "none" }}
    />
  );
}

// ---- Advanced ---------------------------------------------------------------------------------------

type Tok = { t: "key" | "str" | "num" | "lit" | "p"; s: string };
interface CodeLine {
  toks: Tok[];
  path: string[];
  scalar: string | null;
  depth: number;
}

/** Pretty-prints JSON text token by token (every number kept exactly as written), with each value's path. */
function prettyLines(src: string, cap: number): CodeLine[] {
  const out: CodeLine[] = [];
  const stack: { arr: boolean; i: number; key: string }[] = [];
  let i = 0;
  let line: CodeLine = { toks: [], path: [], scalar: null, depth: 0 };
  const push = () => {
    out.push(line);
    line = { toks: [], path: [], scalar: null, depth: stack.length };
  };
  const skipWs = () => {
    while (i < src.length && " \t\r\n".includes(src[i])) i++;
  };
  const str = () => {
    const s = i;
    i++;
    while (i < src.length && src[i] !== '"') i += src[i] === "\\" ? 2 : 1;
    i++;
    return src.slice(s, i);
  };
  const valueStart = () => {
    const top = stack[stack.length - 1];
    if (top?.arr) top.key = String(top.i);
  };
  const scalar = (t: Tok) => {
    valueStart();
    line.toks.push(t);
    line.path = stack.map((f) => f.key);
    line.scalar = t.s;
  };
  while (i < src.length && out.length < cap) {
    skipWs();
    const c = src[i];
    if (c === undefined) break;
    if (c === "{" || c === "[") {
      valueStart();
      line.toks.push({ t: "p", s: c });
      stack.push({ arr: c === "[", i: 0, key: "" });
      i++;
      skipWs();
      if (src[i] === (c === "{" ? "}" : "]")) {
        line.toks.push({ t: "p", s: src[i] });
        stack.pop();
        i++;
        continue;
      }
      push();
    } else if (c === "}" || c === "]") {
      if (line.toks.length) push();
      stack.pop();
      line.depth = stack.length;
      line.toks.push({ t: "p", s: c });
      i++;
    } else if (c === ",") {
      line.toks.push({ t: "p", s: "," });
      const top = stack[stack.length - 1];
      if (top?.arr) top.i++;
      i++;
      push();
    } else if (c === '"') {
      const s = str();
      skipWs();
      const top = stack[stack.length - 1];
      if (src[i] === ":" && top && !top.arr) {
        top.key = s.slice(1, -1);
        line.depth = stack.length;
        line.toks.push({ t: "key", s }, { t: "p", s: ": " });
        i++;
      } else {
        scalar({ t: "str", s });
      }
    } else {
      const s = i;
      while (i < src.length && !",}] \t\r\n".includes(src[i])) i++;
      const v = src.slice(s, i);
      if (!v) {
        i++;
        continue;
      }
      scalar({ t: /^[-\d]/.test(v) ? "num" : "lit", s: v });
    }
  }
  if (line.toks.length && out.length < cap) out.push(line);
  return out;
}

const TOK_CLASS: Record<Tok["t"], string> = { key: "text-brand-hi", str: "text-amber-200", num: "text-emerald-300", lit: "text-sky-300", p: "text-white/55" };

function AdvancedTab({ loc, slot, state, pending, onAdd, onClear }: { loc: string; slot: string; state: SaveEditorState; pending: { section: string; path: string[]; value: string }[]; onAdd: (r: { section: string; path: string[]; value: string }) => void; onClear: () => void }) {
  const [sec, setSec] = useState(state.sections.find((s) => s.name === "Clock and world")?.id ?? state.sections[0]?.id ?? "");
  const [text, setText] = useState<string | null>(null);
  const [find, setFind] = useState("");
  const [path, setPath] = useState("");
  const [value, setValue] = useState("");
  useEffect(() => {
    setText(null);
    void api.saveEditorSection(loc, slot, sec).then(setText, (e) => setText(JSON.stringify(String(e))));
  }, [loc, slot, sec]);
  const lines = useMemo(() => (text ? prettyLines(text, 60_000) : []), [text]);
  const hit = useMemo(() => (find ? lines.findIndex((l) => l.toks.some((t) => t.s.includes(find))) : -1), [lines, find]);
  const from = hit < 0 ? 0 : Math.max(0, hit - 40);
  const shown = lines.slice(from, from + 1500);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (hit >= 0) box.current?.querySelector("[data-hit]")?.scrollIntoView({ block: "center" });
  }, [hit, sec]);
  const valid = (() => {
    try {
      const v = JSON.parse(value);
      return v === null || typeof v !== "object";
    } catch {
      return false;
    }
  })();
  return (
    <Card icon={Braces} title="Advanced" hint="Every section of the save, as the game wrote it. Click a value to pick it, then change any single value by its path.">
      <div className="mb-3 flex flex-wrap items-center gap-3">
        <Select label="Section" className="rounded-xl" value={sec} onChange={setSec} options={state.sections.map((s) => ({ value: s.id, label: s.name ? `${s.name} · ${s.id}` : s.id, hint: `${Math.max(1, Math.round(s.size / 1024))} KB` }))} />
        <label className="flex h-10 min-w-[220px] flex-1 items-center gap-2 rounded-xl bg-black/30 px-3.5 ring-1 ring-inset ring-white/[0.12] focus-within:ring-brand/60">
          <Search className="h-4 w-4 text-muted" />
          <input value={find} onChange={(e) => setFind(e.target.value)} placeholder={tr("Find in section (for example $0x0834e1d0)")} spellCheck={false} className="w-full bg-transparent font-mono text-[13px] text-strong placeholder:text-white/35" style={{ outline: "none" }} />
        </label>
      </div>
      <div ref={box} className="selectable mb-3 h-[clamp(240px,38vh,460px)] overflow-auto rounded-xl bg-black/45 py-2 font-mono text-[12px] leading-[1.65] ring-1 ring-inset ring-white/[0.06]">
        {text == null ? (
          <div className="px-4 text-muted">{tr("Reading…")}</div>
        ) : (
          shown.map((l, k) => {
            const n = from + k;
            const pick = l.scalar != null;
            return (
              <div
                key={n}
                data-hit={n === hit ? "" : undefined}
                onClick={() => {
                  if (!pick) return;
                  setPath(l.path.join(" / "));
                  setValue(l.scalar!);
                }}
                className={cn("flex whitespace-pre", pick && "cursor-pointer hover:bg-white/[0.04]", n === hit && "bg-brand/15")}
              >
                <span className="w-14 shrink-0 select-none pr-4 text-right text-white/25">{n + 1}</span>
                <span style={{ paddingLeft: `${l.depth * 16}px` }}>
                  {l.toks.map((t, q) => (
                    <span key={q} className={TOK_CLASS[t.t]}>
                      {t.s}
                    </span>
                  ))}
                </span>
              </div>
            );
          })
        )}
        {lines.length >= 60_000 && <div className="px-4 pt-2 text-muted">{tr("… the section is larger: use Find to jump into it.")}</div>}
      </div>
      <div className="grid gap-3 @min-[800px]:grid-cols-[1.6fr_1fr_auto]">
        <label className="flex h-10 items-center rounded-xl bg-black/30 px-3.5 ring-1 ring-inset ring-white/[0.12] focus-within:ring-brand/60">
          <input value={path} onChange={(e) => setPath(e.target.value)} placeholder={tr("Path: keys and indexes, separated by /")} spellCheck={false} className="w-full bg-transparent font-mono text-[12.5px] text-strong placeholder:text-white/35" style={{ outline: "none" }} />
        </label>
        <label className="flex h-10 items-center rounded-xl bg-black/30 px-3.5 ring-1 ring-inset ring-white/[0.12] focus-within:ring-brand/60">
          <input value={value} onChange={(e) => setValue(e.target.value)} placeholder={tr("New value (JSON)")} spellCheck={false} className="w-full bg-transparent font-mono text-[12.5px] text-strong placeholder:text-white/35" style={{ outline: "none" }} />
        </label>
        <button
          type="button"
          disabled={!path.trim() || !valid}
          onClick={() => {
            onAdd({ section: sec, path: path.split("/").map((s) => s.trim()).filter(Boolean), value: value.trim() });
            setPath("");
            setValue("");
          }}
          className="h-10 cursor-pointer rounded-xl bg-brand px-5 text-[13.5px] font-semibold text-white transition-[filter,opacity] hover:brightness-110 disabled:cursor-default disabled:opacity-45"
        >
          {tr("Add change")}
        </button>
      </div>
      <p className="mt-2 text-[12px] text-muted">{tr("Example: $0x7a47cb05 / $0x765fb4e3 / $0xc8893d05 is the hour. Only single values (numbers, text, true, false) change; the vehicles section is never edited.")}</p>
      <p className="mt-1 text-[12px] text-muted">{tr("Save size: {0} of the {1} KB the save slot holds.", tr(Math.round(state.jsavSize / 1024)), tr(Math.round(state.jsavMax / 1024)))}</p>
      {pending.length > 0 && (
        <div className="mt-3 flex items-center justify-between gap-3 rounded-xl bg-white/[0.04] px-3 py-2 text-[12px] text-soft">
          <span>{tr("{0} value change{1} waiting to be saved.", tr(pending.length), pending.length === 1 ? "" : "s")}</span>
          <Button size="sm" variant="ghost" onClick={onClear}>
            {tr("Clear")}
          </Button>
        </div>
      )}
    </Card>
  );
}
