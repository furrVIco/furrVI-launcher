import { useEffect, useState } from "react";
import { LauncherUpdatePanel, TierUpdatesPanel } from "@/components/launcher/TierBuilds";
import { AppWindow, Download, Languages, FolderOpen, Info, MessageCircle, MonitorUp, Palette, Power, RotateCcw, Settings2, SlidersHorizontal, Wand2, Zap } from "lucide-react";
import type { LayoutInfo, MinimizeBehavior, StartupBehavior } from "@/types/api";
import { api, isTauri, pickFolder } from "@/services/api";
import { useApp } from "@/stores/app";
import { KV, PageHeader, PageTabs, Panel, SectionLabel, StatusIcon } from "@/components/ui/primitives";
import { Select, Switch } from "@/components/ui/controls";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/dialog";
import { SettingRow } from "@/components/settings/SettingRow";
import { THEMES } from "@/lib/themes";
import { cn } from "@/lib/cn";
import { Credits } from "@/components/settings/Credits";
import { AccountPanel } from "@/components/settings/Account";
import { UserRound } from "lucide-react";

import { tr } from "@/lib/i18n";
import { LanguagePicker } from "@/components/settings/LanguagePicker";
type Tab = "general" | "account" | "language" | "themes" | "paths" | "updates" | "about";
let lastTab: Tab = "general";
const TABS: { id: Tab; label: string; icon: typeof Info }[] = [
  { id: "general", label: "General", icon: Settings2 },
  { id: "account", label: "Account", icon: UserRound },
  { id: "language", label: "Language", icon: Languages },
  { id: "themes", label: "Themes", icon: Palette },
  { id: "paths", label: "Paths", icon: FolderOpen },
  { id: "updates", label: "Updates", icon: Download },
  { id: "about", label: "About", icon: Info },
];

function PathRow({ label, value, valid, detail, onBrowse, onReset }: { label: string; value: string; valid: boolean; detail?: string; onBrowse: () => void; onReset?: () => void }) {
  return (
    <div className="-mx-3 rounded-2xl px-3 py-[clamp(14px,1.8vh,20px)] transition-colors hover:bg-white/[0.04]">
      <div className="flex items-center justify-between gap-4">
        <div className="min-w-0">
          <div className="flex items-center gap-2 text-[clamp(14px,1.5vh,16px)] font-medium text-strong">
            <StatusIcon status={valid ? "ok" : "fail"} className="h-3.5 w-3.5" /> {tr(label)}
          </div>
          <div className="selectable mt-1 break-all font-mono text-[clamp(12px,1.25vh,13.5px)] text-soft">{tr(value)}</div>
          {detail && <div className="mt-0.5 text-[clamp(12px,1.25vh,13.5px)] text-muted">{tr(detail)}</div>}
        </div>
        <div className="flex shrink-0 gap-2">
          {onReset && (
            <Button variant="ghost" size="sm" onClick={onReset}>{tr("Default")}</Button>
          )}
          <Button size="sm" onClick={onBrowse}>
            <FolderOpen className="h-3.5 w-3.5" />{" "}{tr("Browse")}</Button>
        </div>
      </div>
    </div>
  );
}

export function Settings() {
  const config = useApp((s) => s.config)!;
  const boot = useApp((s) => s.boot);
  const update = useApp((s) => s.update);
  const toast = useApp((s) => s.toast);
  // kept outside the page: a language change re-draws it, and the Language tab should stay open
  const [tab, setTabState] = useState<Tab>(lastTab);
  const setTab = (t: Tab) => {
    lastTab = t;
    setTabState(t);
  };
  const [layout, setLayout] = useState<LayoutInfo | null>(boot?.layout ?? null);
  const [confirmSetup, setConfirmSetup] = useState(false);
  const [autostart, setAutostart] = useState<{ enabled: boolean; currentExe: boolean } | null>(null);
  const err = (e: unknown) => String(e instanceof Error ? e.message : e);

  useEffect(() => {
    api.getAutostart().then(setAutostart).catch(() => setAutostart(null));
  }, []);

  const reloadLayout = async () => {
    await useApp.getState().saveNow();
    const l = await api.layout();
    setLayout(l);
    useApp.setState((s) => ({ boot: s.boot ? { ...s.boot, layout: l } : s.boot, plans: {} }));
    void useApp.getState().refreshTrainer();
  };

  const browseRoot = async () => {
    const dir = await pickFolder("Select the GTA folder", layout?.gtaRoot);
    if (!dir) return;
    const r = await api.validateInstall(dir);
    if (!r.package.valid) {
      toast({ kind: "error", title: tr("Not a valid installation"), body: `${dir}\n${r.package.message}` });
      return;
    }
    // a player's game folder (game_scarlett_master.exe in it) rather than the developer's GTA layout: use it as the game
    if (!r.root) {
      update((c) => void (c.paths.packageDir = dir));
      await reloadLayout();
      toast({ kind: "ok", title: tr("Game folder set"), body: dir });
      return;
    }
    update((c) => {
      c.paths.gtaRoot = r.root;
      c.paths.packageDir = null;
    });
    await reloadLayout();
    toast({ kind: "ok", title: tr("Installation root updated"), body: r.root });
  };
  const browsePackage = async () => {
    const dir = await pickFolder("Select the game package folder", layout?.packageDir);
    if (!dir) return;
    const r = await api.validateInstall(dir);
    if (!r.root && !r.package.valid) {
      toast({ kind: "error", title: tr("Not a game package"), body: r.package.message });
      return;
    }
    update((c) => {
      if (r.root) {
        c.paths.gtaRoot = r.root;
        c.paths.packageDir = null;
      } else {
        c.paths.packageDir = dir;
      }
    });
    await reloadLayout();
    toast({ kind: "ok", title: tr("Game package updated"), body: r.root ? r.package.path : dir });
  };
  const browseFurrvi = async () => {
    const dir = await pickFolder("Select the FurrVI folder", layout?.furrviDir);
    if (!dir) return;
    update((c) => void (c.paths.furrviDir = dir));
    await reloadLayout();
  };
  const toggleAutostart = async (v: boolean) => {
    try {
      setAutostart(await api.setAutostart(v));
    } catch (e) {
      toast({ kind: "error", title: tr("Startup setting not changed"), body: err(e) });
    }
  };

  const manifest = boot?.manifest;

  return (
    <div className="@container">
      <PageHeader
        image="/assets/pages/settings.webp"
        eyebrow={tr("Launcher. Paths. Version.")}
        title={tr("Settings")}
        description={tr("Launcher behaviour, installation paths and version information.")}
        right={<PageTabs label={tr("Settings sections")} tabs={TABS} value={tab} onChange={setTab} />}
      />

      <SectionLabel>{tr(TABS.find((t) => t.id === tab)?.label)}</SectionLabel>
      {/* each tab fills the width: groups sit side by side on wide windows, one column on small ones */}
      {tab === "general" && (
        <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-2">
          <Panel>
            <SettingRow
              icon={<Power />}
              title={tr("Launch on Windows startup")}
              description={autostart?.enabled && !autostart.currentExe ? tr("An older FurrVI entry is registered; toggle off and on to point it at this copy.") : tr("Adds a per-user startup entry. No administrator rights needed.")}
              control={<Switch label={tr("Launch on Windows startup")} checked={!!autostart?.enabled} disabled={!autostart || !isTauri} onChange={toggleAutostart} />}
            />
            <SettingRow
              icon={<MessageCircle />}
              title={tr("Discord status")}
              description={tr("Shows \"Playing FurrVI\" on your Discord profile while the launcher is open (and which build you're playing), with a Join today ! button to the FurrVI Discord.")}
              control={<Switch label={tr("Discord status")} checked={!config.app.discordPresenceOff} onChange={(v) => update((c) => void (c.app.discordPresenceOff = !v))} />}
            />
            <SettingRow
              icon={<MonitorUp />}
              title={tr("When the game starts")}
              control={
                <Select
                  label={tr("When the game starts")}
                  value={config.app.minimize}
                  onChange={(v) => update((c) => void (c.app.minimize = v as MinimizeBehavior))}
                  options={[
                    { value: "stay-open", label: tr("Keep FurrVI open") },
                    { value: "minimize-on-launch", label: tr("Minimize FurrVI") },
                  ]}
                />
              }
            />
            <SettingRow
              icon={<AppWindow />}
              title={tr("Open on")}
              description={tr("Which screen opens after the splash.")}
              control={
                <Select
                  label={tr("Open on")}
                  value={config.app.startup}
                  onChange={(v) => update((c) => void (c.app.startup = v as StartupBehavior))}
                  options={[
                    { value: "home", label: "Home" },
                    { value: "last-screen", label: tr("Last screen used") },
                  ]}
                />
              }
            />
          </Panel>
          <Panel>
            <SettingRow icon={<Zap />} title={tr("Reduce motion")} description={tr("Turns off background and page animations.")} control={<Switch label={tr("Reduce motion")} checked={config.app.reduceMotion} onChange={(v) => update((c) => void (c.app.reduceMotion = v))} />} />
            <SettingRow
              icon={<Wand2 />}
              title={tr("First-time setup")}
              description={tr("Run the guided setup again (installation, hardware, tier).")}
              control={
                <Button size="sm" onClick={() => setConfirmSetup(true)}>
                  <RotateCcw className="h-3.5 w-3.5" />{" "}{tr("Run setup")}</Button>
              }
            />
          </Panel>
        </div>
      )}

      {tab === "language" && (
        <div className="@container">
          <LanguagePicker />
          <p className="mt-4 text-[clamp(12.5px,1.3vh,14px)] text-muted">{tr("The launcher switches at once. Game text is not changed: the game keeps its own language setting.")}</p>
        </div>
      )}

      {tab === "themes" && (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-[clamp(14px,1.6vh,20px)]">
          {THEMES.map((t) => {
            const on = config.app.theme === t.id;
            const accent = t.swatch[2];
            return (
              <button
                key={t.id}
                onClick={() => update((c) => void (c.app.theme = t.id))}
                aria-pressed={on}
                className={cn(
                  "group relative cursor-pointer overflow-hidden rounded-2xl text-left outline-none transition-shadow focus-visible:ring-2 focus-visible:ring-white",
                  on ? "ring-2 ring-white" : "ring-1 ring-white/10 hover:ring-white/40",
                )}
              >
                {/* the preview is the theme's main colour, deepening to the bottom left, with soft light from the top right */}
                <div
                  className="relative h-[96px] overflow-hidden"
                  style={{
                    background: `radial-gradient(90% 120% at 100% 0%, rgb(255 255 255 / 0.38), rgb(255 255 255 / 0.08) 38%, transparent 62%), linear-gradient(200deg, ${accent} 0%, color-mix(in srgb, ${accent} 62%, black) 100%)`,
                  }}
                >
                  <span className="absolute inset-x-0 top-0 h-px bg-gradient-to-l from-white/60 via-white/15 to-transparent" />
                </div>
                <div className="glass-tile px-4 py-3">
                  <div className="text-[clamp(14px,1.5vh,16px)] font-semibold text-strong">{tr(t.name)}</div>
                  <div className="text-[clamp(11.5px,1.2vh,13px)] text-muted">{tr(t.blurb)}</div>
                </div>
              </button>
            );
          })}
        </div>
      )}

      {tab === "paths" && layout && (
        <Panel>
            <PathRow label={tr("Game installation root")} value={layout.gtaRoot} valid={layout.package.valid} detail={tr("The GTA folder that holds FurrVI, the tier launchers and the package.")} onBrowse={browseRoot} />
            <PathRow
              label={tr("Game package")}
              value={layout.packageDir}
              valid={layout.package.valid}
              detail={tr(layout.package.message)}
              onBrowse={browsePackage}
              onReset={config.paths.packageDir ? () => void (update((c) => void (c.paths.packageDir = null)), reloadLayout()) : undefined}
            />
            <PathRow
              label={tr("Builds folder")}
              value={config.paths.buildsDir ?? "Not chosen"}
              valid={!!config.paths.buildsDir}
              detail={tr("Where FurrVI keeps builds. Custom builds from GitHub are cloned into its custom folder.")}
              onBrowse={async () => {
                const dir = await pickFolder("Where should FurrVI keep your builds?", config.paths.buildsDir ?? undefined);
                if (dir) update((c) => void (c.paths.buildsDir = dir));
              }}
            />
            <PathRow
              label={tr("FurrVI directory")}
              value={layout.furrviDir}
              valid={true}
              detail={tr("Holds Sync-Trainer.ps1, paths.ps1 and the canonical dist trainer.")}
              onBrowse={browseFurrvi}
              onReset={config.paths.furrviDir ? () => void (update((c) => void (c.paths.furrviDir = null)), reloadLayout()) : undefined}
            />
        </Panel>
      )}

      {tab === "updates" && (
        <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-2">
          <div className="space-y-[clamp(16px,1.8vh,24px)]">
            <LauncherUpdatePanel version={boot?.appVersion} />
            <TierUpdatesPanel />
          </div>
          <Panel>
            <KV k="Launcher" v={tr("Checked against GitHub releases (furrVIco/furrVI-launcher)")} />
            <KV k="Game builds" v={tr("Checked against GitHub releases")} />
            <p className="mt-3 text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">{tr("The launcher and HIGH, MAX and ASTRA all update from their GitHub releases, and FurrVI asks before each update. The menu and emotes come with this launcher and are put into the game each time you play.")}</p>
          </Panel>
          {manifest && (
            <Panel>
              <div className="mb-1 flex items-center gap-2 text-[clamp(14px,1.5vh,16px)] font-medium text-strong">
                <SlidersHorizontal className="h-4 w-4 text-white/60" />{" "}{tr("Components")}</div>
              {Object.entries(manifest.components).map(([k, c]) => (
                <KV key={k} k={k.toUpperCase()} v={<span className="text-[clamp(12px,1.25vh,13.5px)]">{tr(c.label)}</span>} />
              ))}
            </Panel>
          )}
        </div>
      )}

      {tab === "account" && <AccountPanel />}

      {tab === "about" && (
        <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
          <Panel>
            <KV k="FurrVI" v={`${boot?.appVersion ?? "?"}`} />
            <div className="my-2">
              <Button size="sm" variant="secondary" onClick={() => setTab("updates")}>
                <Download className="size-3.5" /> {tr("Check for launcher updates")}
              </Button>
            </div>
            <KV k="Settings file" v={<span className="selectable break-all font-mono text-[clamp(11px,1.15vh,12.5px)]">{tr(boot?.configPath)}</span>} />
            <KV k="Launcher logs" v={<span className="selectable break-all font-mono text-[clamp(11px,1.15vh,12.5px)]">{tr(boot?.logsDir)}</span>} />
            <KV k="Config schema" v={`v${config.version}`} />
            <p className="mt-3 text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">{tr("FurrVI runs the MID and HIGH launcher scripts with your settings as parameters and never edits the frozen build, backups or the canonical trainer files.")}</p>
            {!isTauri && <div className="mt-2 text-[clamp(12px,1.25vh,13.5px)] text-warn">{tr("Preview mode: nothing here is read from disk.")}</div>}
          </Panel>
          <Panel>
            <Credits />
          </Panel>
        </div>
      )}

      <ConfirmDialog
        open={confirmSetup}
        onOpenChange={setConfirmSetup}
        title={tr("Run setup again?")}
        body={tr("Your current settings are kept; setup lets you re-check the installation and hardware and pick a tier.")}
        confirmLabel={tr("Start setup")}
        onConfirm={() => {
          setConfirmSetup(false);
          update((c) => void (c.onboardingComplete = false));
          useApp.getState().setPhase("onboarding");
        }}
      />
    </div>
  );
}
