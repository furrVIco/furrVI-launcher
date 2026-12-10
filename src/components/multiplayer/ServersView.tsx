// The Multiplayer page's Servers tab, in the squad page's look (2026-12-10): servers on your Tailscale network (and
// this PC's), with All / Favorites / Recent, search, hide empty / full and direct connect; the picked server's spawn on
// the map, who's on, and Play as your character with a build. Same commands as the old browser (mp_browse / mp_query
// / playOn), same saved favorites and history (localStorage furrvi.mp.favorites / history).
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { Check, ChevronDown, Clock, Copy, Gamepad2, Globe, Play, RefreshCw, Search, Server, Star, Wrench } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Popover } from "@/components/social/parts";
import { LeonidaMap } from "@/components/multiplayer/LeonidaMap";
import { TailscaleSetup } from "@/components/multiplayer/TailscaleSetup";
import { api, isTauri, type MpStatus, type ServerEntry, type TailscaleStatus } from "@/services/api";
import { buildOptions, CHARACTERS, matchBuild, playOn, type BuildOption, type CharacterId } from "@/lib/mpPlay";
import { useApp } from "@/stores/app";
import { useSocial } from "@/stores/social";
import { myId, useSquad } from "@/stores/squad";
import { DEMO } from "@/lib/demo";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

type Saved = { address: string; name: string; at: number };
type Filter = "all" | "favorites" | "recent";

function useSavedList(key: "favorites" | "history"): [Saved[], (f: (l: Saved[]) => Saved[]) => void] {
  const k = `furrvi.mp.${key}`;
  const [list, setList] = useState<Saved[]>(() => {
    try {
      return JSON.parse(localStorage.getItem(k) ?? "[]") as Saved[];
    } catch {
      return [];
    }
  });
  const update = (f: (l: Saved[]) => Saved[]) =>
    setList((old) => {
      const nl = f(old);
      try {
        localStorage.setItem(k, JSON.stringify(nl));
      } catch {
        /* private mode */
      }
      return nl;
    });
  return [list, update];
}

function PingBars({ ms }: { ms: number }) {
  const lvl = ms < 40 ? 4 : ms < 80 ? 3 : ms < 140 ? 2 : 1;
  const col = lvl >= 3 ? "bg-ok" : lvl === 2 ? "bg-amber-300" : "bg-rose-400";
  return (
    <span className="inline-flex items-end gap-[2px]" title={`${ms} ms`}>
      {[1, 2, 3, 4].map((i) => (
        <span key={i} className={cn("w-[3px] rounded-sm", i <= lvl ? col : "bg-white/15")} style={{ height: 4 + i * 3 }} />
      ))}
    </span>
  );
}

const uptime = (s: number) => (s < 60 ? `${s}s` : s < 3600 ? `${Math.floor(s / 60)}m` : `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m`);

/** A server's address as shown: its machine name, never a public IP (the 100.x stays on hover). */
function shownHost(e: ServerEntry) {
  if (e.local) return tr("This PC (test)");
  if (e.own) return tr("This PC");
  return e.dnsName?.split(".")[0] ?? e.host;
}

const card = "rounded-[18px] bg-white/[0.04] ring-1 ring-inset ring-white/[0.08]";
const pill = "flex h-9 cursor-pointer items-center gap-2 rounded-full px-3.5 text-[13.5px] font-medium ring-1 ring-inset transition";

/** The Servers tab: the list (left) and the picked server (right), with `aside` (the Tailscale card) under it. */
export function ServersView({ aside, onDev }: { aside?: ReactNode; onDev?: () => void }) {
  const toast = useApp((s) => s.toast);
  const gameRunning = useApp((s) => s.runtime?.running ?? false);
  const [servers, setServers] = useState<ServerEntry[] | null>(null);
  const [browsing, setBrowsing] = useState(false);
  const [ts, setTs] = useState<TailscaleStatus | null>(null);
  const [st, setSt] = useState<MpStatus | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [favs, setFavs] = useSavedList("favorites");
  const [hist, setHist] = useSavedList("history");
  const [saved, setSaved] = useState<Record<string, ServerEntry | null>>({});
  const [filter, setFilter] = useState<Filter>("all");
  const [q, setQ] = useState("");
  const [hideEmpty, setHideEmpty] = useState(false);
  const [hideFull, setHideFull] = useState(false);
  const [direct, setDirect] = useState("");
  const [busy, setBusy] = useState(false);

  const browse = useCallback(async () => {
    setBrowsing(true);
    try {
      const list = await api.mpBrowse();
      setServers(list);
    } catch (e) {
      setServers([]);
      if (isTauri) toast({ kind: "error", title: tr("Couldn't look for servers"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setBrowsing(false);
    }
  }, [toast]);
  const readTs = useCallback(() => void api.mpTailscale().then(setTs).catch(() => setTs(null)), []);

  useEffect(() => {
    void browse();
    readTs();
    void api.mpStatus().then(setSt).catch(() => undefined);
    const b = window.setInterval(() => void browse(), 15000);
    return () => window.clearInterval(b);
  }, [browse, readTs]);
  // Tailscale: every 4 s while it isn't connected (install / sign-in ticks show up by themselves), else every 30 s
  const tsOk = !!ts?.connected;
  useEffect(() => {
    const t = window.setInterval(readTs, tsOk ? 30000 : 4000);
    return () => window.clearInterval(t);
  }, [tsOk, readTs]);

  // favorites and recent servers that aren't in the list: asked one by one
  const savedKey = [...favs, ...hist].map((s) => s.address).join(",");
  useEffect(() => {
    if (filter === "all") return;
    let alive = true;
    const want = [...new Set([...favs, ...hist].map((s) => s.address))];
    void Promise.all(want.map(async (a) => [a, await api.mpQuery(a).catch(() => null)] as const)).then((r) => alive && setSaved(Object.fromEntries(r)));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [filter, savedKey]);

  const live = new Map((servers ?? []).map((e) => [e.address, e]));
  const offline = (s: Saved): ServerEntry => ({
    address: s.address,
    host: s.address,
    dnsName: null,
    own: false,
    local: false,
    pingMs: 0,
    info: { name: s.name, desc: "", players: [], max: 0, spawn: null, uptime: 0, proto: 0, build: 0 },
  });
  const source: { e: ServerEntry; online: boolean; at?: number }[] =
    filter === "all"
      ? (servers ?? []).map((e) => ({ e, online: true }))
      : (filter === "favorites" ? favs : hist).map((s) => {
          const e = live.get(s.address) ?? saved[s.address] ?? null;
          return { e: e ?? offline(s), online: !!e, at: s.at };
        });
  const ql = q.trim().toLowerCase();
  const rows = source.filter(
    ({ e }) =>
      (!ql || e.info.name.toLowerCase().includes(ql) || e.info.desc.toLowerCase().includes(ql) || e.host.toLowerCase().includes(ql)) &&
      (!hideEmpty || e.info.players.length > 0) &&
      (!hideFull || !e.info.max || e.info.players.length < e.info.max),
  );
  const sel = rows.find((r) => r.e.address === selected) ?? rows[0] ?? null;
  const players = (servers ?? []).reduce((n, e) => n + e.info.players.length, 0);
  const isFav = (a: string) => favs.some((f) => f.address === a);
  const toggleFav = (e: ServerEntry) =>
    setFavs((l) => (l.some((x) => x.address === e.address) ? l.filter((x) => x.address !== e.address) : [{ address: e.address, name: e.info.name, at: Date.now() }, ...l]));

  const play = async (address: string, name: string, pick: BuildOption, character: CharacterId) => {
    setBusy(true);
    try {
      const me = useSocial.getState().me?.displayName ?? "Player";
      if (!DEMO) await playOn(address, pick, me, character);
      setHist((l) => [{ address, name, at: Date.now() }, ...l.filter((x) => x.address !== address)].slice(0, 20));
      toast({
        kind: "ok",
        title: gameRunning ? tr("Connecting to {0}", name) : tr("Joining {0}", name),
        body: gameRunning ? tr("The game joins in a few seconds.") : tr("You join by yourself once you're in the world (take a step)."),
      });
    } catch (err) {
      toast({ kind: "error", title: tr("Couldn't connect"), body: String(err instanceof Error ? err.message : err) });
    } finally {
      setBusy(false);
    }
  };

  const counts: Record<Filter, number> = { all: servers?.length ?? 0, favorites: favs.length, recent: hist.length };

  return (
    <div className="grid gap-5 @[900px]:grid-cols-[minmax(0,1fr)_minmax(300px,380px)]">
      <div className="flex min-w-0 flex-col gap-4">
        {ts && !ts.connected && <TailscaleSetup ts={ts} onTs={readTs} />}
        <section className="glass self-start rounded-[24px] p-[clamp(18px,2.2vh,26px)]">
          <div className="flex flex-wrap items-center gap-3">
            <Server className="size-5 text-soft" aria-hidden />
            <h2 className="text-[19px] font-semibold tracking-[-0.015em] text-strong">{tr("Servers")}</h2>
            <span className="rounded-full bg-cyan-300/10 px-2.5 py-0.5 text-[13px] font-semibold tabular-nums text-cyan-200 ring-1 ring-inset ring-cyan-300/25">
              {tr("{0} players online", players)}
            </span>
            <div className="ml-auto flex items-center gap-2">
              {st?.dev && onDev && (
                <Button size="sm" variant="ghost" onClick={onDev} title={tr("The local test server and bots")}>
                  <Wrench className="size-4" aria-hidden /> {tr("Dev")}
                </Button>
              )}
              <Button size="icon" variant="secondary" onClick={() => void browse()} aria-label={tr("Refresh")}>
                <RefreshCw className={cn("size-4", browsing && "animate-spin")} aria-hidden />
              </Button>
            </div>
          </div>

          <div className="mt-4 flex flex-wrap items-center gap-2">
            {(
              [
                { id: "all", label: tr("All"), icon: Globe },
                { id: "favorites", label: tr("Favorites"), icon: Star },
                { id: "recent", label: tr("Recent"), icon: Clock },
              ] as const
            ).map(({ id, label, icon: I }) => (
              <button
                key={id}
                type="button"
                onClick={() => setFilter(id)}
                className={cn(pill, filter === id ? "bg-white text-[#0d0f14] ring-white" : "bg-white/[0.05] text-soft ring-white/[0.1] hover:bg-white/[0.1] hover:text-strong")}
              >
                <I className="size-4" aria-hidden /> {label}
                <span className={cn("tabular-nums", filter === id ? "text-[#0d0f14]/60" : "text-muted")}>{counts[id]}</span>
              </button>
            ))}
            <span className="mx-1 h-6 w-px bg-white/10" />
            {(
              [
                { on: hideEmpty, set: setHideEmpty, label: tr("Hide empty") },
                { on: hideFull, set: setHideFull, label: tr("Hide full") },
              ] as const
            ).map((t) => (
              <button
                key={t.label}
                type="button"
                onClick={() => t.set(!t.on)}
                className={cn(pill, t.on ? "bg-cyan-300/15 text-cyan-100 ring-cyan-300/30" : "bg-transparent text-muted ring-white/[0.08] hover:text-strong")}
              >
                {t.on && <Check className="size-3.5" aria-hidden />} {t.label}
              </button>
            ))}
            <label className="ml-auto flex h-9 min-w-[180px] flex-1 items-center gap-2 rounded-full bg-white/[0.06] px-3.5 ring-1 ring-inset ring-white/10 @[700px]:max-w-[260px]">
              <Search className="size-4 text-muted" aria-hidden />
              <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={tr("Search servers")} className="w-full bg-transparent text-[14px] text-strong outline-none placeholder:text-muted" />
            </label>
          </div>

          <div className="mt-4 flex flex-col gap-2">
            {servers === null && filter === "all" ? (
              <p className="flex items-center gap-2 py-10 text-[14px] text-muted">
                <RefreshCw className="size-4 animate-spin" aria-hidden /> {tr("Looking for servers on your Tailscale network…")}
              </p>
            ) : rows.length === 0 ? (
              <div className={cn(card, "flex flex-col items-center gap-2 px-6 py-12 text-center")}>
                <Server className="size-8 text-white/20" aria-hidden />
                <p className="text-[15px] font-medium text-strong">
                  {source.length ? tr("No server matches") : filter === "favorites" ? tr("No favorites yet") : filter === "recent" ? tr("You haven't joined a server yet") : tr("No servers right now")}
                </p>
                <p className="max-w-[460px] text-[13.5px] text-muted">
                  {filter === "favorites"
                    ? tr("Star a server to keep it here.")
                    : tr("Squads are the easy way to play: host one from the Host tab. A friend's server shows here once they share their PC with you in Tailscale.")}
                </p>
              </div>
            ) : (
              rows.map(({ e, online, at }) => {
                const n = e.info.players.length;
                const full = !!e.info.max && n >= e.info.max;
                const fav = isFav(e.address);
                const picked = sel?.e.address === e.address;
                return (
                  <div
                    key={e.address}
                    role="button"
                    tabIndex={0}
                    onClick={() => setSelected(e.address)}
                    onDoubleClick={() => online && !full && setSelected(e.address)}
                    onKeyDown={(k) => k.key === "Enter" && setSelected(e.address)}
                    className={cn(card, "flex cursor-pointer items-center gap-3.5 px-3.5 py-3 transition", picked ? "bg-white/[0.09] ring-white/25" : "hover:bg-white/[0.07]", !online && "opacity-60")}
                  >
                    <button
                      type="button"
                      aria-label={fav ? tr("Remove from favorites") : tr("Add to favorites")}
                      onClick={(ev) => (ev.stopPropagation(), toggleFav(e))}
                      className="grid size-8 shrink-0 cursor-pointer place-items-center rounded-full hover:bg-white/10"
                    >
                      <Star className={cn("size-4", fav ? "fill-amber-300 text-amber-300" : "text-white/30")} aria-hidden />
                    </button>
                    <div className="min-w-0 flex-1">
                      <p className="flex items-center gap-2">
                        <span className="truncate text-[15px] font-semibold text-strong">{e.info.name}</span>
                        {e.own && (
                          <span className="shrink-0 rounded-full bg-[rgb(236_72_153/0.15)] px-2 py-0.5 text-[11px] font-semibold uppercase tracking-[0.08em] text-[rgb(249_168_212)] ring-1 ring-inset ring-[rgb(236_72_153/0.3)]">
                            {e.local ? tr("Test") : tr("Yours")}
                          </span>
                        )}
                      </p>
                      <p className="truncate text-[13px] text-muted">
                        {online ? (
                          <>
                            {e.info.desc ? `${e.info.desc} · ` : ""}
                            <span title={e.address}>{shownHost(e)}</span>
                          </>
                        ) : (
                          tr("Offline")
                        )}
                        {at && filter === "recent" ? ` · ${new Date(at).toLocaleDateString()}` : ""}
                      </p>
                    </div>
                    {online && (
                      <>
                        <span className={cn("shrink-0 rounded-full px-2.5 py-0.5 text-[13px] font-semibold tabular-nums ring-1 ring-inset", full ? "bg-rose-400/10 text-rose-300 ring-rose-400/25" : n ? "bg-ok/10 text-ok ring-ok/25" : "bg-white/[0.05] text-muted ring-white/10")}>
                          {n} / {e.info.max}
                        </span>
                        <span className="flex w-[64px] shrink-0 items-center justify-end gap-2 text-[13px] tabular-nums text-soft">
                          <PingBars ms={e.pingMs} /> {e.pingMs}
                        </span>
                      </>
                    )}
                  </div>
                );
              })
            )}
          </div>

          <div className="mt-5 flex flex-wrap items-center gap-2.5 border-t border-white/[0.08] pt-5">
            <span className="text-[14px] font-medium text-soft">{tr("Direct connect")}</span>
            <label className="flex h-10 min-w-[220px] flex-1 items-center rounded-full bg-white/[0.06] px-4 ring-1 ring-inset ring-white/10">
              <input
                value={direct}
                onChange={(e) => setDirect(e.target.value)}
                onKeyDown={(k) => k.key === "Enter" && direct.trim() && setSelected(direct.trim())}
                placeholder={tr("Tailscale machine name or 100.x address")}
                className="w-full bg-transparent font-mono text-[13.5px] text-strong outline-none placeholder:font-sans placeholder:text-muted"
              />
            </label>
            <DirectPlay address={direct.trim()} busy={busy} onPlay={play} />
          </div>
        </section>
      </div>

      <aside className="flex flex-col gap-5">
        {sel ? (
          <ServerPanel e={sel.e} online={sel.online} fav={isFav(sel.e.address)} onFav={() => toggleFav(sel.e)} busy={busy} gameRunning={gameRunning} onPlay={play} />
        ) : (
          <section className="glass rounded-[24px] p-[clamp(16px,2vh,22px)] text-[14px] text-muted">{tr("Pick a server: its spawn point, who's on and the ping show here.")}</section>
        )}
        {aside}
      </aside>
    </div>
  );
}

/** What you play as on a server: your squad character (or the last one you picked) and a build of this PC. */
function usePlayAs(): { character: CharacterId; setCharacter: (c: CharacterId) => void; opts: BuildOption[]; pick: BuildOption | null; setPick: (b: BuildOption) => void } {
  const squadChar = useSquad((s) => s.squad?.members.find((m) => m.id === myId())?.character);
  const [character, setChar] = useState<CharacterId>(() => (localStorage.getItem("furrvi.mp.character") as CharacterId | null) ?? squadChar ?? "lucia");
  const [opts, setOpts] = useState<BuildOption[]>(DEMO ? [{ value: "max", label: "MAX" }, { value: "high", label: "HIGH" }] : []);
  const [pick, setPickState] = useState<BuildOption | null>(DEMO ? { value: "max", label: "MAX" } : null);
  useEffect(() => {
    if (DEMO) return;
    void buildOptions().then((o) => {
      setOpts(o);
      const last = localStorage.getItem("furrvi.mp.build") ?? "";
      setPickState(matchBuild(o, last, last));
    });
  }, []);
  return {
    character,
    setCharacter: (c) => (setChar(c), localStorage.setItem("furrvi.mp.character", c)),
    opts,
    pick,
    setPick: (b) => (setPickState(b), localStorage.setItem("furrvi.mp.build", b.value)),
  };
}

function PlayAsRow({ p }: { p: ReturnType<typeof usePlayAs> }) {
  const [open, setOpen] = useState<"char" | "build" | null>(null);
  const chip = "flex h-11 flex-1 cursor-pointer items-center gap-2.5 rounded-full bg-white/[0.06] pl-1.5 pr-3 text-[14px] ring-1 ring-inset ring-white/[0.1] hover:bg-white/[0.1]";
  return (
    <div className="flex gap-2">
      <div className="relative flex-1">
        <button type="button" className={cn(chip, "w-full")} onClick={() => setOpen("char")}>
          <img src={`/assets/mp/characters/${p.character}.webp`} alt="" className="size-8 rounded-full object-cover object-[50%_20%]" />
          <span className="min-w-0 flex-1 text-left leading-tight">
            <span className="block text-[11px] uppercase tracking-[0.1em] text-muted">{tr("Playing as")}</span>
            <span className="block truncate font-medium text-strong">{CHARACTERS.find((c) => c.id === p.character)?.name}</span>
          </span>
          <ChevronDown className="size-4 text-muted" aria-hidden />
        </button>
        <Popover open={open === "char"} onClose={() => setOpen(null)} float className="w-[260px] p-2">
          <div className="grid grid-cols-2 gap-2">
            {CHARACTERS.map((c) => (
              <button
                key={c.id}
                type="button"
                onClick={() => (p.setCharacter(c.id), setOpen(null))}
                className={cn("relative cursor-pointer overflow-hidden rounded-2xl ring-1 ring-inset", c.id === p.character ? "ring-2 ring-[rgb(236_72_153)]" : "ring-white/10 hover:ring-white/30")}
              >
                <img src={`/assets/mp/characters/${c.id}.webp`} alt="" className="aspect-[4/5] w-full object-cover" />
                <span className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/85 to-transparent pb-2 pt-6 text-center text-[13.5px] font-semibold text-white">{c.name}</span>
              </button>
            ))}
          </div>
        </Popover>
      </div>
      <div className="relative">
        <button type="button" className={cn(chip, "pl-3.5")} onClick={() => setOpen("build")} disabled={!p.opts.length}>
          <Gamepad2 className="size-4 text-muted" aria-hidden />
          <span className="text-left leading-tight">
            <span className="block text-[11px] uppercase tracking-[0.1em] text-muted">{tr("Build")}</span>
            <span className="block font-medium text-strong">{p.pick?.label ?? "…"}</span>
          </span>
          <ChevronDown className="size-4 text-muted" aria-hidden />
        </button>
        <Popover open={open === "build"} onClose={() => setOpen(null)} float className="w-52 p-1.5">
          {p.opts.map((o) => (
            <button
              key={o.value}
              type="button"
              onClick={() => (p.setPick(o), setOpen(null))}
              className="flex w-full cursor-pointer items-center justify-between rounded-xl px-3 py-2 text-left text-[14px] text-soft hover:bg-white/[0.07] hover:text-strong"
            >
              {o.label}
              {o.value === p.pick?.value && <Check className="size-4 text-ok" aria-hidden />}
            </button>
          ))}
        </Popover>
      </div>
    </div>
  );
}

type PlayFn = (address: string, name: string, pick: BuildOption, character: CharacterId) => Promise<void>;

function ServerPanel({ e, online, fav, onFav, busy, gameRunning, onPlay }: { e: ServerEntry; online: boolean; fav: boolean; onFav: () => void; busy: boolean; gameRunning: boolean; onPlay: PlayFn }) {
  const p = usePlayAs();
  const sp = e.info.spawn;
  const full = !!e.info.max && e.info.players.length >= e.info.max;
  const focus = useMemo<[number, number] | null>(() => (sp ? [sp[0], sp[1]] : null), [sp?.[0], sp?.[1]]); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <section className="glass overflow-hidden rounded-[24px]">
      <LeonidaMap
        focus={focus}
        focusSpan={5000}
        markers={sp ? [{ x: sp[0], y: sp[1], tone: "spawn", label: tr("Spawn point") }] : []}
        className="h-[clamp(220px,30vh,320px)] w-full"
        overlay={
          <div className="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/85 via-black/40 to-transparent px-5 pb-4 pt-14">
            <div className="text-[11px] font-semibold uppercase tracking-[0.14em] text-white/60">{sp ? tr("Spawn point") : tr("No spawn point set")}</div>
            <div className="truncate text-xl font-semibold tracking-tight text-white">{e.info.name}</div>
          </div>
        }
      />
      <div className="p-[clamp(16px,2vh,20px)]">
        {e.info.desc && <p className="mb-4 text-[14px] leading-relaxed text-soft">{e.info.desc}</p>}
        {online ? (
          <>
            <div className="grid grid-cols-3 gap-2">
              {[
                { k: tr("Players"), v: `${e.info.players.length} / ${e.info.max}` },
                { k: tr("Ping"), v: `${e.pingMs} ms` },
                { k: tr("Up"), v: uptime(e.info.uptime) },
              ].map((x) => (
                <div key={x.k} className={cn(card, "px-3 py-2.5")}>
                  <div className="text-[11px] uppercase tracking-[0.12em] text-muted">{x.k}</div>
                  <div className="text-[15px] font-semibold tabular-nums text-strong">{x.v}</div>
                </div>
              ))}
            </div>
            <p className="mb-2 mt-5 text-[11px] font-semibold uppercase tracking-[0.14em] text-muted">{tr("Online now")}</p>
            {e.info.players.length === 0 ? (
              <p className="text-[13.5px] text-muted">{tr("Nobody yet. Be the first.")}</p>
            ) : (
              <ul className="flex max-h-[168px] flex-col gap-1 overflow-auto">
                {e.info.players.map((pl) => (
                  <li key={pl.id} className="flex items-center justify-between rounded-xl bg-white/[0.04] px-3 py-1.5 text-[14px]">
                    <span className="text-strong">{pl.name}</span>
                    <span className="flex items-center gap-2 text-[12px] tabular-nums text-muted">
                      <PingBars ms={pl.ping} /> {pl.ping} ms
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </>
        ) : (
          <p className="text-[14px] text-muted">{tr("This server isn't answering right now.")}</p>
        )}
        <div className="mt-4 flex items-center justify-between gap-3 text-[12.5px] text-muted">
          <span className="flex items-center gap-1.5 truncate" title={e.address}>
            <Globe className="size-3.5" aria-hidden /> {online ? shownHost(e) : e.address}
          </span>
          {!e.local && (
            <button type="button" onClick={() => void navigator.clipboard?.writeText(e.dnsName ?? e.address)} className="flex cursor-pointer items-center gap-1 hover:text-strong">
              <Copy className="size-3.5" aria-hidden /> {tr("Copy")}
            </button>
          )}
        </div>
        <div className="mt-4 border-t border-white/[0.08] pt-4">
          <PlayAsRow p={p} />
          <div className="mt-3 flex gap-2">
            <Button size="lg" variant="primary" className="flex-1" loading={busy} disabled={!online || full || !p.pick} onClick={() => p.pick && void onPlay(e.address, e.info.name, p.pick, p.character)}>
              <Play className="size-4" aria-hidden /> {full ? tr("Full") : gameRunning ? tr("Connect") : tr("Play")}
            </Button>
            <Button size="lg" variant="secondary" onClick={onFav} aria-label={fav ? tr("Remove from favorites") : tr("Add to favorites")}>
              <Star className={cn("size-4", fav && "fill-amber-300 text-amber-300")} aria-hidden />
            </Button>
          </div>
        </div>
      </div>
    </section>
  );
}

/** Direct connect's own Play: your character and build from the server panel's last pick. */
function DirectPlay({ address, busy, onPlay }: { address: string; busy: boolean; onPlay: PlayFn }) {
  const p = usePlayAs();
  return (
    <Button variant="secondary" disabled={!address || busy || !p.pick} onClick={() => p.pick && void onPlay(address, address, p.pick, p.character)}>
      <Play className="size-4" aria-hidden /> {tr("Connect")}
    </Button>
  );
}
