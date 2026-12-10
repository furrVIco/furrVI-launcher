import { useCallback, useEffect, useRef, useState } from "react";
import { ArchiveRestore, Copy, DatabaseBackup, FolderInput, FolderOpen, RefreshCw, Save, ScanSearch, Trash2, User } from "lucide-react";
import type { SaveBackup, SaveInspection, SaveLocation, SaveSlot } from "@/types/api";
import { api, isTauri, pickFolder } from "@/services/api";
import { useApp } from "@/stores/app";
import { Callout, Spinner } from "@/components/ui/primitives";
import { Button } from "@/components/ui/button";
import { ConfirmDialog, Dialog } from "@/components/ui/dialog";
import { Segmented } from "@/components/ui/controls";
import { SaveEditor } from "@/components/saves/SaveEditor";
import { timeAgo } from "@/lib/format";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
function kb(n: number) {
  return n >= 1024 * 1024 ? `${(n / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`;
}

const money = (n: number | null | undefined) => (n == null ? "—" : `$${n.toLocaleString("en-US")}`);

/** Read-only view of one story save: what FurrVI decrypted from it. Nothing is written. */
function InspectBody({ data }: { data: SaveInspection }) {
  const ledgerOk = data.ledgerChecking === data.checkingTotal;
  return (
    <div className="space-y-4">
      <div className="grid grid-cols-3 gap-3 text-xs">
        <div>
          <div className="text-muted">{tr("Save")}</div>
          <div className="font-medium text-strong">{data.title || data.slotName}</div>
        </div>
        <div>
          <div className="text-muted">{tr("Completion")}</div>
          <div className="font-medium text-strong">{data.completion.toFixed(2)}%</div>
        </div>
        <div>
          <div className="text-muted">{tr("Saved")}</div>
          <div className="font-medium text-strong">{data.savedAt ? new Date(data.savedAt).toLocaleString() : "—"}</div>
        </div>
      </div>
      <table className="w-full text-xs">
        <thead className="text-muted">
          <tr className="text-left">
            <th className="py-1 font-normal">{tr("Character")}</th>
            <th className="py-1 text-right font-normal">{tr("Checking")}</th>
            <th className="py-1 text-right font-normal">{tr("Family Savings")}</th>
            <th className="py-1 text-right font-normal">{tr("Cash")}</th>
          </tr>
        </thead>
        <tbody className="font-mono text-strong">
          {data.characters.map((c) => (
            <tr key={c.character} className="border-t border-white/[0.06]">
              <td className="py-1.5 font-sans">{tr("Character {0}", tr(c.character))}</td>
              <td className="py-1.5 text-right">{money(c.checking)}</td>
              <td className="py-1.5 text-right">{money(c.savings)}</td>
              <td className="py-1.5 text-right">{money(c.cash)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="grid grid-cols-2 gap-3 text-xs">
        <div>
          <div className="text-muted">{tr("Checking ledger, last balance")}</div>
          <div className="font-mono text-strong">{money(data.ledgerChecking)}</div>
          <div className={cn("text-2xs", ledgerOk ? "text-muted" : "text-amber-300")}>{ledgerOk ? tr("Agrees with the money boxes") : tr("Differs from the money boxes")}</div>
        </div>
        <div>
          <div className="text-muted">{tr("Savings ledger, last balance")}</div>
          <div className="font-mono text-strong">{money(data.ledgerSavings)}</div>
        </div>
      </div>
      <p className="text-2xs text-muted">{tr("Slot {0}, revision {1}. Header checksum", tr(data.slot), tr(data.revision))}{" "}{data.checksumOk ? "valid" : tr("does not match")}{tr(". Checking is one account shared by both characters; which character is Lucia and which is Jason is not confirmed yet.")}</p>
      <Callout tone="info">{tr("Read only. To change money, the world or inventory, use the Editor tab.")}</Callout>
    </div>
  );
}

/** What the "into which build?" dialog will copy: a folder, one slot, or a FurrVI backup. */
interface Pending {
  kind: "folder" | "slot" | "backup";
  source: string;
  sourceLabel: string;
  sourceId: string | null;
  slot?: SaveSlot;
  backup?: SaveBackup;
}


/** The Saves tab of the Tools page (its hero lives in Tools.tsx). */
export function SavesSection() {
  const toast = useApp((s) => s.toast);
  const running = useApp((s) => s.runtime?.running ?? false);
  const [locs, setLocs] = useState<SaveLocation[] | null>(null);
  const [backups, setBackups] = useState<SaveBackup[]>([]);
  const [pending, setPending] = useState<Pending | null>(null);
  const [target, setTarget] = useState<string>("");
  const [busy, setBusy] = useState(false);
  const [removing, setRemoving] = useState<{ loc: SaveLocation; slot: SaveSlot } | null>(null);
  const [inspecting, setInspecting] = useState<{ loc: SaveLocation; slot: SaveSlot; data?: SaveInspection; error?: string } | null>(null);
  const err = (e: unknown) => String(e instanceof Error ? e.message : e);

  const refresh = useCallback(async () => {
    try {
      setLocs(await api.savesList());
      setBackups(await api.savesBackups().catch(() => []));
    } catch (e) {
      toast({ kind: "error", title: tr("Could not read saves"), body: err(e) });
      setLocs([]);
    }
  }, [toast]);
  useEffect(() => void refresh(), [refresh]);

  const labelOf = (id: string) => locs?.find((l) => l.id === id)?.label ?? id;
  const targets = (locs ?? []).filter((l) => l.importable && l.id !== pending?.sourceId);
  const open = (p: Pending, preferred?: string) => {
    setPending(p);
    const ok = (locs ?? []).filter((l) => l.importable && l.id !== p.sourceId);
    setTarget(ok.find((l) => l.id === preferred)?.id ?? ok[0]?.id ?? "");
  };
  const browse = async () => {
    const dir = await pickFolder("Select a GTA VI save folder (data, 7952987A, saves or a slot folder)");
    if (dir) open({ kind: "folder", source: dir, sourceLabel: dir, sourceId: null });
  };
  const run = async () => {
    if (!pending || !target) return;
    setBusy(true);
    try {
      const r =
        pending.kind === "slot"
          ? await api.savesCopySlot(pending.sourceId!, pending.slot!.folder, target)
          : pending.kind === "backup"
            ? await api.savesRestore(pending.backup!.name, target)
            : await api.savesImport(pending.source, target);
      toast({
        kind: "ok",
        title: tr("{0} {1} slot{2} into {3}", pending.kind === "backup" ? "Restored" : "Copied", r.copied.length, r.copied.length === 1 ? "" : "s", labelOf(target)),
        body: r.backup ? tr("Previous saves backed up to {0}", r.backup) : undefined,
      });
      setPending(null);
      await refresh();
    } catch (e) {
      toast({ kind: "error", title: tr("Saves not changed"), body: err(e) });
    } finally {
      setBusy(false);
    }
  };
  const backupNow = async (l: SaveLocation) => {
    try {
      const path = await api.savesBackup(l.id);
      toast({ kind: "ok", title: tr("{0} backed up", l.label), body: path });
      await refresh();
    } catch (e) {
      toast({ kind: "error", title: tr("Backup failed"), body: err(e) });
    }
  };
  const remove = async () => {
    if (!removing) return;
    setBusy(true);
    try {
      const path = await api.savesRemoveSlot(removing.loc.id, removing.slot.folder);
      toast({ kind: "ok", title: tr("{0} removed from {1}", removing.slot.label, removing.loc.label), body: tr("Kept in {0}; restore it from Backups.", path) });
      setRemoving(null);
      await refresh();
    } catch (e) {
      toast({ kind: "error", title: tr("Slot not removed"), body: err(e) });
    } finally {
      setBusy(false);
    }
  };

  const inspect = async (loc: SaveLocation, slot: SaveSlot) => {
    setInspecting({ loc, slot });
    const same = (cur: typeof inspecting) => cur?.slot.folder === slot.folder && cur.loc.id === loc.id;
    try {
      const data = await api.savesInspect(loc.id, slot.folder);
      setInspecting((cur) => (same(cur) ? { ...cur!, data } : cur));
    } catch (e) {
      setInspecting((cur) => (same(cur) ? { ...cur!, error: err(e) } : cur));
    }
  };

  // ---- drag and drop ------------------------------------------------------------------------
  // Slots move with the pointer (not HTML5 drag, which the window's file drop takes over on Windows); a save
  // folder dragged in from Explorer arrives through Tauri's drop event. Either way the drop opens the same
  // confirm dialog as the buttons, with the build it landed on picked.
  const [drag, setDrag] = useState<{ loc: SaveLocation; slot: SaveSlot; x: number; y: number; sx: number; sy: number; live: boolean } | null>(null);
  const [hover, setHover] = useState<string | null>(null);
  // the latest drag, for the release handler (its closure would only see the drag as it started)
  const dragRef = useRef(drag);
  dragRef.current = drag;
  const [fileOver, setFileOver] = useState(false);
  const [showBackups, setShowBackups] = useState(false);
  const [view, setView] = useState<"manage" | "editor">("manage");
  const zoneAt = (x: number, y: number) => (document.elementFromPoint(x, y)?.closest("[data-drop]") as HTMLElement | null)?.dataset.drop ?? null;

  useEffect(() => {
    if (!drag) return;
    const move = (e: PointerEvent) => {
      setDrag((d) => (d ? { ...d, x: e.clientX, y: e.clientY, live: d.live || Math.hypot(e.clientX - d.sx, e.clientY - d.sy) > 6 } : d));
      setHover(zoneAt(e.clientX, e.clientY));
    };
    const up = (e: PointerEvent) => {
      const d = dragRef.current;
      if (!d) return;
      const to = zoneAt(e.clientX, e.clientY);
      setDrag(null);
      setHover(null);
      const dest = locs?.find((l) => l.id === to);
      if (d.live && dest && dest.importable && dest.id !== d.loc.id) {
        open({ kind: "slot", source: d.loc.dataDir, sourceLabel: `${d.slot.label} from ${d.loc.label}`, sourceId: d.loc.id, slot: d.slot }, dest.id);
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up, { once: true });
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
  }, [drag?.slot.folder, drag?.loc.id]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (!isTauri) return;
    let off: (() => void) | undefined;
    void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === "leave") {
            setFileOver(false);
            setHover(null);
            return;
          }
          const r = window.devicePixelRatio || 1;
          const zone = "position" in p ? zoneAt(p.position.x / r, p.position.y / r) : null;
          if (p.type === "enter" || p.type === "over") {
            setFileOver(true);
            setHover(zone);
          } else if (p.type === "drop") {
            setFileOver(false);
            setHover(null);
            const dest = locs?.find((l) => l.id === zone && l.importable);
            const path = p.paths[0];
            if (path && dest) open({ kind: "folder", source: path, sourceLabel: path, sourceId: null }, dest.id);
            else if (path) toast({ kind: "warn", title: tr("Drop it on a build"), body: tr("Drop the save folder onto MID, HIGH, MAX, ASTRA or a custom build.") });
          }
        })
        .then((u) => (off = u)),
    );
    return () => off?.();
  }, [locs]); // eslint-disable-line react-hooks/exhaustive-deps

  const dragging = !!drag?.live || fileOver;
  const title = pending?.kind === "slot" ? tr("Copy save") : pending?.kind === "backup" ? tr("Restore backup") : tr("Import saves");
  return (
    <div className={cn("@container", drag?.live && "cursor-grabbing select-none")}>
      <div className="mb-[clamp(14px,1.6vh,20px)]">
        <Segmented
          label="Saves view"
          value={view}
          onChange={setView}
          options={[
            { value: "manage", label: "Manage" },
            { value: "editor", label: "Editor" },
          ]}
        />
      </div>
      {view === "editor" ? (
        locs ? <SaveEditor locations={locs} /> : <Spinner label={tr("Reading saves…")} />
      ) : (
      <>
      {running && <Callout className="mb-4">{tr("Close the game to change saves: it writes its save files while it runs.")}</Callout>}

      <div className="mb-[clamp(14px,1.6vh,20px)] flex flex-wrap items-center justify-between gap-3">
        <p className="text-[clamp(12.5px,1.35vh,14px)] text-soft">{tr("Drag a save onto another build to copy it there, or drop a save folder from Windows onto a build. The build's saves are backed up first.")}</p>
        <div className="flex gap-2">
          <Button size="sm" onClick={() => void refresh()}>
            <RefreshCw className="h-3.5 w-3.5" />{" "}{tr("Refresh")}</Button>
          <Button size="sm" variant="primary" onClick={browse} disabled={running}>
            <FolderInput className="h-3.5 w-3.5" />{" "}{tr("Import folder")}</Button>
        </div>
      </div>

      {!locs ? (
        <Spinner label={tr("Reading saves…")} />
      ) : (
        <div className="grid items-start gap-[clamp(14px,1.6vh,20px)] @min-[700px]:grid-cols-2 @min-[1100px]:grid-cols-3">
          {locs.map((l) => {
            const target = dragging && l.importable && l.id !== drag?.loc.id;
            const over = target && hover === l.id;
            return (
              <section
                key={l.id}
                data-drop={l.id}
                className={cn(
                  "glass rounded-panel p-[clamp(14px,1.6vh,18px)] transition-all",
                  target && "ring-2 ring-dashed ring-white/25",
                  over && "bg-brand/[0.12] ring-brand-hi",
                  dragging && !target && "opacity-50",
                )}
              >
                <header className="mb-2 flex items-center gap-2">
                  <div className="min-w-0 flex-1" title={tr(l.note)}>
                    <div className="truncate text-[clamp(14px,1.5vh,16px)] font-semibold text-strong">{tr(l.label)}</div>
                    <div className="text-[11px] text-muted">{tr("{0} saves", tr(l.slots.filter((s) => s.kind === "save").length))}{!l.importable && tr(" · copy from only")}
                    </div>
                  </div>
                  {l.importable && l.slots.length > 0 && (
                    <Button variant="ghost" size="icon" title={tr("Back up now")} onClick={() => void backupNow(l)}>
                      <DatabaseBackup className="h-4 w-4" />
                    </Button>
                  )}
                  <Button variant="ghost" size="icon" title={tr("Open folder")} onClick={() => void api.openPath(l.container ?? l.dataDir).catch((e) => toast({ kind: "error", title: tr("Could not open"), body: err(e) }))}>
                    <FolderOpen className="h-4 w-4" />
                  </Button>
                </header>
                {over && <div className="mb-2 rounded-xl bg-brand/20 px-3 py-2 text-center text-xs font-medium text-strong">{tr("Drop to")}{" "}{fileOver ? tr("import into") : tr("copy into")} {tr(l.label)}</div>}
                {l.slots.length === 0 ? (
                  <p className="py-6 text-center text-xs text-muted">{l.container ? tr("No saves yet.") : tr("No saves yet (made on its first launch).")}</p>
                ) : (
                  <ul className="space-y-1">
                    {l.slots.map((s) => (
                      <li
                        key={s.folder}
                        onPointerDown={(e) => {
                          if (e.button !== 0 || running || (e.target as HTMLElement).closest("button")) return;
                          setDrag({ loc: l, slot: s, x: e.clientX, y: e.clientY, sx: e.clientX, sy: e.clientY, live: false });
                        }}
                        className={cn(
                          "group flex cursor-grab items-center gap-2.5 rounded-xl px-2.5 py-2 transition-colors hover:bg-white/[0.05] active:cursor-grabbing",
                          drag?.slot.folder === s.folder && drag.loc.id === l.id && drag.live && "opacity-40",
                        )}
                        title={tr("Drag onto another build to copy it there")}
                      >
                        <span className={cn("grid size-7 shrink-0 place-items-center rounded-lg ring-1", s.kind === "save" ? "bg-brand/15 text-brand-hi ring-brand/25" : "bg-white/5 text-muted ring-white/10")}>
                          {s.kind === "profile" ? <User className="h-3.5 w-3.5" /> : <Save className="h-3.5 w-3.5" />}
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-[13px] font-medium text-strong">{tr(s.label)}</span>
                          <span className="block text-[11px] text-muted">
                            {timeAgo(s.modified)} · {kb(s.size)}
                          </span>
                        </span>
                        <span className="flex shrink-0 opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100">
                          {s.kind === "save" && (
                            <Button variant="ghost" size="icon" title={tr("Inspect (read only)")} onClick={() => void inspect(l, s)}>
                              <ScanSearch className="h-3.5 w-3.5" />
                            </Button>
                          )}
                          {l.importable && (
                            <Button variant="ghost" size="icon" title={tr("Remove (kept in a backup)")} disabled={running} onClick={() => setRemoving({ loc: l, slot: s })}>
                              <Trash2 className="h-3.5 w-3.5" />
                            </Button>
                          )}
                        </span>
                      </li>
                    ))}
                  </ul>
                )}
              </section>
            );
          })}
        </div>
      )}

      <div className="mt-[clamp(18px,2.2vh,28px)]">
        <button className="flex cursor-pointer items-center gap-2 text-[clamp(12.5px,1.35vh,14px)] text-soft hover:text-white" onClick={() => setShowBackups((v) => !v)}>
          <ArchiveRestore className="h-4 w-4" />{" "}{tr("Backups · {0}", tr(backups.length))}<span className={cn("transition-transform", showBackups && "rotate-90")}>›</span>
        </button>
        {showBackups && (
          <div className="glass mt-3 rounded-panel p-[clamp(12px,1.4vh,16px)]">
            {backups.length === 0 ? (
              <p className="text-xs text-muted">{tr("No backups yet. FurrVI makes one before every import, copy or restore.")}</p>
            ) : (
              <ul className="max-h-[320px] divide-y divide-white/[0.06] overflow-auto">
                {backups.map((b) => (
                  <li key={b.name} className="flex items-center gap-3 py-2">
                    <span className="min-w-0 flex-1">
                      <span className="block text-[13px] font-medium text-strong">
                        {labelOf(b.target.replace(/^custom-/, "custom:"))}
                        {b.name.includes("-removed-") && <span className="ml-2 text-[11px] font-normal text-muted">{tr("removed slot")}</span>}
                      </span>
                      <span className="block truncate text-[11px] text-muted">
                        {timeAgo(b.created)} · {b.slots.map((s) => s.label).join(", ") || tr("no slots")}
                      </span>
                    </span>
                    <Button variant="ghost" size="icon" title={tr("Open folder")} onClick={() => void api.openPath(b.path).catch((e) => toast({ kind: "error", title: tr("Could not open"), body: err(e) }))}>
                      <FolderOpen className="h-4 w-4" />
                    </Button>
                    <Button size="sm" disabled={running || b.slots.length === 0} onClick={() => open({ kind: "backup", source: b.path, sourceLabel: b.name, sourceId: null, backup: b }, b.target.replace(/^custom-/, "custom:"))}>{tr("Restore…")}</Button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
      </div>

      </>
      )}

      {/* the save under the pointer while it is dragged */}
      {drag?.live && (
        <div className="pointer-events-none fixed z-50 flex items-center gap-2 rounded-xl bg-brand px-3 py-2 text-xs font-semibold text-white shadow-2xl" style={{ left: drag.x + 12, top: drag.y + 12 }}>
          <Copy className="h-3.5 w-3.5" /> {tr(drag.slot.label)} · {tr(drag.loc.label)}
        </div>
      )}

      <Dialog
        open={!!pending}
        onOpenChange={(o) => !o && setPending(null)}
        title={tr(title)}
        description={pending ? tr("From {0}", pending.sourceLabel) : undefined}
        footer={
          <>
            <Button variant="ghost" onClick={() => setPending(null)}>{tr("Cancel")}</Button>
            <Button variant="primary" onClick={run} loading={busy} disabled={!target || running}>
              <FolderInput className="h-4 w-4" /> {pending?.kind === "backup" ? tr("Restore") : pending?.kind === "slot" ? tr("Copy slot") : tr("Import")}
            </Button>
          </>
        }
      >
        <div className="space-y-2">
          <div className="text-sm text-soft">{tr("Into which build?")}</div>
          {targets.map((t) => (
            <button
              key={t.id}
              onClick={() => setTarget(t.id)}
              aria-pressed={target === t.id}
              className={cn(
                "flex w-full cursor-pointer flex-col rounded-xl px-4 py-3 text-left ring-1 transition-colors",
                target === t.id ? "bg-brand/15 ring-brand/50" : "bg-white/[0.03] ring-white/10 hover:bg-white/[0.06]",
              )}
            >
              <span className="text-sm font-semibold text-strong">{tr(t.label)}</span>
              <span className="text-xs text-muted">{tr(t.note)}</span>
            </button>
          ))}
          <p className="pt-1 text-xs text-muted">{tr("Its current saves are backed up first, to the FurrVI settings folder (save-backups).")}</p>
        </div>
      </Dialog>
      <Dialog
        open={!!inspecting}
        onOpenChange={(o) => !o && setInspecting(null)}
        title={inspecting ? `${inspecting.slot.label} · ${inspecting.loc.label}` : ""}
        description={tr("Read only: decrypted in memory, nothing is written.")}
        footer={
          <Button variant="ghost" onClick={() => setInspecting(null)}>{tr("Close")}</Button>
        }
      >
        {inspecting?.data ? <InspectBody data={inspecting.data} /> : inspecting?.error ? <Callout>{tr(inspecting.error)}</Callout> : <Spinner label={tr("Reading the save…")} />}
      </Dialog>
      <ConfirmDialog
        open={!!removing}
        onOpenChange={(o) => !o && setRemoving(null)}
        title={removing ? tr("Remove {0} from {1}?", removing.slot.label, removing.loc.label) : ""}
        body={tr("The slot is moved into a FurrVI backup, not deleted. You can put it back from Backups.")}
        confirmLabel={tr("Remove")}
        busy={busy}
        onConfirm={() => void remove()}
      />
    </div>
  );
}

// The saves screen is a tab of the Tools page (App renders Tools for it).
export { Tools as Saves } from "@/pages/Tools";
