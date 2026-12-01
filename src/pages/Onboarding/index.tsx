import { useEffect, useState, type ReactNode } from "react";
import { AlertTriangle, ArrowRight, Cpu, FolderOpen, GitBranch, MonitorCog } from "lucide-react";
import type { HardwareSummary, InstallCheck, Tier } from "@/types/api";
import { api, pickFolder } from "@/services/api";
import { useApp } from "@/stores/app";
import { ShaderModelRow } from "@/components/ShaderModelRow";
import { LogoMark, Wordmark } from "@/components/layout/brand";
import { GlassWindowControls, LOGO_CORNER, WINDOW_CORNER } from "@/components/layout/TitleBar";
import { Button } from "@/components/ui/button";
import { Callout, KV, Panel, Spinner, StatusIcon } from "@/components/ui/primitives";
import { Switch } from "@/components/ui/controls";
import { TIER_INFO, TierCard } from "@/components/launcher/TierCard";
import { openAddCustomBuild } from "@/components/launcher/CustomBuilds";
import { gbFromMb, yesNo } from "@/lib/format";
import { cn } from "@/lib/cn";

import { LANGS, language, tr } from "@/lib/i18n";
import { LanguagePicker } from "@/components/settings/LanguagePicker";
import { Flag } from "@/components/ui/flags";
// One type and spacing scale. Sizes follow the window height between the 960×720 minimum and the 1448×1086 default;
// the header and the column share one side margin so their edges line up.
const S = {
  edge: "px-[clamp(28px,4.4vw,64px)]",
  column: "w-full max-w-[clamp(860px,66vw,1000px)]",
  h1: "text-[length:clamp(32px,4.1vh,48px)] font-semibold leading-[1.08] tracking-[-0.025em] text-white",
  lead: "text-[length:clamp(14px,1.5vh,17px)] leading-relaxed text-white/60",
  body: "text-[length:clamp(13px,1.35vh,15px)]",
  title: "text-[length:clamp(14px,1.5vh,16px)] font-semibold tracking-[-0.01em] text-white",
  mono: "font-mono text-[length:clamp(11px,1.15vh,12.5px)] text-white/45",
  /** space between blocks: heading → panel → button */
  block: "mt-[clamp(22px,3vh,34px)]",
  pad: "p-[clamp(18px,2.4vh,28px)]",
  rule: "my-[clamp(14px,1.9vh,20px)] h-px bg-white/[0.08]",
  pill: "h-[clamp(40px,4.6vh,50px)] px-[clamp(20px,1.8vw,28px)] text-[length:clamp(14px,1.45vh,16px)]",
  pillSm: "h-[clamp(30px,3.4vh,36px)] px-3.5 text-[length:clamp(12.5px,1.3vh,14px)]",
  link: "cursor-pointer text-[length:clamp(14px,1.45vh,16px)] font-medium text-white/55 transition-colors duration-150 hover:text-white",
};

const WELCOME = "/assets/pages/welcome.webp";

// whether the language step was passed: kept outside the component, which is re-drawn when the language changes
let languageChosen = false;
/** The setup's "Custom build" choice: the Launch page opens "Add a custom build" after setup. */
let customChosen = false;
const SKYLINE = "/assets/furrvi-loader-bg.webp";

/**
 * First-run setup on one screen: the game and builds folder on the left, the PC and the tier on the right, then
 * "Continue to launcher". As in the old Game step, finishing needs a valid package and a builds folder; "Set up later"
 * finishes without them.
 */
export function Onboarding() {
  const [install, setInstall] = useState<InstallCheck | null>(null);
  const config = useApp((s) => s.config);
  const buildsDir = useApp((s) => s.config?.paths.buildsDir ?? null);
  const valid = !!install?.package.valid;
  const canFinish = valid && !!buildsDir;
  // the welcome picture (public/assets/pages/welcome.webp), or the skyline until there is one
  const [art, setArt] = useState(WELCOME);
  const [step, setStep] = useState<"language" | "setup">(languageChosen ? "setup" : "language");
  const lang = language();
  // the column stays on the art's dark side; its text reads in the language's direction
  const dir = LANGS.find((l) => l.id === lang)?.rtl ? "rtl" : "ltr";
  const finish = async () => {
    useApp.getState().update((c) => void (c.onboardingComplete = true));
    await useApp.getState().saveNow();
    useApp.setState({ screen: "home", phase: "app" });
    if (customChosen) openAddCustomBuild();
  };

  return (
    <div className="relative flex h-full flex-col overflow-hidden bg-base">
      {/* Full-window art, shaded like the app: a dark side for the column and a dark foot */}
      <div className="pointer-events-none absolute inset-0" aria-hidden>
        <img
          src={art}
          alt=""
          draggable={false}
          onError={() => setArt(SKYLINE)}
          className={cn(
            "absolute inset-0 h-full w-full select-none object-cover",
            art === SKYLINE ? "object-bottom" : "object-[72%_30%]",
          )}
        />
        <div className="absolute inset-0" style={{ background: "rgb(var(--shade) / 0.14)" }} />
        <div
          className="absolute inset-0"
          style={{
            background:
              "linear-gradient(90deg, rgb(var(--shade) / 0.92) 0%, rgb(var(--shade) / 0.7) 40%, rgb(var(--shade) / 0.18) 70%, transparent 88%)",
          }}
        />
        <div
          className="absolute inset-0"
          style={{
            background:
              "linear-gradient(180deg, rgb(var(--shade) / 0.5) 0%, transparent 18%, transparent 60%, rgb(var(--shade) / 0.5) 84%, rgb(var(--shade) / 0.88) 100%)",
          }}
        />
      </div>

      <header
        data-tauri-drag-region
        className={cn("drag-region relative z-20 flex h-[clamp(64px,7.4vh,84px)] shrink-0 items-center justify-between", S.edge)}
      >
        {/* the mark tucked into the top-left corner, on one line with the window buttons in the other corner */}
        <div data-tauri-drag-region className={LOGO_CORNER}>
          <LogoMark className="h-9 w-9" />
        </div>
        <GlassWindowControls className={WINDOW_CORNER} />
      </header>

      <main className={cn("relative z-10 flex min-h-0 flex-1 overflow-y-auto pb-[clamp(20px,3vh,40px)] [direction:ltr]", S.edge)}>
        {step === "language" ? (
          <div dir={dir} className={cn("my-auto py-4 @container", S.column)}>
            {/* "welcome" in each language, quietly, above the question */}
            <p className="label-micro flex flex-wrap gap-x-3 gap-y-1 text-white/45">
              {["Welcome", "Bienvenue", "Willkommen", "Wëllkomm", "Bienvenido", "Benvenuto", "Bem-vindo", "أهلاً بك", "بەخێربێیت"].map((w) => (
                <span key={w}>{w}</span>
              ))}
            </p>
            <h1 className={cn("mt-3", S.h1)}>{tr("Choose your language")}</h1>
            <p className={cn("mt-3", S.lead)}>{tr("FurrVI will use it everywhere. You can change it any time in Settings.")}</p>
            <div className={S.block}>
              <LanguagePicker size="lg" />
            </div>
            <div className={S.block}>
              <Button
                variant="primary"
                className={S.pill}
                disabled={!config}
                onClick={() => {
                  // English when nothing was picked
                  if (!useApp.getState().config?.app.language) useApp.getState().update((c) => void (c.app.language = lang));
                  languageChosen = true;
                  setStep("setup");
                }}
              >
                {tr("Continue")} <ArrowRight className="h-4 w-4 rtl:-scale-x-100" />
              </Button>
            </div>
          </div>
        ) : (
        <div dir={dir} className={cn("my-auto py-4", S.column)}>
          <div className="flex items-center justify-between gap-4">
            <p className="label-micro">{tr("Setup")}</p>
            {/* back to the language step */}
            <button type="button" onClick={() => setStep("language")} className={cn(S.link, "flex items-center gap-2 text-[length:clamp(12.5px,1.3vh,14px)]")}>
              <Flag lang={lang} className="h-4" />
              {LANGS.find((l) => l.id === lang)?.native}
            </button>
          </div>
          <h1 className={cn("mt-3", S.h1)}>{tr("Welcome to")}{" "}<Wordmark size="lg" className="ml-[0.08em] [&>img]:h-[0.8em]" />
          </h1>
          <p className={cn("mt-3", S.lead)}>{tr("Check your game and choose a tier. You can change these any time.")}</p>

          <Panel className={cn(S.block, S.pad, "grid grid-cols-[minmax(0,1fr)_1px_minmax(0,1.1fr)] gap-x-[clamp(20px,2.6vw,40px)]")}>
            <GameSection install={install} setInstall={setInstall} />
            <div className="bg-white/[0.08]" aria-hidden />
            <PcSection />
          </Panel>

          <div className={cn(S.block, "flex items-center gap-[clamp(16px,1.8vw,24px)]")}>
            <Button variant="primary" className={S.pill} onClick={finish} disabled={!config || !canFinish}>{tr("Continue to launcher")}{" "}<ArrowRight className="h-4 w-4" />
            </Button>
            {!valid && (
              <button type="button" onClick={finish} disabled={!config} className={cn(S.link, "disabled:pointer-events-none disabled:opacity-45")}>{tr("Set up later")}</button>
            )}
          </div>
        </div>
        )}
      </main>
    </div>
  );
}

/** The game package and the builds folder. */
function GameSection({ install, setInstall }: { install: InstallCheck | null; setInstall: (i: InstallCheck | null) => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const update = useApp((s) => s.update);
  const apply = (r: InstallCheck) => {
    setInstall(r);
    if (r.package.valid && r.root) {
      update((c) => {
        c.paths.gtaRoot = r.root;
        c.paths.packageDir = null;
        c.paths.furrviDir = null;
      });
    } else if (r.package.valid) {
      // a game folder of its own (a public install): MID / HIGH are downloaded builds that start with it
      update((c) => {
        c.paths.gtaRoot = r.package.path;
        c.paths.packageDir = r.package.path;
        c.paths.furrviDir = null;
      });
    }
  };
  useEffect(() => {
    if (install) return;
    setBusy(true);
    api
      .autoDetectInstall()
      .then((r) => (r ? apply(r) : setError("The game package was not found in the known location.")))
      .catch((e) => setError(String(e instanceof Error ? e.message : e)))
      .finally(() => setBusy(false));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const browse = async () => {
    const dir = await pickFolder("Select your game folder (the one with game_scarlett_master.exe)");
    if (!dir) return;
    setBusy(true);
    setError(null);
    try {
      const r = await api.validateInstall(dir);
      apply(r);
      if (!r.package.valid) setError(`${dir}: ${r.package.message}`);
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setBusy(false);
    }
  };
  const valid = !!install?.package.valid;
  return (
    <section className="min-w-0">
      <p className="label-micro mb-[clamp(8px,1.2vh,12px)]">{tr("Game")}</p>
      {busy ? (
        <div className="flex min-h-[clamp(32px,3.6vh,38px)] items-center">
          <Spinner label={tr("Looking for the game…")} />
        </div>
      ) : (
        <>
          <Row
            status={install ? (valid ? "ok" : "fail") : "warn"}
            title={install ? (valid ? tr("Game package found") : tr("Game package not found")) : tr("No game folder detected")}
            action={
              <Button onClick={browse} disabled={busy} variant={valid ? "secondary" : "primary"} className={S.pillSm}>
                <FolderOpen className="h-3.5 w-3.5" /> {valid ? tr("Change…") : tr("Choose…")}
              </Button>
            }
          >
            {install ? (
              <>
                <div className={cn("selectable truncate", S.mono)} title={tr(install.package.path)}>
                  {tr(install.package.path)}
                </div>
                <ul className="mt-1.5 flex flex-wrap gap-x-4 gap-y-1">
                  {install.package.files.map((f) => (
                    <li
                      key={f.label}
                      className={cn("flex min-w-0 items-center gap-1.5", !f.present && !f.label.endsWith(".exe") && "opacity-60")}
                      title={f.present || f.label.endsWith(".exe") ? undefined : tr("Added on the first launch")}
                    >
                      {/* only the game's own exe is needed; the .viper copy and the FurrVI menu files are made on the first launch */}
                      <StatusIcon status={f.present ? "ok" : f.label.endsWith(".exe") ? "fail" : "unknown"} className="h-3.5 w-3.5" />
                      <span className={cn("truncate", S.mono)}>{tr(f.label)}</span>
                    </li>
                  ))}
                </ul>
                {valid && install.package.files.some((f) => !f.present) && (
                  <p className={cn("mt-1.5 text-muted", S.body)}>{tr("The greyed-out files are added by FurrVI when you first launch the game. Nothing to do.")}</p>
                )}
              </>
            ) : (
              <p className={cn("text-muted", S.body)}>{tr("Pick the folder that contains your GTA installation.")}</p>
            )}
          </Row>
          {valid && (
            <>
              <div className={S.rule} />
              <BuildsFolder gtaRoot={install!.root} />
            </>
          )}
        </>
      )}
      {error && (
        <p className={cn("mt-3 flex gap-2 text-bad", S.body)}>
          <AlertTriangle className="mt-[0.2em] h-4 w-4 shrink-0" />
          <span className="min-w-0 break-words">{tr(error)}</span>
        </p>
      )}
    </section>
  );
}

/** A row: status, title and an action on one line, details under the title. */
function Row({
  status,
  title,
  action,
  children,
}: {
  status: "ok" | "warn" | "fail";
  title: string;
  action?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3">
      <div className="flex min-h-[clamp(30px,3.4vh,36px)] items-center">
        <StatusIcon status={status} className="h-[18px] w-[18px]" />
      </div>
      <div className="flex min-h-[clamp(30px,3.4vh,36px)] items-center justify-between gap-3">
        <span className={cn("truncate", S.title)}>{tr(title)}</span>
        {tr(action)}
      </div>
      <div className="col-start-2 min-w-0">{tr(children)}</div>
    </div>
  );
}

/** Where builds live: custom builds are cloned into `<folder>\custom`. */
function BuildsFolder({ gtaRoot }: { gtaRoot: string | null }) {
  const buildsDir = useApp((s) => s.config?.paths.buildsDir ?? null);
  const update = useApp((s) => s.update);
  const suggested = gtaRoot ? `${gtaRoot}\\FurrVI-builds` : null;
  useEffect(() => {
    if (!buildsDir && suggested) update((c) => void (c.paths.buildsDir = suggested));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [suggested]);
  const choose = async () => {
    const dir = await pickFolder("Where should FurrVI keep your builds?", buildsDir ?? suggested ?? undefined);
    if (dir) update((c) => void (c.paths.buildsDir = dir));
  };
  return (
    <Row
      status={buildsDir ? "ok" : "warn"}
      title={tr("Builds folder")}
      action={
        <Button onClick={choose} variant="secondary" className={S.pillSm}>
          <FolderOpen className="h-3.5 w-3.5" /> {buildsDir ? tr("Change…") : tr("Choose…")}
        </Button>
      }
    >
      <div className={cn("selectable truncate", S.mono)} title={buildsDir ?? undefined}>
        {buildsDir ?? tr("Not chosen yet")}
      </div>
      <p className={cn("mt-1.5 text-muted", S.body)}>{tr("Custom builds from GitHub go in its")}{" "}<span className="font-mono">{tr("custom")}</span>{" "}{tr("folder.")}</p>
    </Row>
  );
}

/** The PC as a few lines, then MID and HIGH with the recommended one chosen. */
function PcSection() {
  const hw = useApp((s) => s.hardware);
  const config = useApp((s) => s.config);
  const update = useApp((s) => s.update);
  const [scanning, setScanning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [touched, setTouched] = useState(false);
  const scan = async () => {
    setScanning(true);
    setError(null);
    try {
      useApp.getState().setHardware(await api.detectHardware(true));
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setScanning(false);
    }
  };
  useEffect(() => {
    void scan();
  }, []);
  const rec = hw?.recommendation.tier ?? "mid";
  // the recommended tier is chosen for you, until you pick one yourself
  useEffect(() => {
    if (!touched && hw && config && config.selectedTier !== rec) update((c) => void (c.selectedTier = rec));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hw]);
  const [custom, setCustom] = useState(customChosen);
  const choose = (t: Tier) => {
    setTouched(true);
    customChosen = false;
    setCustom(false);
    update((c) => void (c.selectedTier = t));
  };
  const chooseCustom = () => {
    customChosen = !custom;
    setCustom(!custom);
  };

  const g = hw?.report.gpu;
  const busy = scanning || !hw;
  const reqs = hw?.requirements ?? [];
  const missing = reqs.filter((r) => r.status !== "pass");
  const rows = [
    { label: tr("GPU"), value: g ? `${g.name} (${gbFromMb(g.dedicatedVramMb)})` : "Not detected", ok: !!g },
    { label: tr("CPU"), value: hw?.report.cpu.name ?? "", ok: !!hw && hw.report.cpu.name !== "Unknown" },
    { label: tr("Memory"), value: hw ? `${gbFromMb(hw.report.memory.installedMb ?? hw.report.memory.visibleMb)} RAM` : "", ok: !!hw?.report.memory.visibleMb },
    {
      label: tr("Checks"),
      value: missing.length ? tr("{0} of {1} met · {2}", reqs.length - missing.length, reqs.length, missing.map((m) => tr(m.label)).join(", ")) : tr("All {0} met", reqs.length),
      ok: !missing.length,
      title: reqs.map((r) => `${r.label}: ${r.detail}`).join("\n"),
    },
  ];
  const sel = config?.selectedTier ?? rec;
  const caps = hw?.capabilities;
  const highLocked = !!caps && !caps.highAllowed;

  return (
    <section className="min-w-0">
      <p className="label-micro mb-[clamp(8px,1.2vh,12px)]">{tr("Your PC")}</p>
      <ul className="space-y-[clamp(6px,0.9vh,10px)]">
        {rows.map((r) => (
          <li key={r.label} className={cn("flex items-center gap-3", S.body)} title={busy ? undefined : (r.title ?? r.value)}>
            <StatusIcon status={busy ? "loading" : r.ok ? "ok" : r.label === "Checks" ? "warn" : "unknown"} className="h-4 w-4" />
            <span className="w-[clamp(60px,5.4vw,76px)] shrink-0 text-muted">{tr(r.label)}</span>
            <span className="min-w-0 truncate font-medium text-white">{busy ? tr("Checking…") : r.value}</span>
          </li>
        ))}
      </ul>
      {error && <p className={cn("mt-2 text-bad", S.body)}>{tr(error)}</p>}
      {!busy &&
        [...hw.recommendation.warnings, ...hw.report.errors].map((w) => (
          <p key={w} className={cn("mt-2 text-warn/90", S.body)}>
            {tr(w)}
          </p>
        ))}

      <div className={S.rule} />

      {!hw || !config ? (
        <Spinner label={tr("Waiting for hardware detection…")} />
      ) : (
        <>
          <div className="grid grid-cols-2 gap-2.5">
            {(["mid", "high"] as Tier[]).map((t) => (
              <TierCard
                key={t}
                tier={t}
                selected={sel === t && !custom}
                recommended={rec === t}
                locked={t === "high" && highLocked}
                lockedReason="HIGH needs a supported NVIDIA RTX GPU."
                onSelect={() => choose(t)}
              />
            ))}
          </div>
          {/* a third way in, for PCs MID / HIGH don't suit (under 8 GB of video memory, no RTX card...) */}
          <button
            type="button"
            onClick={chooseCustom}
            aria-pressed={custom}
            className={cn(
              "mt-2.5 flex w-full cursor-pointer items-center gap-3 rounded-2xl px-4 py-3 text-left ring-1 transition-all",
              custom ? "bg-white/[0.12] ring-white" : "bg-white/[0.04] ring-white/15 hover:bg-white/[0.08] hover:ring-white/35",
            )}
          >
            <GitBranch className="h-4 w-4 shrink-0 text-white/80" />
            <span className="min-w-0">
              <span className="block font-display text-[length:clamp(13px,1.4vh,15px)] font-semibold uppercase tracking-[-0.01em] text-white">{tr("Custom build")}</span>
              <span className={cn("block text-muted", S.body)}>{tr("A VIctory build from GitHub, compiled on your PC (FurrVI installs what it needs). For PCs MID and HIGH don't suit.")}</span>
            </span>
          </button>
          <p className={cn("mt-2.5 text-muted", S.body)}>
            {custom ? tr("After setup, FurrVI opens \"Add a custom build\" on the Launch page.") : highLocked ? tr("HIGH needs a supported NVIDIA RTX GPU.") : tr(TIER_INFO[sel].short)}
          </p>
          {missing.length > 0 && <p className={cn("mt-1.5 text-soft", S.body)}>{tr("The checks are advice, not a lock: you can still continue with any choice.")}</p>}
          {caps?.rtxSource === "unknown" && (
            <div className="mt-3 flex items-center justify-between gap-4">
              <span className={cn("text-soft", S.body)}>{tr("GPU not identified. Is it an NVIDIA RTX card?")}</span>
              <Switch
                label={tr("My GPU is an NVIDIA RTX card")}
                checked={!!config.hardwareOverrides.assumeRtx}
                onChange={(v) => update((c) => void (c.hardwareOverrides.assumeRtx = v))}
              />
            </div>
          )}
        </>
      )}
    </section>
  );
}

export function HardwareOverview({ hw, scanning, requirementsOnly }: { hw: HardwareSummary; scanning?: boolean; requirementsOnly?: boolean }) {
  const g = hw.report.gpu;
  const c = hw.report.cpu;
  return (
    <div className={cn("mt-6 grid grid-cols-2 gap-4 transition-opacity", scanning && "opacity-60")}>
      {!requirementsOnly && (
      <>
      <Panel>
        <div className="mb-2 flex items-center gap-2 text-sm font-semibold text-strong">
          <MonitorCog className="h-4 w-4 text-white/60" />{" "}{tr("GPU")}</div>
        <KV k="Name" v={g?.name ?? "Unknown"} />
        <KV k="Dedicated VRAM" v={gbFromMb(g?.dedicatedVramMb)} />
        <KV k="RTX" v={g ? (g.isRtx ? `Yes${g.rtxGeneration ? ` (${g.rtxGeneration} series)` : ""}` : "No") : "Unknown"} />
        <ShaderModelRow hw={hw} />
        <KV k="Resizable BAR" v={g?.resizableBar === "enabled" ? "On" : g?.resizableBar === "not-reported" ? "Not reported" : "Unknown"} tone={g?.resizableBar === "enabled" ? "ok" : "muted"} />
      </Panel>
      <Panel>
        <div className="mb-2 flex items-center gap-2 text-sm font-semibold text-strong">
          <Cpu className="h-4 w-4 text-white/60" />{" "}{tr("CPU and memory")}</div>
        <KV k="Processor" v={c.name} />
        <KV k="Cores / threads" v={`${c.physicalCores ?? "?"} / ${c.logicalCores ?? "?"}`} />
        <KV k="CCDs" v={c.ccdCount != null ? `${c.ccdCount}${c.dualCcdRyzen ? " (dual-CCD Ryzen)" : ""}` : "Unknown"} />
        <KV k="AVX2" v={yesNo(c.avx2)} />
        <KV k="RAM installed / free" v={`${gbFromMb(hw.report.memory.installedMb)} / ${gbFromMb(hw.report.memory.availableMb)}`} />
      </Panel>
      </>
      )}
      <Panel className="col-span-2">
        <div className="mb-3 flex items-center justify-between">
          <div className="text-sm font-semibold text-strong">{tr("Requirements")}</div>
          <div className="flex gap-3 text-2xs text-muted">
            <span className="flex items-center gap-1"><StatusIcon status="ok" className="h-3 w-3" />{" "}{tr("Detected")}</span>
            <span className="flex items-center gap-1"><StatusIcon status="fail" className="h-3 w-3" />{" "}{tr("Unsupported")}</span>
            <span className="flex items-center gap-1"><StatusIcon status="unknown" className="h-3 w-3" />{" "}{tr("Unknown")}</span>
          </div>
        </div>
        <ul className="grid grid-cols-2 gap-x-6 gap-y-2">
          {hw.requirements.map((r) => (
            <li key={r.id} className="flex items-start gap-2 text-sm">
              <StatusIcon status={r.status} className="mt-0.5" />
              <div>
                <div className="text-strong">{tr(r.label)}</div>
                <div className="text-xs text-muted">{tr(r.detail)}</div>
              </div>
            </li>
          ))}
        </ul>
        {hw.report.errors.map((e) => (
          <Callout key={e} className="mt-3">{tr(e)}</Callout>
        ))}
      </Panel>
    </div>
  );
}
