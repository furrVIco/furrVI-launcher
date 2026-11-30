// Run reports: the charts (as SVG text, so the in-app view and the exported HTML draw the same
// pictures), the summary tiles, and the standalone HTML export. Numbers come from the backend's
// report (src-tauri/src/report); text from the log is always escaped.
import type { RunReport, RunSample } from "@/types/api";

import { tr } from "@/lib/i18n";
export const VIOLET = "var(--violet,#A66BFF)";
export const LILAC = "var(--lilac,#D8B4FE)";
const PARTS: { key: keyof RunSample; label: string; color: string }[] = [
  { key: "copies", label: "Copies", color: "#A66BFF" },
  { key: "textures", label: "Textures", color: "#D8B4FE" },
  { key: "heap", label: "Texture (heap) pass", color: "#7C3AED" },
  { key: "wait", label: "GPU wait", color: "#F472B6" },
  { key: "back", label: "Copying back", color: "#FBBF24" },
];
export const FRAME_PARTS = PARTS;

export function esc(s: string) {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

export const num = (v: number | null | undefined, d = 1) => (v == null || !Number.isFinite(v) ? "—" : v.toFixed(d).replace(/\.0+$/, ""));
export function clock(s: number | null | undefined) {
  if (s == null) return "—";
  const m = Math.floor(s / 60);
  return `${m}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
}

/** The summary as tiles: label, value, a short hint. */
export function tiles(r: RunReport): { label: string; value: string; hint: string }[] {
  const s = r.summary;
  return [
    { label: tr("Median FPS"), value: num(s.median), hint: tr("in the world") },
    { label: tr("Low FPS"), value: num(s.low), hint: tr("5th percentile") },
    { label: tr("Worst"), value: num(s.worst), hint: "lowest 5-second average" },
    { label: tr("Best"), value: num(s.best), hint: "highest 5-second average" },
    { label: tr("Under 15 FPS"), value: s.under15 == null ? "—" : `${num(s.under15)}%`, hint: tr("of the time in the world") },
    { label: tr("To the world"), value: clock(s.toWorld), hint: tr("loading screens") },
    { label: tr("In the world"), value: clock(s.worldS), hint: tr("of {0} in all", clock(r.span)) },
    { label: tr("ms / frame"), value: num(s.msMedian), hint: tr("median in the world") },
    { label: tr("Draws / frame"), value: s.drawsMedian == null ? "—" : String(Math.round(s.drawsMedian)), hint: tr("median in the world") },
  ];
}

const W = 900;
const H = 220;
const PAD = { l: 44, r: 12, t: 12, b: 26 };

/** A round top for the y axis (10, 20, 25, 50, 100… times a power of ten). */
function niceMax(v: number) {
  const p = 10 ** Math.floor(Math.log10(Math.max(v, 1)));
  for (const m of [1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10]) if (m * p >= v) return m * p;
  return 10 * p;
}

function axes(maxY: number, span: number, ticks = 4) {
  const iw = W - PAD.l - PAD.r;
  const ih = H - PAD.t - PAD.b;
  let g = "";
  for (let i = 0; i <= ticks; i++) {
    const v = (maxY / ticks) * i;
    const y = PAD.t + ih - (v / maxY) * ih;
    g += `<line x1="${PAD.l}" x2="${W - PAD.r}" y1="${y}" y2="${y}" stroke="rgba(255,255,255,0.07)"/>`;
    g += `<text x="${PAD.l - 8}" y="${y + 4}" text-anchor="end" font-size="11" fill="rgba(255,255,255,0.45)">${Number.isInteger(v) ? v : v.toFixed(1)}</text>`;
  }
  const steps = Math.max(1, Math.round(span / 60 / 6));
  for (let m = 0; m * 60 <= span; m += steps) {
    const x = PAD.l + ((m * 60) / Math.max(span, 1)) * iw;
    g += `<text x="${x}" y="${H - 8}" text-anchor="middle" font-size="11" fill="rgba(255,255,255,0.45)">${m}m</text>`;
  }
  return { iw, ih, g };
}

/** A line chart of one value over time; loading stretches (few draws) are shaded. */
export function lineChart(r: RunReport, key: "fps" | "draws", opts: { ref?: number } = {}) {
  const s = r.samples;
  if (s.length < 2) return `<div style="color:rgba(255,255,255,.5);font-size:13px">Not enough frame lines in this log.</div>`;
  const span = Math.max(r.span, s[s.length - 1].t, 1);
  const maxY = niceMax(Math.max(...s.map((x) => x[key]), opts.ref ?? 0) * 1.05);
  const { iw, ih, g } = axes(maxY, span);
  const X = (t: number) => PAD.l + (t / span) * iw;
  const Y = (v: number) => PAD.t + ih - (v / maxY) * ih;
  let shade = "";
  for (let i = 0; i < s.length; i++) {
    if (s[i].draws < r.worldDraws) {
      const x0 = X(i ? (s[i - 1].t + s[i].t) / 2 : 0);
      const x1 = X(i < s.length - 1 ? (s[i].t + s[i + 1].t) / 2 : span);
      shade += `<rect x="${x0}" y="${PAD.t}" width="${Math.max(0, x1 - x0)}" height="${ih}" fill="rgba(255,255,255,0.08)"/>`;
    }
  }
  const pts = s.map((x) => `${X(x.t).toFixed(1)},${Y(x[key]).toFixed(1)}`).join(" ");
  const area = `${X(s[0].t)},${PAD.t + ih} ${pts} ${X(s[s.length - 1].t)},${PAD.t + ih}`;
  const ref = opts.ref ? `<line x1="${PAD.l}" x2="${W - PAD.r}" y1="${Y(opts.ref)}" y2="${Y(opts.ref)}" stroke="rgba(255,255,255,0.35)" stroke-dasharray="4 5"/>` : "";
  return `<svg viewBox="0 0 ${W} ${H}" width="100%" preserveAspectRatio="none" role="img" aria-label="${key} over time">
<defs><linearGradient id="g-${key}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" style="stop-color:${VIOLET}" stop-opacity=".28"/><stop offset="1" style="stop-color:${VIOLET}" stop-opacity="0"/></linearGradient>
<linearGradient id="l-${key}" x1="0" y1="0" x2="1" y2="0"><stop offset="0" style="stop-color:${VIOLET}"/><stop offset="1" style="stop-color:${LILAC}"/></linearGradient></defs>
${shade}${g}${ref}<polygon points="${area}" fill="url(#g-${key})"/><polyline points="${pts}" fill="none" stroke="url(#l-${key})" stroke-width="2" vector-effect="non-scaling-stroke"/></svg>`;
}

/** Stacked bars: where each 5-second stretch's frame time went. */
export function partsChart(r: RunReport) {
  const s = r.samples.filter((x) => x.draws >= r.worldDraws);
  if (s.length < 2) return `<div style="color:rgba(255,255,255,.5);font-size:13px">No frames in the world yet.</div>`;
  const span = Math.max(s[s.length - 1].t, 1);
  const maxY = niceMax(Math.max(...s.map((x) => x.ms)) * 1.05);
  const { iw, ih, g } = axes(maxY, span);
  const bw = Math.max(2, iw / s.length - 1);
  let bars = "";
  s.forEach((x, i) => {
    const cx = PAD.l + (i / s.length) * iw;
    let y = PAD.t + ih;
    let used = 0;
    for (const p of PARTS) {
      const v = Math.max(0, x[p.key] as number);
      const h = (v / maxY) * ih;
      used += v;
      y -= h;
      bars += `<rect x="${cx}" y="${y}" width="${bw}" height="${h}" fill="${p.color}"><title>${clock(x.t)} · ${p.label} ${num(v)} ms</title></rect>`;
    }
    const rest = Math.max(0, x.ms - used);
    const h = (rest / maxY) * ih;
    bars += `<rect x="${cx}" y="${y - h}" width="${bw}" height="${h}" fill="rgba(255,255,255,0.18)"><title>${clock(x.t)} · ${num(x.fps)} fps, ${num(x.ms)} ms in all (${num(rest)} ms elsewhere)</title></rect>`;
  });
  return `<svg viewBox="0 0 ${W} ${H}" width="100%" preserveAspectRatio="none" role="img" aria-label="frame time parts">${g}${bars}</svg>`;
}

/** The whole report as one standalone HTML file (FurrVI's dark and violet), with its log search. */
export function reportHtml(r: RunReport) {
  const name = r.run.path.split(/[\\/]/).pop() ?? "run.log";
  const t = tiles(r)
    .map((x) => `<div class="tile"><div class="k">${esc(x.label)}</div><div class="v">${esc(x.value)}</div><div class="h">${esc(x.hint)}</div></div>`)
    .join("");
  const row = (cells: string[]) => `<tr>${cells.map((c) => `<td>${c}</td>`).join("")}</tr>`;
  const worst = r.worst.map((w) => row([clock(w.t), num(w.fps), num(w.ms), num(w.prep), num(w.wait), num(w.back), String(Math.round(w.draws))])).join("");
  const warns = r.warns.map((w) => row([`<b class="${w.level === "ERROR" ? "bad" : "warn"}">${esc(w.level)}</b>`, esc(w.module), `${esc(w.key)}<div class="ex">${esc(w.example)}</div>`, String(w.n), `${clock(w.first)}–${clock(w.last)}`])).join("");
  const hist = r.history.map((h) => row([esc(h.when ? new Date(h.when).toLocaleString() : "—"), num(h.summary.median), num(h.summary.low), num(h.summary.worst), clock(h.summary.worldS), esc(h.console ?? "—")])).join("");
  const noise = r.noise.map(([k, n]) => row([esc(k), String(n)])).join("");
  const sw = r.switches.map(([k, v]) => `<span class="sw"><b>${esc(k)}</b>=${esc(v)}</span>`).join(" ");
  const groups = [...(r.launch?.sections ?? []), ...((r.gameSettings ?? []).length ? [{ title: "Game settings (settings.xml, as it is now)", rows: r.gameSettings ?? [] }] : [])];
  const launch =
    `<div class="card"><h2>Exact launch settings</h2><div class="sub">${
      r.launch
        ? `Launched ${esc(new Date(r.launch.time).toLocaleString())} with FurrVI ${esc(r.launch.launcherVersion)}: every parameter, switch and setting the launcher handed the game.`
        : "No launch record fits this run (started before this launcher version, or from outside FurrVI)."
    }</div>${r.launch ? `<div class="cmd">${esc(r.launch.command)}</div>` : ""}<div class="grid2">${groups
      .map((g) => `<div><h3>${esc(g.title)} · ${g.rows.length}</h3><table>${g.rows.map(([k, v]) => `<tr><td class="kv">${esc(k)}</td><td class="kv v2">${esc(v)}</td></tr>`).join("")}</table></div>`)
      .join("")}</div>${r.gameSettingsPath ? `<div class="sub">${esc(r.gameSettingsPath)}</div>` : ""}</div>`;
  const legend = PARTS.map((p) => `<span><i style="background:${p.color}"></i>${esc(p.label)}</span>`).join("") + `<span><i style="background:rgba(255,255,255,.18)"></i>Elsewhere</span>`;
  const lines = JSON.stringify(r.lines.map((l) => [l.t, l.level, l.module, l.text])).replace(/</g, "\\u003c");
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>FurrVI run report · ${esc(r.run.label)} · ${esc(name)}</title>
<style>
:root{color-scheme:dark}body{margin:0;background:#07070d;color:#ece9f5;font:14px/1.5 "Segoe UI",system-ui,sans-serif}
main{max-width:1180px;margin:0 auto;padding:32px 28px 60px}
h1{font-size:34px;margin:0;letter-spacing:-.02em}h1 span{background:linear-gradient(90deg,${VIOLET},${LILAC});-webkit-background-clip:text;color:transparent}
.head{color:rgba(255,255,255,.6);margin:6px 0 24px}
.tiles{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:10px;margin-bottom:18px}
.tile,.card{background:rgba(255,255,255,.04);border:1px solid rgba(255,255,255,.08);border-radius:16px}
.tile{padding:12px 14px}.k{font-size:11px;letter-spacing:.08em;text-transform:uppercase;color:rgba(255,255,255,.5);font-weight:600}.v{font-size:26px;font-weight:700;color:#C79BFF}.h{font-size:12px;color:rgba(255,255,255,.45)}
.card{padding:16px 18px;margin-bottom:14px}.card h2{font-size:16px;margin:0}.sub{font-size:12.5px;color:rgba(255,255,255,.5);margin:2px 0 10px}
.legend{display:flex;flex-wrap:wrap;gap:14px;font-size:12px;color:rgba(255,255,255,.65);margin-bottom:6px}.legend i{display:inline-block;width:10px;height:10px;border-radius:3px;margin-right:6px}
table{width:100%;border-collapse:collapse;font-size:13px}td,th{text-align:left;padding:6px 8px;border-top:1px solid rgba(255,255,255,.06);vertical-align:top}th{font-size:11px;text-transform:uppercase;letter-spacing:.06em;color:rgba(255,255,255,.45);font-weight:600;border:0}
.ex{color:rgba(255,255,255,.45);font-size:12px;word-break:break-all}.warn{color:#fbbf24}.bad{color:#f87171}
.sw{display:inline-block;font:12px ui-monospace,Consolas,monospace;background:rgba(166,107,255,.12);border-radius:8px;padding:2px 7px;margin:2px}
.cmd{font:12px ui-monospace,Consolas,monospace;background:rgba(0,0,0,.4);border-radius:10px;padding:10px;word-break:break-all;margin-bottom:10px;color:rgba(255,255,255,.75)}
h3{font-size:11px;letter-spacing:.08em;text-transform:uppercase;color:rgba(255,255,255,.5);margin:10px 0 4px}.kv{font:12px ui-monospace,Consolas,monospace;padding:3px 8px}.v2{color:rgba(255,255,255,.7);word-break:break-all}
.grid2{display:grid;grid-template-columns:1fr 1fr;gap:14px}@media(max-width:900px){.grid2{grid-template-columns:1fr}}
input,select{background:rgba(255,255,255,.06);border:1px solid rgba(255,255,255,.12);color:#fff;border-radius:999px;padding:8px 14px;font:inherit}
#hits{font:12px ui-monospace,Consolas,monospace;max-height:520px;overflow:auto;margin-top:10px}#hits div{padding:2px 0;border-top:1px solid rgba(255,255,255,.04);word-break:break-all}#hits b{color:#C79BFF;font-weight:600}
</style></head><body><main>
<h1>FurrVI · <span>run report</span></h1>
<div class="head">${esc(r.run.label)} · ${esc(name)} · ${esc(r.started ? new Date(r.started).toLocaleString() : "")} · ${clock(r.span)} long · ${r.totalLines.toLocaleString()} log lines${r.console ? ` · ${esc(r.console)}` : ""}</div>
<div class="tiles">${t}</div>
<div class="card"><h2>Frames per second</h2><div class="sub">Every 5 seconds. Shaded: loading (under ${r.worldDraws} draws a frame). Dashed line at 30.</div>${lineChart(r, "fps", { ref: 30 })}</div>
<div class="card"><h2>Draws per frame</h2><div class="sub">More draws, more work for the host: this is what makes busy scenes slower.</div>${lineChart(r, "draws")}</div>
<div class="card"><h2>Where a frame's time goes</h2><div class="sub">Milliseconds per frame in the world, every 5 seconds. Hover a bar for the numbers.</div><div class="legend">${legend}</div>${partsChart(r)}</div>
${sw ? `<div class="card"><h2>Settings this run started with</h2><div class="sub">The VICTORY_ switches from the log's first line: what the launcher really handed the game.</div>${sw}</div>` : ""}
${launch}
<div class="card"><h2>Worst moments in the world</h2><div class="sub">The ten lowest 5-second stretches.</div><table><tr><th>When</th><th>FPS</th><th>ms</th><th>Preparing</th><th>GPU wait</th><th>Copying back</th><th>Draws</th></tr>${worst || row(["—", "", "", "", "", "", ""])}</table></div>
<div class="grid2"><div class="card"><h2>Warnings</h2><div class="sub">Grouped by message (numbers as N).</div><table><tr><th></th><th>Where</th><th>Message</th><th>Times</th><th>From–to</th></tr>${warns || row(["", "", "No warnings.", "", ""])}</table></div>
<div class="card"><h2>Earlier runs</h2><div class="sub">The same build's previous runs, newest first.</div><table><tr><th>When</th><th>Median</th><th>Low</th><th>Worst</th><th>In world</th><th>Console</th></tr>${hist || row(["No earlier runs.", "", "", "", "", ""])}</table></div></div>
<div class="card"><h2>Search the log</h2><div class="sub">The newest ${r.lines.length.toLocaleString()} lines. Words, or /regex/.</div><div style="display:flex;gap:8px;flex-wrap:wrap"><input id="q" placeholder="e.g. heap pass, copying back, WARN" style="flex:1;min-width:220px"><select id="lvl"><option value="">All levels</option><option>ERROR</option><option>WARN</option><option>INFO</option></select></div><div id="hits"></div></div>
<div class="card"><h2>Counted, not listed</h2><div class="sub">Messages that repeat hundreds of times or more.</div><table>${noise || row(["Nothing repeats that often.", ""])}</table></div>
</main><script>
const L=${lines};const q=document.getElementById("q"),lv=document.getElementById("lvl"),h=document.getElementById("hits");
const e=s=>s.replace(/[&<>]/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;"})[c]);
function f(){let t=q.value.trim(),re=null;if(t.length>2&&t.startsWith("/")&&t.endsWith("/")){try{re=new RegExp(t.slice(1,-1),"i")}catch{}}
const lo=t.toLowerCase();const out=[];for(const [s,l,m,x] of L){if(lv.value&&l!==lv.value)continue;const line=l+" "+m+": "+x;
if(t&&!(re?re.test(line):line.toLowerCase().includes(lo)))continue;out.push("<div><b>"+Math.floor(s/60)+":"+String(Math.floor(s%60)).padStart(2,"0")+"</b> "+e(line)+"</div>");if(out.length>=400)break}
h.innerHTML=out.join("")||"<div>No lines match.</div>"}q.oninput=f;lv.onchange=f;f();
</script></body></html>`;
}
