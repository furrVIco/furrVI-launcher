import { useEffect, useRef, useState } from "react";
import { LauncherUpdatePanel, TierUpdatesPanel } from "@/components/launcher/TierBuilds";
import { AppWindow, Download, Languages, FolderOpen, Info, MessageCircle, MonitorUp, Palette, Power, RotateCcw, Settings2, SlidersHorizontal, Wand2, Zap } from "lucide-react";
import type { LayoutInfo, MinimizeBehavior, StartupBehavior } from "@/types/api";
import { api, isTauri, pickFolder, pickImageFile } from "@/services/api";
import { useApp } from "@/stores/app";
import { KV, PageHeader, PageTabs, Panel, SectionLabel, StatusIcon } from "@/components/ui/primitives";
import { Select, Switch } from "@/components/ui/controls";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/dialog";
import { SettingRow } from "@/components/settings/SettingRow";
import { THEMES } from "@/lib/themes";
import { addCustomTheme, addCustomThemeFromPath, deleteCustomTheme, useCustomArt } from "@/lib/customThemes";
import { invoke } from "@tauri-apps/api/core";
import { language, type Lang } from "@/lib/i18n";

/** The pictures on the theme cards that have one (the rest show their colours). */
const THEME_PICTURE: Partial<Record<string, string>> = { night: "/assets/home-hero.webp", og: "/assets/themes/og/hero.webp" };
import { cn } from "@/lib/cn";
import { Credits } from "@/components/settings/Credits";
import { AccountPanel } from "@/components/settings/Account";
import { GuestLocked, useGuest } from "@/components/layout/GuestLocked";
import { FileText, ImagePlus, MoreHorizontal, Trash2, UserRound } from "lucide-react";
import { LegalDialog } from "@/pages/Auth";
import type { LegalDoc } from "@/lib/legal";

import { tr } from "@/lib/i18n";
import { LanguagePicker } from "@/components/settings/LanguagePicker";
type Tab = "general" | "account" | "language" | "themes" | "paths" | "updates" | "about";
let lastTab: Tab = "general";
/** Opens Settings on this tab next (the account menu's "Account settings"), and switches an open Settings to it. */
export function showSettingsTab(t: Tab) {
  lastTab = t;
  window.dispatchEvent(new CustomEvent("furrvi:settings-tab", { detail: t }));
}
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
  const guest = useGuest();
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
  useEffect(() => {
    const on = (e: Event) => setTabState((e as CustomEvent<Tab>).detail);
    window.addEventListener("furrvi:settings-tab", on);
    return () => window.removeEventListener("furrvi:settings-tab", on);
  }, []);
  const [layout, setLayout] = useState<LayoutInfo | null>(boot?.layout ?? null);
  const [confirmSetup, setConfirmSetup] = useState(false);
  const [doc, setDoc] = useState<LegalDoc | null>(null);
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
          <LanguageTab />
        </div>
      )}

      {tab === "themes" && (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-[clamp(14px,1.6vh,20px)]">
          {THEMES.map((t) => {
            const on = config.app.theme === t.id && !config.app.customTheme;
            const accent = t.swatch[2];
            return (
              <ThemeCard
                key={t.id}
                on={on}
                name={tr(t.name)}
                blurb={tr(t.blurb)}
                onPick={() => update((c) => void ((c.app.theme = t.id), (c.app.customTheme = null)))}
                background={`radial-gradient(90% 120% at 100% 0%, rgb(255 255 255 / 0.38), rgb(255 255 255 / 0.08) 38%, transparent 62%), linear-gradient(200deg, ${accent} 0%, color-mix(in srgb, ${accent} 62%, black) 100%)`}
              >
                {/* Default shows FurrVI's character art, OG its own art, Luxembourg the flag the Language tab uses */}
                {THEME_PICTURE[t.id] && <img src={THEME_PICTURE[t.id]} alt="" draggable={false} className="absolute inset-0 h-full w-full object-cover object-[70%_25%]" />}
                {t.id === "luxembourg" && (
                  // the Language tab's flag, edge to edge
                  <span className="absolute inset-0 grid grid-rows-3">
                    <span className="bg-[#EA141D]" />
                    <span className="bg-white" />
                    <span className="bg-[#51ADDA]" />
                  </span>
                )}
              </ThemeCard>
            );
          })}
          {(config.app.customThemes ?? []).map((t) => (
            <CustomThemeCard key={t.id} id={t.id} name={t.name} on={config.app.customTheme === t.id} />
          ))}
          <UploadThemeCard />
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

      {tab === "account" && (guest ? <GuestLocked feature="account" /> : <AccountPanel />)}

      {tab === "about" && (
        <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
          {/* left: the launcher, then its legal documents right under it; right: the credits */}
          <div className="grid gap-[clamp(16px,1.8vh,24px)]">
            <Panel>
              <div className="flex items-center justify-between gap-4">
                <div>
                  <div className="text-[clamp(15px,1.6vh,17px)] font-semibold text-strong">FurrVI</div>
                  <div className="text-[clamp(12px,1.25vh,13.5px)] text-muted">{tr("Version {0}", boot?.appVersion ?? "?")}</div>
                </div>
                <Button size="sm" variant="secondary" onClick={() => setTab("updates")}>
                  <Download className="size-3.5" /> {tr("Check for updates")}
                </Button>
              </div>
              <dl className="mt-4 space-y-3 border-t border-white/[0.06] pt-4">
                <AboutRow label="Settings file" mono>{boot?.configPath}</AboutRow>
                <AboutRow label="Launcher logs" mono>{boot?.logsDir}</AboutRow>
                <AboutRow label="Config schema">{`v${config.version}`}</AboutRow>
              </dl>
              {!isTauri && <div className="mt-3 text-[clamp(12px,1.25vh,13.5px)] text-warn">{tr("Preview mode: nothing here is read from disk.")}</div>}
            </Panel>
            <Panel>
              <div className="flex flex-wrap gap-2">
                <Button size="sm" onClick={() => setDoc("terms")}><FileText className="h-3.5 w-3.5" /> {tr("Terms of Service")}</Button>
                <Button size="sm" onClick={() => setDoc("privacy")}><FileText className="h-3.5 w-3.5" /> {tr("Privacy Policy")}</Button>
              </div>
              <p className="mt-3 text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">{tr("To see or export your account data, ask on the FurrVI Discord.")}</p>
            </Panel>
          </div>
          <Panel>
            <Credits />
          </Panel>
          <LegalDialog doc={doc} onClose={() => setDoc(null)} />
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

/** Settings → Language: pick a card, then Save and restart (the launcher reopens in that language). */
function LanguageTab() {
  const current = (useApp((s) => s.config?.app.language) || language()) as Lang;
  const [pick, setPick] = useState<Lang>(current);
  const [busy, setBusy] = useState(false);
  const changed = pick !== current;
  const saveAndRestart = async () => {
    setBusy(true);
    useApp.getState().update((c) => void (c.app.language = pick));
    await useApp.getState().saveNow();
    if (isTauri) await invoke("restart_launcher");
    else setBusy(false);
  };
  return (
    <>
      <LanguagePicker size="xl" value={pick} onSelect={setPick} />
      {changed && (
        <div className="mt-[clamp(16px,2vh,24px)] flex justify-end">
          <Button variant="primary" size="lg" loading={busy} onClick={() => void saveAndRestart()}>
            <RotateCcw className="h-4 w-4" />{" "}{tr("Save and restart")}
          </Button>
        </div>
      )}
    </>
  );
}

/** About's rows: the name above, the value under it, both left-aligned (long paths wrap without a ragged edge). */
function AboutRow({ label, mono, children }: { label: string; mono?: boolean; children: React.ReactNode }) {
  return (
    <div>
      <dt className="text-[clamp(11.5px,1.2vh,12.5px)] text-muted">{tr(label)}</dt>
      <dd className={cn("selectable mt-0.5 break-all text-strong", mono ? "font-mono text-[clamp(11.5px,1.2vh,12.5px)]" : "text-[clamp(13px,1.4vh,14.5px)]")}>{children}</dd>
    </div>
  );
}

/** A theme card: the preview fills the card to its rounded edge (the ring is drawn over it, not around it). */
function ThemeCard({ on, name, blurb, onPick, background, menu, children }: { on: boolean; name: string; blurb: string; onPick: () => void; background: string; menu?: React.ReactNode; children?: React.ReactNode }) {
  return (
    <div className="group relative isolate overflow-hidden rounded-2xl [transform:translateZ(0)]">
      <button type="button" onClick={onPick} aria-pressed={on} className="block w-full cursor-pointer text-left" style={{ outline: "none" }}>
        <div className="relative h-[96px] overflow-hidden" style={{ background }}>
          {children}
        </div>
        <div className="glass-tile px-4 py-3">
          <div className="truncate text-[clamp(14px,1.5vh,16px)] font-semibold text-strong">{name}</div>
          <div className="truncate text-[clamp(11.5px,1.2vh,13px)] text-muted">{blurb}</div>
        </div>
      </button>
      {menu}
      <span
        aria-hidden
        className={cn(
          "pointer-events-none absolute inset-0 rounded-[inherit] ring-inset transition-shadow",
          on ? "ring-2 ring-white" : "ring-1 ring-white/10 group-hover:ring-white/40 group-has-[:focus-visible]:ring-2 group-has-[:focus-visible]:ring-white",
        )}
      />
    </div>
  );
}

function CustomThemeCard({ id, name, on }: { id: string; name: string; on: boolean }) {
  const update = useApp((s) => s.update);
  const art = useCustomArt(id);
  const [open, setOpen] = useState(false);
  const [confirm, setConfirm] = useState(false);
  useEffect(() => {
    if (!open) return;
    const close = () => setOpen(false);
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  return (
    <>
      <ThemeCard
        on={on}
        name={name}
        blurb={tr("Your picture, on the Default colours.")}
        onPick={() => update((c) => void ((c.app.theme = "night"), (c.app.customTheme = id)))}
        background="linear-gradient(200deg, #2a2a30, #0b0b0c)"
        menu={
          <div className="absolute right-2 top-2 z-10" onMouseDown={(e) => e.stopPropagation()}>
            <button
              type="button"
              aria-label={tr("More")}
              aria-haspopup="menu"
              aria-expanded={open}
              onClick={() => setOpen((o) => !o)}
              className="grid size-8 place-items-center rounded-full bg-black/55 text-white/85 backdrop-blur transition-colors hover:bg-black/75 hover:text-white"
              style={{ outline: "none" }}
            >
              <MoreHorizontal className="size-4" />
            </button>
            {open && (
              <div role="menu" className="absolute right-0 top-[calc(100%+6px)] w-40 rounded-xl bg-[color-mix(in_srgb,var(--surface-1)_96%,transparent)] p-1 shadow-2xl ring-1 ring-[var(--surface-line)] backdrop-blur-xl">
                <button
                  role="menuitem"
                  type="button"
                  onClick={() => (setOpen(false), setConfirm(true))}
                  className="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] text-red-300 transition-colors hover:bg-white/[0.08]"
                >
                  <Trash2 className="size-4" />
                  {tr("Delete")}
                </button>
              </div>
            )}
          </div>
        }
      >
        {art && <img src={art} alt="" draggable={false} className="absolute inset-0 h-full w-full object-cover" />}
      </ThemeCard>
      <ConfirmDialog
        open={confirm}
        onOpenChange={setConfirm}
        title={tr("Delete {0}?", name)}
        body={tr("The theme and its picture are removed. The launcher goes back to Default if it was in use.")}
        confirmLabel={tr("Delete")}
        danger
        onConfirm={() => void (setConfirm(false), deleteCustomTheme(id))}
      />
    </>
  );
}

/** The last card: pick a picture and it becomes a theme. */
function UploadThemeCard() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const run = (picture: Promise<void>) => {
    setBusy(true);
    setError(null);
    picture
      .catch(() => setError(tr("That picture couldn't be used.")))
      .finally(() => setBusy(false));
  };
  return (
    <>
      <input
        ref={input}
        type="file"
        accept="image/png,image/jpeg,image/webp"
        className="sr-only"
        tabIndex={-1}
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = "";
          if (file) run(addCustomTheme(file));
        }}
      />
      <button
        type="button"
        disabled={busy}
        onClick={async () => {
          // In the app the webview's file input doesn't open the picker: use the launcher's own dialog.
          if (!isTauri) return input.current?.click();
          const path = await pickImageFile();
          if (path) run(addCustomThemeFromPath(path));
        }}
        className={cn(
          "relative flex min-h-[150px] cursor-pointer flex-col items-center justify-center gap-2 rounded-2xl border-2 border-dashed border-white/15 px-4 text-center transition-colors hover:border-white/40 hover:bg-white/[0.03] focus-visible:border-white",
          busy && "pointer-events-none opacity-60",
        )}
      >
        <ImagePlus className="size-7 text-white/70" />
        <div className="text-[clamp(14px,1.5vh,16px)] font-semibold text-strong">{busy ? tr("Adding…") : tr("Upload image")}</div>
        <div className="text-[clamp(11.5px,1.2vh,13px)] text-muted">{error ?? tr("PNG, JPG or WebP. It becomes the launcher's background.")}</div>
      </button>
    </>
  );
}
