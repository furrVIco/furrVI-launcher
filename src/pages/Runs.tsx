import { useCallback, useEffect, useMemo, useState } from "react";
import { ArrowLeft, Download, FileBarChart, History, RefreshCw, Search } from "lucide-react";
import type { RunInfo, RunReport, Tier } from "@/types/api";
import { api, isTauri } from "@/services/api";
import { useApp } from "@/stores/app";
import { useMonitor } from "@/hooks";
import { Badge, PageHeader, Panel, PanelTitle, SectionLabel, Spinner } from "@/components/ui/primitives";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/controls";
import { PerfReadout } from "@/components/launcher/PerfReadout";
import { clock, FRAME_PARTS, lineChart, num, partsChart, reportHtml, tiles } from "@/lib/report";
import { timeAgo } from "@/lib/format";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
const TIER_TONE: Record<RunInfo["tier"], "brand" | "cyan" | "muted"> = { mid: "brand", high: "brand", max: "cyan", astra: "cyan", potato: "cyan", custom: "muted" };
const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;
const mb = (n: number) => (n >= 1024 * 1024 ? `${(n / 1024 / 1024).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`);

/** Run: the latest runs of every build, the live readout, and a report for any run (shown here, exportable as HTML). */
export function Runs() {
  const toast = useApp((s) => s.toast);
  const selected = useApp((s) => s.config!.selectedTier);
  const runtime = useApp((s) => s.runtime);
  const liveTier: Tier = runtime?.processes.find((p) => p.tier)?.tier ?? runtime?.launch?.tier ?? selected;
  const mon = useMonitor(liveTier, true, 120);
  const [runs, setRuns] = useState<RunInfo[] | null>(null);
  const [report, setReport] = useState<RunReport | null>(null);
  const [opening, setOpening] = useState<string | null>(null);
  const err = (e: unknown) => String(e instanceof Error ? e.message : e);

  const refresh = useCallback(async () => {
    try {
      setRuns(await api.runsList());
    } catch (e) {
      toast({ kind: "error", title: tr("Could not list runs"), body: err(e) });
      setRuns([]);
    }
  }, [toast]);
  useEffect(() => void refresh(), [refresh]);

  const open = async (r: RunInfo) => {
    setOpening(r.path);
    try {
      setReport(await api.runReport(r.path));
    } catch (e) {
      toast({ kind: "error", title: tr("Could not build the report"), body: err(e) });
    } finally {
      setOpening(null);
    }
  };

  if (report) return <ReportView report={report} onBack={() => setReport(null)} />;

  return (
    <div className="@container">
      <PageHeader
        image="/assets/pages/tools.webp"
        eyebrow={tr("Play. Measure. Compare.")}
        title={tr("Run")}
        description={tr("Your latest runs, how the game runs right now, and a full report for any run.")}
        right={
          <Button size="lg" onClick={() => void refresh()}>
            <RefreshCw className="h-4 w-4" />{" "}{tr("Refresh")}</Button>
        }
      />
      <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[900px]:grid-cols-[minmax(0,1fr)_clamp(340px,34vw,560px)]">
        <div>
          <SectionLabel>{tr("Latest runs")}</SectionLabel>
          <Panel>
            {!runs ? (
              <Spinner label={tr("Looking for runs…")} />
            ) : runs.length === 0 ? (
              <p className="text-sm text-muted">{tr("No runs yet. Play MID, HIGH or a custom build and its log shows up here.")}</p>
            ) : (
              <ul className="divide-y divide-white/[0.06]">
                {runs.slice(0, 30).map((r) => (
                  <li key={r.path} className="flex items-center gap-3 py-2.5">
                    {/* a long build name fits what it can and ends in "…" (the badge is a flex box, so the text needs its own span) */}
                    <Badge tone={TIER_TONE[r.tier]} className="w-[128px] shrink-0 justify-center normal-case tracking-normal" title={tr(r.label)}>
                      <span className="min-w-0 truncate">{tr(r.label)}</span>
                    </Badge>
                    <div className="min-w-0 flex-1">
                      <div className="truncate font-mono text-[clamp(12px,1.3vh,13.5px)] text-strong" title={tr(r.path)}>
                        {fileName(r.path)}
                      </div>
                      <div className="text-[clamp(11px,1.15vh,12.5px)] text-muted">
                        {timeAgo(r.modified)} · {mb(r.size)}
                      </div>
                    </div>
                    <Button size="sm" variant={opening === r.path ? "primary" : "secondary"} loading={opening === r.path} disabled={!!opening} onClick={() => void open(r)}>
                      <FileBarChart className="h-3.5 w-3.5" />{" "}{tr("Open report")}</Button>
                  </li>
                ))}
              </ul>
            )}
          </Panel>
        </div>
        <div>
          <SectionLabel>{tr("Live performance")}</SectionLabel>
          <Panel>
            <PerfReadout mon={mon} accent="brand" />
          </Panel>
        </div>
      </div>
    </div>
  );
}

function ReportView({ report: r, onBack }: { report: RunReport; onBack: () => void }) {
  const toast = useApp((s) => s.toast);
  const [q, setQ] = useState("");
  const [level, setLevel] = useState("");
  const [saving, setSaving] = useState(false);
  const name = fileName(r.run.path);

  const hits = useMemo(() => {
    const t = q.trim();
    let re: RegExp | null = null;
    if (t.length > 2 && t.startsWith("/") && t.endsWith("/")) {
      try {
        re = new RegExp(t.slice(1, -1), "i");
      } catch {
        re = null;
      }
    }
    const lo = t.toLowerCase();
    const out = [];
    for (const l of r.lines) {
      if (level && l.level !== level) continue;
      const line = `${l.level} ${l.module}: ${l.text}`;
      if (t && !(re ? re.test(line) : line.toLowerCase().includes(lo))) continue;
      out.push(l);
      if (out.length >= 300) break;
    }
    return out;
  }, [r.lines, q, level]);

  const exportHtml = async () => {
    setSaving(true);
    try {
      const html = reportHtml(r);
      if (isTauri) {
        const { save } = await import("@tauri-apps/plugin-dialog");
        const path = await save({ title: tr("Export run report"), defaultPath: `FurrVI-report-${r.run.label}-${name.replace(/\.log$/, "")}.html`, filters: [{ name: tr("HTML report"), extensions: ["html"] }] });
        if (!path) return;
        toast({ kind: "ok", title: tr("Report exported"), body: await api.saveReportHtml(path, html) });
      } else {
        const a = document.createElement("a");
        a.href = URL.createObjectURL(new Blob([html], { type: "text/html" }));
        a.download = `FurrVI-report-${name}.html`;
        a.click();
      }
    } catch (e) {
      toast({ kind: "error", title: tr("Export failed"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setSaving(false);
    }
  };

  const T = "text-[clamp(12px,1.3vh,13.5px)]";
  return (
    <div className="@container">
      <PageHeader
        image="/assets/pages/tools.webp"
        eyebrow={tr("{0} · run report", r.run.label)}
        title={tr("Report")}
        description={tr("{0} · {1} · {2} long · {3} log lines{4}", name, r.started ? new Date(r.started).toLocaleString() : "no timestamps", clock(r.span), r.totalLines.toLocaleString(), r.console ? ` · ${r.console}` : "")}
        right={
          <>
            <Button size="lg" onClick={onBack}>
              <ArrowLeft className="h-4 w-4" />{" "}{tr("Runs")}</Button>
            <Button size="lg" variant="primary" loading={saving} onClick={() => void exportHtml()}>
              <Download className="h-4 w-4" />{" "}{tr("Export report")}</Button>
          </>
        }
      />

      <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-3">
        {tiles(r).map((t) => (
          <div key={t.label} className="glass-tile rounded-2xl px-4 py-3">
            <div className="text-[11px] font-semibold uppercase tracking-[0.08em] text-muted">{tr(t.label)}</div>
            <div className="text-[clamp(22px,2.6vh,28px)] font-semibold tabular-nums text-[var(--violet-hi)]">{tr(t.value)}</div>
            <div className="text-[11px] text-muted">{tr(t.hint)}</div>
          </div>
        ))}
      </div>

      <div className="mt-[clamp(16px,1.8vh,24px)] space-y-[clamp(16px,1.8vh,24px)]">
        <Panel>
          <PanelTitle title={tr("Frames per second")} hint={tr("Every 5 seconds. Shaded: loading (under {0} draws a frame). Dashed line at 30.", r.worldDraws)} />
          <div dangerouslySetInnerHTML={{ __html: lineChart(r, "fps", { ref: 30 }) }} />
        </Panel>
        <div className="grid gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-2">
          <Panel>
            <PanelTitle title={tr("Draws per frame")} hint={tr("More draws, more work for the host.")} />
            <div dangerouslySetInnerHTML={{ __html: lineChart(r, "draws") }} />
          </Panel>
          <Panel>
            <PanelTitle title={tr("Where a frame's time goes")} hint={tr("ms per frame in the world. Hover a bar.")} />
            <div className="mb-2 flex flex-wrap gap-3 text-[11px] text-soft">
              {FRAME_PARTS.map((p) => (
                <span key={p.label} className="flex items-center gap-1.5">
                  <i className="inline-block size-2.5 rounded-sm" style={{ background: p.color }} />
                  {tr(p.label)}
                </span>
              ))}
              <span className="flex items-center gap-1.5">
                <i className="inline-block size-2.5 rounded-sm bg-white/20" />{" "}{tr("Elsewhere")}</span>
            </div>
            <div dangerouslySetInnerHTML={{ __html: partsChart(r) }} />
          </Panel>
        </div>

        {r.switches.length > 0 && (
          <Panel>
            <PanelTitle title={tr("Settings this run started with")} hint={tr("The VICTORY_ switches in the log's first line: what the launcher really handed the game.")} />
            <div className="flex flex-wrap gap-1.5">
              {r.switches.map(([k, v]) => (
                <span key={k} className="rounded-lg bg-[color-mix(in_srgb,var(--violet)_12%,transparent)] px-2 py-0.5 font-mono text-[11.5px] text-soft">
                  <span className="text-strong">{tr(k)}</span>={tr(v)}
                </span>
              ))}
            </div>
          </Panel>
        )}

        <LaunchDetails r={r} />

        <Panel>
          <PanelTitle title={tr("Worst moments in the world")} hint={tr("The ten lowest 5-second stretches.")} />
          <Table head={["When", "FPS", "ms", "Preparing", "GPU wait", "Copying back", "Draws"]} rows={r.worst.map((w) => [clock(w.t), num(w.fps), num(w.ms), num(w.prep), num(w.wait), num(w.back), String(Math.round(w.draws))])} empty={tr("No frames in the world.")} />
        </Panel>

        <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-2">
          <Panel>
            <PanelTitle title={tr("Warnings")} hint={tr("Grouped by message (numbers as N). Click one to search it.")} />
            {r.warns.length === 0 ? (
              <p className={cn(T, "text-muted")}>{tr("No warnings.")}</p>
            ) : (
              <ul className="max-h-[420px] divide-y divide-white/[0.06] overflow-auto">
                {r.warns.map((w) => (
                  <li key={`${w.level}${w.module}${w.key}`}>
                    <button className="w-full cursor-pointer py-2 text-left hover:bg-white/[0.03]" onClick={() => setQ(w.key.split("N")[0].trim().slice(0, 40))}>
                      <div className={cn(T, "flex items-baseline justify-between gap-3")}>
                        <span className="min-w-0">
                          <span className={w.level === "ERROR" ? "text-bad" : "text-warn"}>{tr(w.level)}</span> <span className="text-muted">{tr(w.module)}</span>
                        </span>
                        <span className="shrink-0 tabular-nums text-muted">
                          ×{tr(w.n)} · {clock(w.first)}–{clock(w.last)}
                        </span>
                      </div>
                      <div className={cn(T, "break-all text-soft")}>{tr(w.key)}</div>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </Panel>
          <Panel>
            <PanelTitle icon={<History className="h-4 w-4" />} title={tr("Earlier runs")} hint={tr("{0}'s previous runs, newest first.", r.run.label)} />
            <Table
              head={["When", "Median", "Low", "Worst", "In world", "Console"]}
              rows={r.history.map((h) => [h.when ? timeAgo(h.when) : "—", num(h.summary.median), num(h.summary.low), num(h.summary.worst), clock(h.summary.worldS), h.console ?? "—"])}
              empty={tr("No earlier runs.")}
            />
          </Panel>
        </div>

        <Panel>
          <PanelTitle icon={<Search className="h-4 w-4" />} title={tr("Search the log")} hint={tr("The newest {0} lines. Words, or /regex/.", r.lines.length.toLocaleString())} />
          <div className="flex flex-wrap gap-2">
            <label className="flex h-10 min-w-[240px] flex-1 items-center gap-2 rounded-full bg-white/[0.06] px-4 ring-1 ring-white/10 focus-within:ring-brand/50">
              <Search className="h-4 w-4 text-muted" />
              <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={tr("e.g. heap pass, copying back, WARN")} className="w-full bg-transparent text-sm text-strong outline-none placeholder:text-muted" />
            </label>
            <Select
              label={tr("Level")}
              className="min-w-[150px]"
              value={level || "all"}
              onChange={(v) => setLevel(v === "all" ? "" : v)}
              options={[
                { value: "all", label: tr("All levels") },
                { value: "ERROR", label: tr("Errors") },
                { value: "WARN", label: tr("Warnings") },
                { value: "INFO", label: tr("Info") },
              ]}
            />
          </div>
          <div className="selectable mt-3 max-h-[460px] overflow-auto rounded-2xl bg-black/40 p-3 font-mono text-[11.5px] leading-relaxed text-soft ring-1 ring-inset ring-white/[0.06]">
            {hits.length === 0 ? tr("No lines match.") : hits.map((l, i) => (
              <div key={i} className="break-all border-t border-white/[0.03] py-0.5 first:border-0">
                <span className="text-[var(--violet-hi)]">{clock(l.t)}</span> <span className={l.level === "ERROR" ? "text-bad" : l.level === "WARN" ? "text-warn" : "text-muted"}>{tr(l.level)}</span> <span className="text-muted">{tr(l.module)}:</span> {tr(l.text)}
              </div>
            ))}
          </div>
        </Panel>

        <Panel>
          <PanelTitle title={tr("Counted, not listed")} hint={tr("Messages that repeat hundreds of times or more.")} />
          <Table head={["Message", "Times"]} rows={r.noise.map(([k, n]) => [k, n.toLocaleString()])} empty={tr("Nothing repeats that often.")} />
        </Panel>
      </div>
    </div>
  );
}

/** Everything the launcher handed the run (its launch record) and the game's own settings.xml, searchable. */
function LaunchDetails({ r }: { r: RunReport }) {
  const [q, setQ] = useState("");
  const lo = q.trim().toLowerCase();
  const match = ([k, v]: [string, string]) => !lo || k.toLowerCase().includes(lo) || v.toLowerCase().includes(lo);
  const sections = [
    ...(r.launch?.sections ?? []),
    ...((r.gameSettings ?? []).length ? [{ title: tr("Game settings (settings.xml, as it is now)"), rows: r.gameSettings ?? [] }] : []),
  ]
    .map((s) => ({ ...s, rows: s.rows.filter(match) }))
    .filter((s) => s.rows.length > 0);
  const cell = "py-1 pr-3 align-top font-mono text-[11.5px]";
  return (
    <Panel>
      <PanelTitle
        title={tr("Exact launch settings")}
        hint={
          r.launch
            ? tr("Launched {0} with FurrVI {1}: every parameter, switch and setting the launcher handed the game.", new Date(r.launch.time).toLocaleString(), r.launch.launcherVersion)
            : tr("No launch record fits this run (runs started before this launcher version, or from outside FurrVI). The game's own settings are shown when they are found beside the run.")
        }
      />
      {r.launch && (
        <div className="selectable mb-3 break-all rounded-xl bg-black/40 p-3 font-mono text-[11.5px] text-soft ring-1 ring-inset ring-white/[0.06]">{r.launch.command}</div>
      )}
      <label className="mb-3 flex h-10 items-center gap-2 rounded-full bg-white/[0.06] px-4 ring-1 ring-white/10 focus-within:ring-brand/50">
        <Search className="h-4 w-4 text-muted" />
        <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={tr("Filter settings, e.g. fsr, lodScale, VICTORY_")} className="w-full bg-transparent text-sm text-strong outline-none placeholder:text-muted" />
      </label>
      {sections.length === 0 ? (
        <p className="text-[clamp(12px,1.3vh,13.5px)] text-muted">{tr("Nothing to show.")}</p>
      ) : (
        <div className="grid items-start gap-3 @min-[1000px]:grid-cols-2">
          {sections.map((s) => (
            <div key={s.title} className="rounded-2xl bg-white/[0.03] p-3 ring-1 ring-inset ring-white/[0.06]">
              <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-[0.08em] text-muted">
                {s.title} · {s.rows.length}
              </div>
              <div className="selectable max-h-[360px] overflow-auto">
                <table className="w-full">
                  <tbody>
                    {s.rows.map(([k, v], i) => (
                      <tr key={`${k}${i}`} className="border-t border-white/[0.05] first:border-0">
                        <td className={cn(cell, "text-strong")}>{k}</td>
                        <td className={cn(cell, "break-all text-soft")}>{v}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          ))}
        </div>
      )}
      {r.gameSettingsPath && <div className="mt-2 break-all text-[11px] text-muted">{r.gameSettingsPath}</div>}
    </Panel>
  );
}

function Table({ head, rows, empty }: { head: string[]; rows: string[][]; empty: string }) {
  if (!rows.length) return <p className="text-[clamp(12px,1.3vh,13.5px)] text-muted">{tr(empty)}</p>;
  return (
    <div className="max-h-[420px] overflow-auto">
      <table className="w-full text-[clamp(12px,1.3vh,13.5px)]">
        <thead>
          <tr>
            {head.map((h) => (
              <th key={h} className="pb-2 pr-3 text-left text-[11px] font-semibold uppercase tracking-[0.06em] text-muted">
                {tr(h)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((r, i) => (
            <tr key={i} className="border-t border-white/[0.06]">
              {r.map((c, j) => (
                <td key={j} className={cn("py-1.5 pr-3 align-top", j === 0 ? "text-strong" : "tabular-nums text-soft")}>
                  {tr(c)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
