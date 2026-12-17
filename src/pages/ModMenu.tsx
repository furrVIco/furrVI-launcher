import { useEffect, useState, type ReactNode } from "react";
import { motion } from "framer-motion";
import { Check, Gauge, Keyboard, Plus, Power, Upload } from "lucide-react";
import type { SyncResult } from "@/types/api";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import { useLaunchPlan } from "@/hooks";
import { Badge, KV, PageHeader, Panel, Spinner, StatusIcon } from "@/components/ui/primitives";
import { Segmented, Select, Switch } from "@/components/ui/controls";
import { GlassTabs } from "@/components/liquid-glass/glass-tabs";
import { Button } from "@/components/ui/button";
import { ConfirmDialog, Dialog } from "@/components/ui/dialog";
import { SettingRow } from "@/components/settings/SettingRow";
import { MOD_CARD_SCALE, ModThumb, StatusPill, type PillTone } from "@/components/mods/ModCard";
import { ModCarousel } from "@/components/mods/ModCarousel";
import { ALWAYS_ON, loadSelection, MODS, saveSelection, type ModId, type ModInfo } from "@/lib/mods";

// only what is out: unreleased mods stay off the page until they ship
const SHOWN = MODS.filter((m) => m.status !== "soon");
import { ChaosChat } from "@/components/launcher/ChaosChat";
import { StartSettings } from "@/components/launcher/StartSettings";
import {
  LocalDetail,
  MarketDetail,
  MarketMods,
  MarketPill,
  MarketSwitch,
  MarketUninstall,
  MarketUpdate,
  useMarketCards,
  useMarketLoad,
} from "@/components/mods/MarketMods";
import { useMarket } from "@/stores/marketplace";
import type { CardInfo } from "@/lib/mods";

import { tr } from "@/lib/i18n";
const FKEYS = Array.from({ length: 12 }, (_, i) => `F${i + 1}`);
type Mod = "none" | "Ctrl" | "Shift" | "Alt";

function splitKey(k: string): { mod: Mod; key: string } {
  const parts = k.split("+");
  const key = parts.at(-1) ?? "F4";
  const mod = (parts.length > 1 ? parts[0] : "none") as Mod;
  return { mod: ["Ctrl", "Shift", "Alt"].includes(mod) ? mod : "none", key: FKEYS.includes(key) ? key : "F4" };
}

const DETAIL_TEXT = "mt-[clamp(14px,1.7vh,20px)] max-w-[80ch] text-[clamp(14px,1.45vh,16px)] leading-relaxed text-soft";
const DETAIL_NOTE = "mt-2 max-w-[80ch] text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted";
const DETAIL_PART = "mt-[clamp(18px,2.2vh,26px)] border-t border-white/[0.07] pt-[clamp(14px,1.8vh,20px)]";

type TrainerTab = "controls" | "start" | "files";
const TRAINER_TABS: { id: TrainerTab; label: string }[] = [
  { id: "controls", label: "Controls" },
  { id: "start", label: "On start" },
  { id: "files", label: "Files" },
];

/** The trainer panel's sections as small pill tabs, so only one section shows at a time. */
function PanelTabs({ value, onChange }: { value: TrainerTab; onChange: (t: TrainerTab) => void }) {
  return (
    <GlassTabs<TrainerTab>
      aria-label={tr("Trainer sections")}
      className="shrink-0"
      value={value}
      onValueChange={onChange}
      options={TRAINER_TABS.map((t) => ({ value: t.id, label: tr(t.label) }))}
    />
  );
}

/** The head of the panel under the row: the mod's thumb, its name, kind and status, and an action at the right. */
function DetailHead({ mod, status, action }: { mod: CardInfo; status: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-4">
      <div className="flex min-w-0 items-center gap-[clamp(12px,1.4vh,16px)]">
        <ModThumb mod={mod} />
        <div className="min-w-0">
          <div className="flex flex-wrap items-baseline gap-x-[0.8em] gap-y-1">
            <h2 id="mod-detail-title" className="font-display text-[clamp(20px,2.3vh,26px)] font-semibold uppercase leading-none tracking-[-0.015em] text-white">
              {tr(mod.name)}
            </h2>
            <span className="label-micro text-[length:var(--mc-kind)] text-white/55">{tr(mod.kind)}</span>
          </div>
          <div className="mt-[0.6em]">{tr(status)}</div>
        </div>
      </div>
      {tr(action)}
    </div>
  );
}

export function ModMenu() {
  const trainer = useApp((s) => s.trainer);
  const refresh = useApp((s) => s.refreshTrainer);
  const config = useApp((s) => s.config)!;
  const update = useApp((s) => s.update);
  const toast = useApp((s) => s.toast);
  const running = useApp((s) => s.runtime?.running ?? false);
  const { plan: mid } = useLaunchPlan("mid");
  const { plan: high } = useLaunchPlan("high");
  const [key, setKey] = useState(() => splitKey(trainer?.menuKey ?? "F4"));
  const [savingKey, setSavingKey] = useState(false);
  const [confirmSync, setConfirmSync] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [syncResult, setSyncResult] = useState<SyncResult | null>(null);
  // the mods picked on the cards; only the trainer reaches the game today (see src/lib/mods.ts)
  const [picked, setPicked] = useState<Set<ModId>>(loadSelection);
  // the card the panel under the row describes (the trainer first)
  const [current, setCurrent] = useState(0);
  const [trainerTab, setTrainerTab] = useState<TrainerTab>("controls");
  // installed Marketplace items follow the built-in cards in the row
  useMarketLoad();
  const marketCards = useMarketCards();
  const market = current >= SHOWN.length ? marketCards[current - SHOWN.length] : undefined;
  const mods = useMarket((s) => s.mods);
  const marketEntry = market?.entry;
  const marketId = marketEntry ? (marketEntry.kind === "market" ? marketEntry.item.id : marketEntry.local.id) : "";
  const marketIsMod =
    marketEntry?.kind === "market"
      ? marketEntry.item.category === "mods"
      : !!marketEntry && (marketEntry.local.kind === "mods" || marketEntry.local.kind === "mod" || mods.some((m) => m.id === marketEntry.local.id));
  // the row got shorter (an item removed): back to the trainer
  useEffect(() => {
    if (current >= SHOWN.length + marketCards.length) setCurrent(0);
  }, [current, marketCards.length]);
  const mod = SHOWN[current] ?? SHOWN[0];
  const menuOn = config.trainer.enabled;
  const toggle = (id: ModId) => {
    if (ALWAYS_ON.has(id) || MODS.find((m) => m.id === id)?.status === "trainer") return;
    setPicked((cur) => {
      const next = new Set(cur);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      saveSelection(next);
      return next;
    });
  };

  useEffect(() => {
    void refresh();
  }, [refresh]);
  useEffect(() => {
    if (trainer) setKey(splitKey(trainer.menuKey));
  }, [trainer?.menuKey]); // eslint-disable-line react-hooks/exhaustive-deps

  const wanted = key.mod === "none" ? key.key : `${key.mod}+${key.key}`;
  const conflicts = (trainer?.bindings ?? []).filter((b) => b.action !== "menu" && b.key.toLowerCase() === wanted.toLowerCase());

  const saveKey = async () => {
    setSavingKey(true);
    try {
      const r = await api.trainerSetKey(wanted);
      toast({
        kind: r.conflicts.length ? "warn" : "ok",
        title: tr("Menu key set to {0}", r.key),
        body: [r.conflicts.join("\n"), r.backup ? `Original kept at ${r.backup}` : "", "Takes effect the next time the game starts."].filter(Boolean).join("\n"),
      });
      await refresh();
    } catch (e) {
      toast({ kind: "error", title: tr("Key not changed"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setSavingKey(false);
    }
  };

  const sync = async () => {
    setSyncing(true);
    try {
      const r = await api.trainerSync(true);
      setSyncResult(r);
      setConfirmSync(false);
      toast({ kind: r.ok ? "ok" : "error", title: r.ok ? tr("Trainer staged") : tr("Staging failed"), body: r.ok ? tr("Sync-Trainer.ps1 finished.") : tr("Exit code {0}", r.exitCode) });
      await refresh();
    } catch (e) {
      toast({ kind: "error", title: tr("Staging failed"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setSyncing(false);
    }
  };

  const fpsApp = (config.selectedTier === "high" ? high : mid)?.settings.find((s) => s.key === "fpsCounter");
  const trainerApp = (config.selectedTier === "high" ? high : mid)?.settings.find((s) => s.key === "trainer");

  // the trainer's pill follows what the backend found, so "Installed" is never claimed for missing files
  const [trainerTone, trainerLabel]: [PillTone, string] = !trainer
    ? ["checking", "Checking…"]
    : trainer.state === "missing"
      ? ["bad", "Files missing"]
      : !menuOn
        ? ["warn", "Off · not injected"]
        : [trainer.state === "staged" ? "ok" : "warn", "Installed · on"];
  const trainerPill = <StatusPill tone={trainerTone}>{tr(trainerLabel)}</StatusPill>;
  const insidePill = <StatusPill tone={menuOn && trainer?.state !== "missing" ? "ok" : "warn"}>{menuOn ? tr("In the trainer") : tr("Off with the trainer")}</StatusPill>;
  const pillFor = (m: ModInfo) => (ALWAYS_ON.has(m.id) ? trainerPill : m.status === "trainer" ? insidePill : <StatusPill tone="soon">{tr("Coming soon")}</StatusPill>);
  const isPicked = picked.has(mod.id);

  return (
    <div className="flex flex-1 flex-col">
      <PageHeader
        image="/assets/pages/mods.webp"
        compact
        eyebrow={tr("Spawn. Tweak. Play.")}
        title={tr("Mods")}
        description={menuOn ? tr("Loads with every game you start.") : tr("Mod menu off: games start untouched.")}
      />

      <section aria-labelledby="mods-pick" style={MOD_CARD_SCALE} className="flex flex-col gap-[clamp(12px,1.5vh,18px)]">
        {/* every mod in one row, cut off by the window's right edge */}
        <ModCarousel
          labelId="mods-pick"
          heading={
            <h2 id="mods-pick" className="sr-only">{tr("Mods")}</h2>
          }
          items={[
            ...SHOWN.map((m, i) => ({
              mod: m as CardInfo,
              // the check marks the card whose details are open below; picks live in the detail panel
              selected: i === current,
              status: pillFor(m),
            })),
            ...marketCards.map(({ entry, card }, k) => ({
              mod: card,
              selected: SHOWN.length + k === current,
              status: (
                <span className="flex flex-wrap items-center gap-1.5">
                  <MarketPill id={entry.kind === "market" ? entry.item.id : entry.local.id} />
                  {entry.kind === "local" && <Badge tone="muted">{tr("Local")}</Badge>}
                </span>
              ),
            })),
          ]}
          current={current}
          onCurrentChange={setCurrent}
          onToggle={() => {}}
        />

        {/* the current card's details, in one glass panel right under the row */}
        <motion.div key={market ? market.card.id : mod.id} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.2 }}>
          <Panel role="region" aria-labelledby="mod-detail-title">
            {market ? (
              market.entry.kind === "market" ? (
                <>
                  <DetailHead
                    mod={market.card}
                    status={<MarketPill id={marketId} />}
                    action={
                      <div className="flex items-center gap-2">
                        <MarketUpdate item={market.entry.item} />
                        <MarketUninstall id={marketId} isMod={marketIsMod} />
                        <MarketSwitch id={marketId} isMod={marketIsMod} />
                      </div>
                    }
                  />
                  <MarketDetail item={market.entry.item} />
                </>
              ) : (
                <>
                  <DetailHead
                    mod={market.card}
                    status={
                      <span className="flex flex-wrap items-center gap-2">
                        <MarketPill id={marketId} />
                        <Badge tone="muted">{tr("Local")}</Badge>
                      </span>
                    }
                    action={
                      <div className="flex items-center gap-2">
                        <MarketUninstall id={marketId} isMod={marketIsMod} />
                        <MarketSwitch id={marketId} isMod={marketIsMod} />
                      </div>
                    }
                  />
                  <LocalDetail local={market.entry.local} />
                </>
              )
            ) : ALWAYS_ON.has(mod.id) ? (
              <>
                <DetailHead mod={mod} status={trainerPill} action={<PanelTabs value={trainerTab} onChange={setTrainerTab} />} />

                {trainerTab === "controls" && (
                  <div className="mt-[clamp(14px,1.8vh,20px)]">
                    <SettingRow
                      icon={<Power />}
                      title={tr("Mod menu")}
                      app={trainerApp}
                      control={<Switch label={tr("Mod menu")} checked={menuOn} onChange={(v) => update((c) => void (c.trainer.enabled = v))} />}
                    />
                    <SettingRow
                      icon={<Keyboard />}
                      title={tr("Menu key")}
                      tags={conflicts.length ? <Badge tone="warn">{tr("Conflicts with {0}", conflicts.map((c) => c.action).join(", "))}</Badge> : undefined}
                      control={
                        <div className="flex items-center gap-2">
                          <Segmented<Mod>
                            label={tr("Modifier")}
                            value={key.mod}
                            onChange={(m) => setKey((k) => ({ ...k, mod: m }))}
                            options={[
                              { value: "none", label: "—" },
                              { value: "Ctrl", label: tr("Ctrl") },
                              { value: "Shift", label: tr("Shift") },
                              { value: "Alt", label: tr("Alt") },
                            ]}
                          />
                          <Select label={tr("Key")} className="!w-32" value={key.key} onChange={(v) => setKey((k) => ({ ...k, key: v }))} options={FKEYS.map((f) => ({ value: f, label: f }))} />
                          <Button variant="primary" size="sm" onClick={saveKey} loading={savingKey} disabled={!trainer || wanted === trainer.menuKey || running} title={running ? tr("Close the game first") : undefined}>{tr("Apply")}</Button>
                        </div>
                      }
                    />
                    <SettingRow
                      icon={<Gauge />}
                      title={tr("FPS counter")}
                      app={fpsApp}
                      control={<Switch label={tr("FPS counter")} checked={config.trainer.fpsCounter} onChange={(v) => update((c) => void (c.trainer.fpsCounter = v))} />}
                    />
                  </div>
                )}

                {trainerTab === "start" && (
                  <div className="mt-[clamp(14px,1.8vh,20px)]">
                    <StartSettings />
                  </div>
                )}

                {/* the technical side: what's staged where, the key list, and a manual re-stage */}
                {trainerTab === "files" &&
                  (!trainer ? (
                    <div className="mt-4">
                      <Spinner label={tr("Reading trainer files…")} />
                    </div>
                  ) : (
                    <div className="mt-[clamp(14px,1.8vh,20px)] grid grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)] items-start gap-x-[clamp(24px,3vw,48px)]">
                      <div>
                        <div className="mb-3 flex items-center gap-2">
                          <StatusIcon status={trainer.state === "staged" ? "ok" : trainer.state === "missing" ? "fail" : "warn"} />
                          <span className="text-[clamp(14px,1.5vh,16px)] font-medium text-strong">
                            {trainer.state === "staged" ? tr("Staged and linked") : trainer.state === "missing" ? tr("Trainer files missing") : !trainer.packageDll.present ? tr("Not in the game yet: pressing Play adds it") : tr("Out of date: the next launch re-stages it")}
                          </span>
                        </div>
                        <KV k={tr("Launcher's trainer.asi")} v={trainer.distAsi.present ? `${trainer.distAsi.sha256?.slice(0, 12) ?? ""}…` : "missing"} mono tone={trainer.distAsi.present ? undefined : "bad"} />
                        <KV k={tr("Launcher's viper_trainer.dll")} v={trainer.distDll.present ? `${trainer.distDll.sha256?.slice(0, 12) ?? ""}…` : "missing"} mono tone={trainer.distDll.present ? undefined : "bad"} />
                        <KV k={tr("Game's trainer.asi")} v={trainer.asiInSync ? tr("up to date") : trainer.packageAsi.present ? tr("older: Play updates it") : tr("added on launch")} tone={trainer.asiInSync ? "ok" : "warn"} />
                        <KV k={tr("Game's viper_trainer.dll")} v={trainer.dllInSync ? tr("up to date") : trainer.packageDll.present ? tr("older: Play updates it") : tr("added on launch")} tone={trainer.dllInSync ? "ok" : "warn"} />
                        {trainer.viperMarkers.map(([m, ok]) => (
                          <KV key={m} k={`.viper “${m}”`} v={ok ? tr("present") : trainer.viper.present ? tr("missing") : tr("added on launch")} tone={ok ? "ok" : "warn"} />
                        ))}
                        {trainer.viperBackups.length > 0 && <div className="mt-2 text-[clamp(11px,1.15vh,12.5px)] text-muted">{tr(".viper backups in the package: {0}", trainer.viperBackups.join(", "))}</div>}
                        {!!trainer.bindings.length && (
                          <div className="mt-2 text-[clamp(11px,1.15vh,12.5px)] text-muted">{tr("Keys in viper.toml:")}{" "}<span className="selectable font-mono text-soft">{trainer.bindings.map((b) => `${b.action} ${b.key}`).join(" · ")}</span>
                          </div>
                        )}
                      </div>
                      <div>
                        <Button variant="primary" className="w-full" onClick={() => setConfirmSync(true)} disabled={!trainer.syncScript.present || running}>
                          <Upload className="h-4 w-4" />{" "}{tr("Stage trainer now")}</Button>
                        {running && <div className="mt-2 text-center text-[clamp(11px,1.15vh,12.5px)] text-muted">{tr("Close the game first.")}</div>}
                      </div>
                    </div>
                  ))}
              </>
            ) : mod.status === "trainer" ? (
              <>
                <DetailHead mod={mod} status={insidePill} />
                <p className={DETAIL_TEXT}>{tr(mod.details)}</p>
                {mod.id === "chat" && (
                  <div className={DETAIL_PART}>
                    <ChaosChat />
                  </div>
                )}
              </>
            ) : (
              <>
                <DetailHead
                  mod={mod}
                  status={<StatusPill tone="soon">{tr("Coming soon")}</StatusPill>}
                  action={
                    <Button variant={isPicked ? "secondary" : "primary"} aria-pressed={isPicked} onClick={() => toggle(mod.id)}>
                      {isPicked ? <Check className="h-4 w-4" /> : <Plus className="h-4 w-4" />}
                      {isPicked ? tr("Picked") : tr("Pick")}
                    </Button>
                  }
                />
                <p className={DETAIL_TEXT}>{tr(mod.details)}</p>
                <p className={DETAIL_NOTE}>
                  {isPicked
                    ? tr("Picked. It isn't in the game yet: FurrVI will load it on launch once it ships.")
                    : tr("Not out yet. Pick it now and FurrVI will load it on launch once it ships.")}
                </p>
              </>
            )}
          </Panel>
        </motion.div>

        <MarketMods />
      </section>

      <ConfirmDialog
        open={confirmSync}
        onOpenChange={setConfirmSync}
        title={tr("Stage the trainer now?")}
        busy={syncing}
        confirmLabel={tr("Run Sync-Trainer.ps1")}
        body={
          <>
            <p>{tr("This runs FurrVI\\Sync-Trainer.ps1 for the game package. It copies trainer.asi and viper_trainer.dll from FurrVI\\dist into the package and re-links them into game_scarlett_master.viper with viper patch.")}</p>
            <p className="mt-2 text-muted">{tr("The package's .viper is rewritten by the patcher. Your canonical dist files are not changed.")}</p>
          </>
        }
        onConfirm={sync}
      />
      <Dialog open={!!syncResult} onOpenChange={(o) => !o && setSyncResult(null)} title={syncResult?.ok ? tr("Trainer staged") : tr("Staging failed")} wide>
        {syncResult && (
          <>
            <div className="selectable mb-2 font-mono text-2xs text-muted">{tr(syncResult.command)}</div>
            <pre className="selectable max-h-[50vh] overflow-auto whitespace-pre-wrap rounded-2xl bg-black/40 p-3.5 font-mono text-xs text-soft ring-1 ring-inset ring-white/[0.06]">{syncResult.output || tr("(no output)")}</pre>
          </>
        )}
      </Dialog>
    </div>
  );
}
