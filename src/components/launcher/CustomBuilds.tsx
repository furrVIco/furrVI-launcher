import { useCallback, useEffect, useRef, useState } from "react";
import { AlertTriangle, ArrowRight, Cpu, FolderOpen, GitBranch, Hammer, Loader2, Pencil, Play, Plus, Settings, Trash2 } from "lucide-react";
import { precompileOnly, precompileThenPlay, shouldNudge } from "@/components/launcher/GameControls";
import { CustomBuildSettings } from "@/components/launcher/CustomBuildSettings";
import type { CustomStatus, CustomTools } from "@/types/api";
import { api, isTauri, pickFolder } from "@/services/api";
import { useApp } from "@/stores/app";
import { Button } from "@/components/ui/button";
import { ConfirmDialog, Dialog } from "@/components/ui/dialog";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
const STATE_LABEL: Record<CustomStatus["state"], string> = {
  installing: "Installing",
  ready: "Ready",
  failed: "Failed",
  "not-built": "Not built",
  missing: "Folder missing",
};

/** Set when something asks for "Add a custom build" before the Launch page is there (the onboarding's Custom choice). */
let pendingAdd = false;
/** Opens "Add a custom build" on the Launch page, now or as soon as it shows. */
export function openAddCustomBuild() {
  pendingAdd = true;
  window.dispatchEvent(new Event("furrvi:add-custom"));
}

/**
 * The Launch page's custom-builds entry: a small link (styled by the page through `className`) that opens the list of
 * VIctory forks added from GitHub (build, play, details). With no builds yet it goes straight to adding one.
 */
export function CustomBuildsAction({ className, card }: { className?: string; card?: boolean }) {
  const toast = useApp((s) => s.toast);
  const running = useApp((s) => s.runtime?.running ?? false);
  const [builds, setBuilds] = useState<CustomStatus[]>([]);
  const [listOpen, setListOpen] = useState(false);
  const [adding, setAdding] = useState(false);
  const [detail, setDetail] = useState<string | null>(null);
  const [removing, setRemoving] = useState<CustomStatus | null>(null);
  const [gear, setGear] = useState<CustomStatus | null>(null);
  const [editing, setEditing] = useState<{ id: string; name: string } | null>(null);
  const err = (e: unknown) => String(e instanceof Error ? e.message : e);
  // the one-time "install the build tools?" question, and what to run once it is answered
  const [toolsAsk, setToolsAsk] = useState<{ tools: CustomTools; run: (installTools: boolean) => Promise<void> } | null>(null);
  /** Runs `run` straight away when this PC can build, else asks first to install Rust / the C++ build tools. */
  const withTools = async (run: (installTools: boolean) => Promise<void>, dir?: string) => {
    // a ready-made build (victory.exe, or a larp release) is not built: no tools needed
    if (dir && (await api.customReady(dir).catch(() => false))) return run(false);
    const tools = await api.customTools().catch(() => null);
    if (!tools || (tools.cargo && tools.msvc)) return run(false);
    setToolsAsk({ tools, run });
  };

  const refresh = useCallback(async () => setBuilds(await api.customList().catch(() => [])), []);
  useEffect(() => void refresh(), [refresh]);
  // the onboarding's Custom choice (or anything else) asking for the Add dialog
  useEffect(() => {
    const open = () => {
      pendingAdd = false;
      setAdding(true);
    };
    if (pendingAdd) open();
    window.addEventListener("furrvi:add-custom", open);
    return () => window.removeEventListener("furrvi:add-custom", open);
  }, []);
  const installing = builds.some((b) => b.state === "installing");
  // a build that finishes says so, failed or not, even with the list closed
  const lastStates = useRef<Record<string, string>>({});
  useEffect(() => {
    for (const b of builds) {
      const was = lastStates.current[b.build.id];
      if (was === "installing" && b.state === "ready") toast({ kind: "ok", title: tr("{0} is built", b.build.name), body: b.exe ?? undefined });
      if (was === "installing" && b.state === "failed") toast({ kind: "error", title: tr("{0} did not build", b.build.name), body: [b.message, ...b.logTail.slice(-3)].join("\n") });
      lastStates.current[b.build.id] = b.state;
    }
  }, [builds, toast]);
  /** A fork's source folder on this PC (e.g. FurrVI-builds\custom\bc), picked by hand: added and built where it is. */
  const importFolder = async () => {
    const dir = await pickFolder(tr("Folder with victory.exe, or a VIctory fork's source (Cargo.toml and apps\\)"));
    if (!dir) return;
    await withTools(async (installTools) => {
      try {
        const st = await api.customAdd(dir, null, undefined, installTools);
        const ready = st.state === "ready";
        toast({ kind: "ok", title: tr(ready ? "Added, ready to play" : "Imported, building"), body: ready ? tr("Plays as it is: {0}", st.exe ?? dir) : tr("Built where it is: {0}", dir) });
        setListOpen(true);
        await refresh();
      } catch (e) {
        toast({ kind: "error", title: tr("Could not import the folder"), body: err(e) });
      }
    }, dir);
  };
  useEffect(() => {
    if (!installing) return;
    const t = setInterval(() => void refresh(), 2000);
    return () => clearInterval(t);
  }, [installing, refresh]);

  // never pre-compiled (or the build changed): offer that before the start, as MID and HIGH do
  const [nudge, setNudge] = useState<CustomStatus | null>(null);
  const [noAsk, setNoAsk] = useState(false);
  const play = async (b: CustomStatus, skipNudge = false) => {
    if (!skipNudge && (await shouldNudge(`custom:${b.build.id}`))) {
      setNoAsk(false);
      setNudge(b);
      return;
    }
    // the popup closes as the game starts; a failed launch shows its toast over the Launch page
    setListOpen(false);
    setDetail(null);
    // the same launching screen as MID and HIGH, followed through the launch call and the game process
    const since = Date.now();
    useApp.getState().setLaunching({ tier: "mid", since, custom: b.build.name, shaders: useApp.getState().launching?.shaders });
    try {
      await api.customLaunch(b.build.id);
      const cur = useApp.getState().launching;
      if (cur?.since === since) useApp.getState().setLaunching({ ...cur, started: true });
      setTimeout(() => void useApp.getState().refreshRuntime(), 3000);
    } catch (e) {
      if (useApp.getState().launching?.since === since) useApp.getState().setLaunching(null);
      toast({ kind: "error", title: tr("Launch failed"), body: err(e) });
    }
  };
  const rebuild = (b: CustomStatus) =>
    withTools(async (installTools) => {
      try {
        await api.customRebuild(b.build.id, installTools);
        await refresh();
      } catch (e) {
        toast({ kind: "error", title: tr("Could not start the build"), body: err(e) });
      }
    });
  // the nickname only: the folder, branch and id stay as they are
  const rename = async () => {
    const e = editing;
    if (!e) return;
    setEditing(null);
    const old = builds.find((b) => b.build.id === e.id)?.build.name;
    if (!e.name.trim() || e.name.trim() === old) return;
    try {
      await api.customRename(e.id, e.name);
      await refresh();
    } catch (x) {
      toast({ kind: "error", title: tr("Could not rename"), body: err(x) });
    }
  };
  const shown = builds.find((b) => b.build.id === detail) ?? null;

  return (
    <>
      {card ? (
        // the Launch page's third card: grey, a big plus, opens the list (play, settings) with Add a build
        <button
          onClick={() => setListOpen(true)}
          className={cn(
            "group relative flex h-[var(--fv-card-h)] min-w-0 max-w-[var(--fv-card-w)] flex-1 cursor-pointer flex-col items-center justify-center gap-[0.55em] overflow-hidden rounded-[var(--fv-card-r)] text-center outline-none",
            "bg-white/[0.05] ring-1 ring-white/10 backdrop-blur-sm transition-all hover:bg-white/[0.09] hover:ring-white/40 focus-visible:ring-2 focus-visible:ring-white",
            className,
          )}
        >
          <span className="grid size-[2.6em] place-items-center rounded-full bg-white/[0.08] ring-1 ring-white/15 transition-transform group-hover:scale-105">
            {installing ? <Loader2 className="size-[55%] animate-spin text-white/80" aria-label={tr("Installing")} /> : <Plus className="size-[60%] text-white/85" strokeWidth={1.75} />}
          </span>
          <span className="font-display text-[length:var(--fv-name)] font-semibold uppercase leading-none tracking-[-0.02em] text-white/90">{tr("Custom builds")}</span>
          <span className="text-[length:var(--fv-desc)] text-white/55">{builds.length === 0 ? tr("Add a VIctory build from GitHub") : tr("{0} build{1} · play or add one", builds.length, builds.length === 1 ? "" : "s")}</span>
        </button>
      ) : (
        <button onClick={() => (builds.length === 0 ? setAdding(true) : setListOpen(true))} className={className}>
          {installing && <Loader2 className="size-[1em] shrink-0 animate-spin" aria-label={tr("Installing")} />}
          <span className="truncate">{builds.length === 0 ? tr("Add a custom build") : tr("Custom builds · {0}", builds.length)}</span>
          <ArrowRight className="size-[1em] shrink-0" aria-hidden />
        </button>
      )}

      <Dialog
        open={listOpen}
        onOpenChange={setListOpen}
        title={tr("Custom builds")}
        keepOnEscape={!!editing}
        description={tr("VIctory forks from GitHub, built on this PC and played with the FurrVI trainer and MID's settings.")}
        wide
        footer={
          <>
            <Button onClick={() => void importFolder()} disabled={!isTauri} title={tr("Pick a folder on this PC that holds a fork's source; it is built where it is")}>
              <FolderOpen className="h-4 w-4" />{" "}{tr("Import a folder")}</Button>
            <Button variant="primary" onClick={() => setAdding(true)}>
              <Plus className="h-4 w-4" />{" "}{tr("Add a build")}</Button>
          </>
        }
      >
        {builds.length === 0 ? (
          <p className="glass-tile rounded-2xl px-4 py-6 text-center text-sm text-muted">{tr("No custom builds yet.")}</p>
        ) : (
          <ul className="glass-tile max-h-[50vh] divide-y divide-white/[0.06] overflow-auto rounded-2xl">
            {builds.map((b) => (
              <li key={b.build.id} className="flex items-center gap-3 px-4 py-3">
                {editing?.id === b.build.id ? (
                  <div className="min-w-0 flex-1">
                    <input
                      autoFocus
                      value={editing.name}
                      maxLength={60}
                      aria-label={tr("Build name")}
                      onChange={(e) => setEditing({ id: b.build.id, name: e.target.value })}
                      onFocus={(e) => e.currentTarget.select()}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") void rename();
                        if (e.key === "Escape") setEditing(null);
                      }}
                      onBlur={() => void rename()}
                      className="w-full rounded-lg bg-white/[0.06] px-2 py-1 text-sm font-semibold text-strong outline-none ring-1 ring-white/20 focus:ring-brand-hi"
                    />
                    <div className="mt-1 text-2xs text-muted">{tr("Enter to save · Esc to cancel")}</div>
                  </div>
                ) : (
                <button
                  onClick={() => setDetail(b.build.id)}
                  title={tr("Details")}
                  className="group min-w-0 flex-1 cursor-pointer rounded-lg text-left"
                >
                  <div className="truncate text-sm font-semibold text-strong group-hover:underline group-hover:decoration-white/30 group-hover:underline-offset-4">
                    {tr(b.build.name)}
                  </div>
                  <div className="mt-0.5 flex min-w-0 items-center gap-1.5 text-2xs">
                    <span
                      className={cn(
                        "h-1.5 w-1.5 shrink-0 rounded-full",
                        b.state === "ready" ? "bg-ok" : b.state === "installing" ? "animate-pulse-soft bg-brand-hi" : "bg-warn",
                      )}
                    />
                    <span className={cn(b.state === "ready" ? "text-ok" : b.state === "installing" ? "text-brand-hi" : "text-warn")}>
                      {tr(STATE_LABEL[b.state])}
                    </span>
                    {b.state === "installing" && b.step && <span className="truncate text-muted">· {tr(b.step === "tools" ? "installing build tools" : b.step)}</span>}
                    {b.state === "ready" && b.trainerLoader === false && !b.larp && <span className="truncate text-warn"><span title={tr("The F4 menu works, but FurrVI's ScriptHook plugin (trainer.asi) can't load in this build, so menu features that call the game's script functions are off. Build again adds the loader.")}>{tr("· ScriptHook off: Build again")}</span></span>}
                  </div>
                </button>
                )}
                <Button variant="ghost" size="icon" className="shrink-0" title={tr("Rename")} onClick={() => setEditing({ id: b.build.id, name: b.build.name })}>
                  <Pencil className="h-4 w-4" />
                </Button>
                <Button variant="ghost" size="icon" className="shrink-0 hover:text-bad" title={tr("Remove from FurrVI")} disabled={b.state === "installing"} onClick={() => setRemoving(b)}>
                  <Trash2 className="h-4 w-4" />
                </Button>
                <Button variant="ghost" size="icon" className="shrink-0" title={tr("Build settings")} onClick={() => setGear(b)}>
                  <Settings className="h-4 w-4" />
                </Button>
                {b.state === "ready" && (
                  <Button variant="ghost" size="icon" className="shrink-0" title={tr("Pre-compile shaders")} disabled={running} onClick={() => void precompileOnly(`custom:${b.build.id}`, b.build.name)}>
                    <Cpu className="h-4 w-4" />
                  </Button>
                )}
                {b.state === "installing" && <Loader2 className="h-4 w-4 shrink-0 animate-spin text-brand-hi" aria-label={tr("Installing")} />}
                {b.state === "ready" && (
                  <Button variant="primary" size="sm" className="shrink-0" disabled={running} onClick={() => void play(b)}>
                    <Play className="h-3.5 w-3.5 fill-current" />{" "}{tr("Play")}</Button>
                )}
                {(b.state === "failed" || b.state === "not-built") && (
                  <Button size="sm" className="shrink-0" onClick={() => void rebuild(b)}>
                    <Hammer className="h-3.5 w-3.5" />{" "}{tr("Build again")}</Button>
                )}
              </li>
            ))}
          </ul>
        )}
      </Dialog>

      <AddDialog
        withTools={withTools}
        open={adding}
        onOpenChange={setAdding}
        onAdded={() => {
          void refresh();
          setListOpen(true); // show the new build's progress
        }}
      />

      <Dialog
        open={!!shown}
        onOpenChange={(o) => !o && setDetail(null)}
        title={shown?.build.name ?? ""}
        description={tr(shown?.build.url)}
        wide
        footer={
          shown && (
            <>
              <Button variant="ghost" onClick={() => setRemoving(shown)}>
                <Trash2 className="h-4 w-4" />{" "}{tr(shown.imported ? "Remove from FurrVI" : "Delete build")}</Button>
              <Button onClick={() => void api.openPath(shown.build.dir)}>
                <FolderOpen className="h-4 w-4" />{" "}{tr("Open folder")}</Button>
              {shown.vodka && (
                <Button
                  onClick={() => {
                    setDetail(null);
                    useApp.getState().go("home");
                  }}
                >
                  <ArrowRight className="h-4 w-4" />{" "}{tr("Open the VODKA card")}</Button>
              )}
              {shown.state !== "installing" && (
                <Button onClick={() => void rebuild(shown)}>
                  <Hammer className="h-4 w-4" />{" "}{tr("Rebuild")}</Button>
              )}
            </>
          )
        }
      >
        {shown && (
          <div className="space-y-3 text-sm">
            <div className="text-soft">{tr(shown.message)}</div>
            {shown.trainerLoader === false && !shown.larp && (
              <div className="flex gap-2 rounded-2xl border border-warn/25 bg-warn/[0.07] p-3 text-xs text-soft">
                <AlertTriangle className="h-4 w-4 shrink-0 text-warn" />{tr("This build reads neither VICTORY_LOAD_DLLS nor VICTORY_SHVI_CORE, so ScriptHookVI and the FurrVI trainer will not load in it. The game itself still runs.")}</div>
            )}
            <div className="glass-tile grid grid-cols-[110px_1fr] gap-x-3 gap-y-1.5 rounded-2xl p-4 text-xs">
              <span className="text-muted">{tr("Folder")}</span>
              <span className="selectable break-all font-mono text-soft">{tr(shown.build.dir)}</span>
              <span className="text-muted">{tr("Executable")}</span>
              <span className="selectable break-all font-mono text-soft">{shown.exe ?? "—"}</span>
              <span className="text-muted">{tr("Save data")}</span>
              <span className="selectable break-all font-mono text-soft">{tr(shown.dataDir)}</span>
            </div>
            <p className="text-xs text-muted">
              {shown.vodka
                ? tr("Vodka: plays with the ASTRA card's settings (resolution, upscaler, frame generation, ray tracing, console) with Vodka's own shader cache, saves and mods folder. With the Mod menu on, it plays FurrVI's build of the same Vodka version (vodka-furrvi.exe beside vodka.exe, downloaded the first time), which loads the FurrVI menu; a Vodka version FurrVI hasn't built yet starts from vodka.exe without the menu.")
                : shown.larp
                ? shown.trainerLoader
                  ? tr("larp: plays with the ASTRA card's settings (resolution, upscaler, frame generation, ray tracing, console) and the FurrVI menu, from this folder's larp.exe. Cards without DLSS use FSR.")
                  : tr("larp: plays with the ASTRA card's settings (resolution, upscaler, frame generation, ray tracing, console) from this folder's larp.exe. Cards without DLSS use FSR. This larp.exe can't load the FurrVI menu, so with the Mod menu on, FurrVI plays it through its own build of the same larp release with the menu added (downloaded once into bin\furrvi-menu); with it off, through this larp.exe.")
                : tr("Plays with the MID recipe: the FurrVI trainer is staged into the package (unless the Mod menu switch is off), its first launch starts from MID's save, and it uses MID's resolution, FSR and console settings, the FPS counter, and the build's own settings from its gear. It runs as furrvi-custom.exe so FurrVI can close it.")}
            </p>
            {shown.logTail.length > 0 && (
              <pre className="selectable max-h-56 overflow-auto whitespace-pre-wrap break-all rounded-2xl bg-black/40 p-3 font-mono text-[11px] text-soft ring-1 ring-white/[0.06]">{shown.logTail.join("\n")}</pre>
            )}
          </div>
        )}
      </Dialog>

      {gear && <CustomBuildSettings id={gear.build.id} name={gear.build.name} open={!!gear} onOpenChange={(o) => !o && setGear(null)} />}

      <Dialog
        open={!!nudge}
        onOpenChange={(o) => !o && setNudge(null)}
        title={tr("Pre-compile {0}'s shaders first?", nudge?.build.name ?? "")}
        footer={
          <>
            <Button
              variant="ghost"
              onClick={() => {
                const b = nudge;
                if (b && noAsk) localStorage.setItem(`furrvi.shaderNudge.custom:${b.build.id}`, "skip");
                setNudge(null);
                if (b) void play(b, true);
              }}
            >
              {tr("Play anyway")}
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                const b = nudge;
                if (b && noAsk) localStorage.setItem(`furrvi.shaderNudge.custom:${b.build.id}`, "skip");
                setNudge(null);
                if (!b) return;
                setListOpen(false);
                setDetail(null);
                void precompileThenPlay("mid", { id: b.build.id, name: b.build.name, launch: () => play(b, true) });
              }}
            >
              {tr("Pre-compile and play")}
            </Button>
          </>
        }
      >
        <div className="space-y-3 text-sm text-soft">
          <p>{tr("Without it, the first start translates thousands of shaders while you play: the world can stay black or glitchy and run at a few FPS for several minutes, even though the FPS counter shows a high number.")}</p>
          <p>{tr("Pre-compiling takes a few minutes (about 1 GB of disk) and is needed once per build version. The game starts by itself when it's done.")}</p>
          <label className="flex cursor-pointer items-center gap-2 text-xs text-muted">
            <input type="checkbox" checked={noAsk} onChange={(e) => setNoAsk(e.target.checked)} />
            {tr("Don't ask again for {0}", nudge?.build.name ?? "")}
          </label>
        </div>
      </Dialog>

      <ConfirmDialog
        open={!!toolsAsk}
        onOpenChange={(o) => !o && setToolsAsk(null)}
        title={tr("Install the build tools?")}
        body={
          <div className="space-y-2 text-sm text-soft">
            <p>{tr("Custom builds are compiled on this PC. FurrVI will download and install, from their official sites:")}</p>
            <ul className="list-disc space-y-1 pl-5">
              {toolsAsk && !toolsAsk.tools.msvc && <li>{tr("Microsoft's C++ compiler and Windows SDK (about 300 MB from Microsoft, under the Visual Studio Build Tools licence; no installer or admin prompt)")}</li>}
              {toolsAsk && !toolsAsk.tools.cargo && <li>{tr("Rust (rustup and the stable toolchain, about 300 MB)")}</li>}
            </ul>
            <p className="text-xs text-muted">{tr("One time only, it runs silently and can take 10–30 minutes. The build starts right after.")}</p>
          </div>
        }
        confirmLabel={tr("Install and build")}
        onConfirm={() => {
          const a = toolsAsk;
          setToolsAsk(null);
          if (a) void a.run(true);
        }}
      />

      <ConfirmDialog
        open={!!removing}
        onOpenChange={(o) => !o && setRemoving(null)}
        title={tr(removing?.imported ? "Remove {0}?" : "Delete {0}?", removing?.build.name)}
        body={
          removing?.imported
            ? tr("This takes it off FurrVI's list only. Its folder ({0}) was imported from this PC, so FurrVI deletes nothing in it, nor its saves.", removing.build.dir)
            : tr("This deletes its folder ({0}), the built game host and this build's own saves and logs, and takes it off FurrVI's list. It can't be undone. MID and HIGH saves are not touched.", removing?.build.dir)
        }
        confirmLabel={tr(removing?.imported ? "Remove" : "Delete")}
        onConfirm={async () => {
          if (!removing) return;
          await api
            .customRemove(removing.build.id)
            .then((msg) => toast({ kind: "ok", title: tr(removing.imported ? "Build removed" : "Build deleted"), body: msg }))
            .catch((e) => toast({ kind: "error", title: tr("Could not delete"), body: err(e) }));
          setRemoving(null);
          setDetail(null);
          await refresh();
        }}
      />
    </>
  );
}

function AddDialog({
  open,
  onOpenChange,
  onAdded,
  withTools,
}: {
  open: boolean;
  onOpenChange: (o: boolean) => void;
  onAdded: () => void;
  withTools: (run: (installTools: boolean) => Promise<void>, dir?: string) => Promise<void>;
}) {
  const toast = useApp((s) => s.toast);
  const [url, setUrl] = useState("");
  const buildsDir = useApp((s) => s.config?.paths.buildsDir ?? null);
  const [parent, setParent] = useState("");
  const target = parent || (buildsDir ? `${buildsDir}\\custom` : "");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  // a folder on this PC (C:\...) is built where it is; a GitHub link is cloned into the target folder
  const local = /^[A-Za-z]:\\/.test(url.trim().replace(/^"|"$/g, ""));
  const repo = url.trim().replace(/[\\/]+$/, "").replace(/\.git$/, "").split(/[\\/]/).at(-1) ?? "";
  const valid = local || (/^https:\/\/github\.com\/[\w.-]+\/[\w.-]+(\.git)?(\/tree\/[\w./-]+)?\/?$/.test(url.trim()) && !!target);

  const add = async () => {
    setBusy(true);
    await withTools(addWith, local ? url.trim().replace(/^"|"$/g, "") : undefined);
    setBusy(false);
  };
  const addWith = async (installTools: boolean) => {
    setBusy(true);
    try {
      const st = await api.customAdd(url.trim(), parent || null, name.trim() || undefined, installTools);
      if (st.state === "ready") toast({ kind: "ok", title: tr("Added, ready to play"), body: tr("Plays as it is: {0}", st.exe ?? url.trim()) });
      else toast({ kind: "ok", title: tr(local ? "Imported, building" : "Cloning and building"), body: tr("This takes several minutes. Follow it on the Custom card.") });
      onOpenChange(false);
      setUrl("");
      setName("");
      onAdded();
    } catch (e) {
      toast({ kind: "error", title: tr("Could not add the build"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={tr("Add a custom build")}
      description={tr("Clone a VIctory fork from GitHub, build it with cargo, and play it with the FurrVI trainer.")}
      footer={
        <>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>{tr("Cancel")}</Button>
          <Button variant="primary" onClick={add} loading={busy} disabled={!valid || !isTauri}>
            <GitBranch className="h-4 w-4" />{" "}{tr(local ? "Import and build" : "Clone and build")}</Button>
        </>
      }
    >
      <div className="space-y-4">
        <label className="block">
          <span className="mb-1 block text-xs font-medium text-soft">{tr("GitHub URL, or a folder with a fork's source on this PC")}</span>
          <div className="flex gap-2">
            <input
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              placeholder="https://github.com/owner/VIctory"
              className="h-10 min-w-0 flex-1 rounded-xl bg-white/[0.04] px-3 font-mono text-sm text-strong ring-1 ring-white/10 outline-none placeholder:text-muted focus:ring-brand/50"
            />
            <Button
              title={tr("Pick a folder on this PC with victory.exe in it (plays as it is) or a fork's source (built where it is)")}
              onClick={async (e) => {
                e.preventDefault();
                const d = await pickFolder(tr("Folder with victory.exe, or a VIctory fork's source (Cargo.toml and apps\\)"));
                if (d) setUrl(d);
              }}
            >
              <FolderOpen className="h-4 w-4" />{" "}{tr("Pick folder")}</Button>
          </div>
        </label>
        <div>
          <span className="mb-1 block text-xs font-medium text-soft">{tr("Clones into")}{" "}{parent ? tr("this folder") : tr("your builds folder")}</span>
          <div className="flex gap-2">
            <div className="flex h-10 min-w-0 flex-1 items-center truncate rounded-xl bg-white/[0.04] px-3 font-mono text-xs text-soft ring-1 ring-white/10">
              {local ? tr("Built where it is: {0}", url.trim()) : target ? `${target}\\${repo || "<repo>"}` : tr("No builds folder set (Settings → Paths)")}
            </div>
            <Button
              onClick={async () => {
                const d = await pickFolder("Folder to clone the build into", target || undefined);
                if (d) setParent(d);
              }}
            >
              <FolderOpen className="h-4 w-4" />{" "}{tr("Browse")}</Button>
          </div>
        </div>
        <label className="block">
          <span className="mb-1 block text-xs font-medium text-soft">{tr("Name (optional)")}</span>
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={repo || tr("My build")}
            className="h-10 w-full rounded-xl bg-white/[0.04] px-3 text-sm text-strong ring-1 ring-white/10 outline-none placeholder:text-muted focus:ring-brand/50"
          />
        </label>
        <p className="text-xs text-muted">{tr("If this PC has no Rust or C++ build tools yet, FurrVI offers to install them (one time). It gets the source with")}{" "}<span className="font-mono">{tr("git clone --depth 1")}</span>{" "}{tr("(or GitHub's zip without git), then")}{" "}<span className="font-mono">{tr("cargo build --release")}</span>{" "}{tr("and plays")}{" "}<span className="font-mono">{tr("target\\release\\victory.exe")}</span>{tr(". Only add repositories you trust: building runs their code. Plain upstream VIctory has none of the MID/HIGH stall fixes and can freeze your PC while the world loads; FurrVI watches for that and offers to close it.")}</p>
      </div>
    </Dialog>
  );
}
