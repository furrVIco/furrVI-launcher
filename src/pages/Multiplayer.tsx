// Multiplayer (2026-12-02): a server browser in the style of FiveM's, over Tailscale.
//
// Servers are found only on your Tailscale network: this PC and every online machine Tailscale lists are asked for
// their server's INFO (name, description, players, spawn). Only tailnet (100.x) addresses and machine names are used;
// your public IP is never read or shown. Tabs: Servers (browse + details + connect), Favorites, History, Host (your
// server: name, description, slots, spawn point on the real map), Profile (your name and character, with portraits
// rendered from the game's own models) and Dev (the local test server and bots, only where FurrVI-mp is).
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Clock,
  Copy,
  FolderOpen,
  Gamepad2,
  Globe,
  History,
  MapPin,
  Play,
  RefreshCw,
  Search,
  Server,
  Square,
  Star,
  User,
  Users,
  Wrench,
} from "lucide-react";
import { launchNow } from "@/components/launcher/GameControls";
import { useDarner, useDarnerInfo } from "@/components/launcher/Darner";
import { useAstra, useAstraInfo } from "@/components/launcher/Astra";
import { useVodka, useVodkaInfo } from "@/components/launcher/Vodka";
import { invoke } from "@tauri-apps/api/core";
import type { CustomStatus } from "@/types/api";
import {
  api,
  isTauri,
  type HostSettings,
  type MpCharacter,
  type MpProfile,
  type MpStatus,
  type ServerEntry,
  type TailscaleStatus,
} from "@/services/api";
import { useApp } from "@/stores/app";
import { Badge, PageHeader, PageTabs, Panel, PanelTitle, SectionLabel, Spinner } from "@/components/ui/primitives";
import { Button } from "@/components/ui/button";
import { Select, Switch } from "@/components/ui/controls";
import { LeonidaMap, type MapMarker } from "@/components/multiplayer/LeonidaMap";
import { Portrait, refreshPortraits } from "@/components/multiplayer/Portrait";
import { TailscaleSetup } from "@/components/multiplayer/TailscaleSetup";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

type Tab = "servers" | "favorites" | "history" | "host" | "profile" | "dev";
const GROUND_Z = -10000;

// --- small stored lists (favorites, history) ---

type Saved = { address: string; name: string; at: number };

function useStoredList(key: string): [Saved[], (f: (l: Saved[]) => Saved[]) => void] {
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

function useStored(key: string, initial: string): [string, (v: string) => void] {
  const k = `furrvi.mp.${key}`;
  const [v, setV] = useState(() => {
    try {
      return localStorage.getItem(k) ?? initial;
    } catch {
      return initial;
    }
  });
  return [
    v,
    (nv: string) => {
      setV(nv);
      try {
        localStorage.setItem(k, nv);
      } catch {
        /* */
      }
    },
  ];
}

// --- bits ---

function TextInput({ value, onChange, placeholder, icon, className, onEnter, maxLength, mono }: {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  icon?: React.ReactNode;
  className?: string;
  onEnter?: () => void;
  maxLength?: number;
  mono?: boolean;
}) {
  return (
    <label className={cn("relative flex items-center", className)}>
      {icon && <span className="pointer-events-none absolute left-3.5 text-muted">{icon}</span>}
      <input
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && onEnter?.()}
        placeholder={placeholder}
        maxLength={maxLength}
        spellCheck={false}
        className={cn(
          "h-10 w-full rounded-full bg-white/[0.06] pr-4 text-sm text-strong ring-1 ring-white/10 outline-none placeholder:text-muted focus:ring-brand/50",
          icon ? "pl-10" : "pl-4",
          mono && "font-mono",
        )}
      />
    </label>
  );
}

function PingBars({ ms }: { ms: number }) {
  const lvl = ms < 40 ? 4 : ms < 80 ? 3 : ms < 140 ? 2 : 1;
  const col = lvl >= 3 ? "bg-emerald-400" : lvl === 2 ? "bg-amber-300" : "bg-rose-400";
  return (
    <span className="inline-flex items-end gap-[2px]" title={`${ms} ms`}>
      {[1, 2, 3, 4].map((i) => (
        <span key={i} className={cn("w-[3px] rounded-sm", i <= lvl ? col : "bg-white/15")} style={{ height: 4 + i * 3 }} />
      ))}
    </span>
  );
}

function uptime(s: number) {
  if (s < 60) return `${s}s`;
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  return `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m`;
}

/** What a server's address is shown as: its machine name, never a public IP (the 100.x stays on hover). */
function shownHost(e: ServerEntry) {
  if (e.local) return tr("This PC (test)");
  if (e.own) return tr("This PC");
  return e.dnsName?.split(".")[0] ?? e.host;
}

// --- the page ---

export function Multiplayer() {
  const toast = useApp((s) => s.toast);
  const gameRunning = useApp((s) => s.runtime?.running ?? false);
  const [tab, setTab] = useStored("tab", "servers") as [Tab, (t: Tab) => void];
  const [st, setSt] = useState<MpStatus | null>(null);
  const [ts, setTs] = useState<TailscaleStatus | null>(null);
  const [servers, setServers] = useState<ServerEntry[] | null>(null);
  const [browsing, setBrowsing] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [profile, setProfile] = useState<MpProfile | null>(null);
  const [chars, setChars] = useState<MpCharacter[]>([]);
  const [favs, setFavs] = useStoredList("favorites");
  const [hist, setHist] = useStoredList("history");
  const [busy, setBusy] = useState(false);
  // the build "Play & connect" starts: "mid", "max", "astra", "vodka" or "custom:<id>"; empty: what Home has selected
  const [buildPick, setBuildPick] = useStored("build", "");
  const darner = useDarnerInfo();
  const astra = useAstraInfo();
  const vodka = useVodkaInfo();
  const homeTier = useApp((s) => s.config?.selectedTier ?? "mid");
  const [customs, setCustoms] = useState<CustomStatus[]>([]);
  useEffect(() => {
    if (isTauri) void api.customList().then(setCustoms).catch(() => setCustoms([]));
  }, []);
  const buildOptions = useMemo(() => {
    // HIGH is no longer offered on Launch, so it is not a multiplayer pick either
    const o: { value: string; label: string }[] = [{ value: "mid", label: "MID" }];
    if (darner?.exeOk) o.push({ value: "max", label: "MAX" });
    if (astra?.exeOk) o.push({ value: "astra", label: "ASTRA" });
    if (vodka?.exeOk) o.push({ value: "vodka", label: "VODKA" });
    for (const c of customs) if (c.state === "ready") o.push({ value: `custom:${c.build.id}`, label: c.build.name });
    return o;
  }, [darner?.exeOk, astra?.exeOk, vodka?.exeOk, customs]);
  const homePick = darner?.prefs.selected ? "max" : astra?.prefs.selected ? "astra" : vodka?.prefs.selected ? "vodka" : homeTier;
  const build = buildOptions.some((o) => o.value === buildPick) ? buildPick : buildOptions.some((o) => o.value === homePick) ? homePick : "mid";

  const refreshStatus = useCallback(async () => {
    try {
      setSt(await api.mpStatus());
    } catch {
      /* */
    }
  }, []);
  const refreshTs = useCallback(async () => {
    try {
      setTs(await api.mpTailscale());
    } catch {
      setTs(null);
    }
  }, []);
  const browse = useCallback(async () => {
    setBrowsing(true);
    try {
      const list = await api.mpBrowse();
      setServers(list);
      setSelected((sel) => sel ?? list[0]?.address ?? null);
    } catch (e) {
      setServers([]);
      if (isTauri) toast({ kind: "error", title: tr("Couldn't look for servers"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setBrowsing(false);
    }
  }, [toast]);

  useEffect(() => {
    void refreshStatus();
    void refreshTs();
    void browse();
    void api.mpProfileGet().then(setProfile).catch(() => setProfile({ name: "", character: "", model: "" }));
    void api.mpCharacters().then(setChars).catch(() => setChars([]));
    const a = window.setInterval(() => void refreshStatus(), 3000);
    const b = window.setInterval(() => void browse(), 15000);
    const c = window.setInterval(() => {
      refreshPortraits();
      void api.mpCharacters().then(setChars).catch(() => undefined);
    }, 60000);
    return () => {
      window.clearInterval(a);
      window.clearInterval(b);
      window.clearInterval(c);
    };
  }, [refreshStatus, refreshTs, browse]);
  // Tailscale: every 4 s while it isn't connected (so install / sign-in ticks show up by themselves), else every 30 s
  const tsConnected = !!ts?.connected;
  useEffect(() => {
    if (tsConnected) void browse();
    const t = window.setInterval(() => void refreshTs(), tsConnected ? 30000 : 4000);
    return () => window.clearInterval(t);
  }, [tsConnected, refreshTs, browse]);

  const myChar = chars.find((c) => c.slug === profile?.character);

  /** Points the game at a server and starts (or asks the running game) to connect. */
  const connect = async (e: { address: string; name: string }) => {
    setBusy(true);
    try {
      await api.mpInstall(true); // the plugin the launcher carries goes into the game (nothing on a PC with FurrVI-mp)
      await api.mpSetServer(e.address);
      await api.mpAutoconnect(true);
      setHist((l) => [{ address: e.address, name: e.name, at: Date.now() }, ...l.filter((x) => x.address !== e.address)].slice(0, 20));
      if (gameRunning) {
        toast({ kind: "ok", title: tr("Connecting to {0}", e.name), body: tr("The game joins in a few seconds.") });
      } else {
        const joining = () => toast({ kind: "ok", title: tr("Joining {0}", e.name), body: tr("You join by yourself once you're in the world (take a step).") });
        // the server's address and the join request go into the game folder the build plays (MAX: its own, darner_launch copies them)
        const failed = async (err: unknown) => {
          await api.mpAutoconnect(false);
          throw err;
        };
        if (build === "max") {
          if (!useApp.getState().config?.trainer.enabled) {
            await api.mpAutoconnect(false);
            throw new Error(tr("Multiplayer under MAX needs the Mod menu on (Mods page): the multiplayer plugin loads with it."));
          }
          await invoke("darner_launch").catch(failed);
          void useDarner.getState().refresh();
          joining();
        } else if (build === "astra") {
          if (!useApp.getState().config?.trainer.enabled) {
            await api.mpAutoconnect(false);
            throw new Error(tr("Multiplayer under {0} needs the Mod menu on (Mods page): the multiplayer plugin loads with it.", "ASTRA"));
          }
          await invoke<string>("astra_launch", { edition: "astra" }).catch(failed);
          void useAstra.getState().refresh();
          joining();
        } else if (build === "vodka") {
          if (!useApp.getState().config?.trainer.enabled) {
            await api.mpAutoconnect(false);
            throw new Error(tr("Multiplayer under {0} needs the Mod menu on (Mods page): the multiplayer plugin loads with it.", "VODKA"));
          }
          await invoke("vodka_launch").catch(failed);
          void useVodka.getState().refresh();
          joining();
        } else if (build.startsWith("custom:")) {
          const c = customs.find((x) => `custom:${x.build.id}` === build);
          const since = Date.now();
          useApp.getState().setLaunching({ tier: "mid", since, custom: c?.build.name });
          await api.customLaunch(build.slice("custom:".length)).catch((err) => {
            if (useApp.getState().launching?.since === since) useApp.getState().setLaunching(null);
            return failed(err);
          });
          const cur = useApp.getState().launching;
          if (cur?.since === since) useApp.getState().setLaunching({ ...cur, started: true });
          joining();
        } else {
          const tier = build as "mid" | "high";
          useApp.getState().setLaunching({ tier, since: Date.now() });
          await launchNow(tier);
          if (!useApp.getState().launching) await api.mpAutoconnect(false);
          else joining();
        }
        setTimeout(() => void useApp.getState().refreshRuntime(), 3000);
      }
    } catch (err) {
      toast({ kind: "error", title: tr("Couldn't connect"), body: String(err instanceof Error ? err.message : err) });
    } finally {
      setBusy(false);
    }
  };

  const toggleFav = (e: ServerEntry) =>
    setFavs((l) => (l.some((x) => x.address === e.address) ? l.filter((x) => x.address !== e.address) : [{ address: e.address, name: e.info.name, at: Date.now() }, ...l]));

  const tabs: { id: Tab; label: string; icon: typeof Server }[] = [
    { id: "servers", label: "Servers", icon: Server },
    { id: "favorites", label: "Favorites", icon: Star },
    { id: "history", label: "History", icon: History },
    { id: "host", label: "Host", icon: Globe },
    { id: "profile", label: "Profile", icon: User },
  ];
  if (st?.dev) tabs.push({ id: "dev", label: "Dev", icon: Wrench });
  const shownTab: Tab = tabs.some((t) => t.id === tab) ? tab : "servers";

  return (
    <div className="@container">
      <PageHeader
        image="/assets/pages/tools.webp"
        eyebrow={tr("Multiplayer")}
        title={tr("Play together")}
        description={tr("Servers on your private Tailscale network. Nobody outside it can see them, and your IP is never shown.")}
        right={
          <div className="flex flex-wrap items-center gap-3">
            <PageTabs label="Multiplayer sections" tabs={tabs} value={shownTab} onChange={setTab} />
            <label className="flex items-center gap-2" title={tr("The build Play & connect starts")}>
              <span className="text-xs font-medium text-soft">{tr("Play with")}</span>
              <Select label="Build to play multiplayer with" value={build} onChange={setBuildPick} options={buildOptions} disabled={gameRunning} className="!w-44" />
            </label>
            <button
              type="button"
              onClick={() => setTab("profile")}
              className="flex h-[clamp(52px,5.6vh,64px)] cursor-pointer items-center gap-3 rounded-full bg-[rgb(var(--shade)/0.45)] py-1.5 pl-1.5 pr-5 ring-1 ring-inset ring-white/[0.12] backdrop-blur-xl hover:bg-white/[0.08]"
            >
              <Portrait model={myChar?.model ?? ""} name={myChar?.name ?? profile?.name ?? "?"} className="h-full aspect-square rounded-full" eager />
              <span className="text-left leading-tight">
                <span className="block text-sm font-semibold text-strong">{profile?.name || tr("Set your name")}</span>
                <span className="block text-xs text-muted">{myChar?.name ?? tr("Your own character")}</span>
              </span>
            </button>
          </div>
        }
      />
      {ts && !ts.connected && shownTab !== "dev" && shownTab !== "host" && <TailscaleSetup ts={ts} onTs={() => void refreshTs()} className="mb-4" />}
      {shownTab === "servers" && (
        <ServersTab
          servers={servers}
          browsing={browsing}
          onRefresh={() => void browse()}
          selected={selected}
          onSelect={setSelected}
          favs={favs}
          onFav={toggleFav}
          onConnect={(e) => void connect({ address: e.address, name: e.info.name })}
          onDirect={(addr) => void connect({ address: addr, name: addr })}
          busy={busy}
          gameRunning={gameRunning}
        />
      )}
      {(shownTab === "favorites" || shownTab === "history") && (
        <SavedTab
          kind={shownTab}
          list={shownTab === "favorites" ? favs : hist}
          onRemove={(a) => (shownTab === "favorites" ? setFavs : setHist)((l) => l.filter((x) => x.address !== a))}
          onConnect={(e) => void connect(e)}
          busy={busy}
          gameRunning={gameRunning}
        />
      )}
      {shownTab === "host" && <HostTab st={st} ts={ts} onTs={() => void refreshTs()} onStatus={() => void refreshStatus()} onBrowse={() => void browse()} onConnect={(e) => void connect(e)} gameRunning={gameRunning} />}
      {shownTab === "profile" && profile && <ProfileTab profile={profile} chars={chars} onSaved={setProfile} />}
      {shownTab === "dev" && st && <DevTab st={st} onStatus={() => void refreshStatus()} onBrowse={() => void browse()} />}
    </div>
  );
}

// --- Servers ---

function ServerRows({
  rows,
  selected,
  onSelect,
  favs,
  onFav,
  onConnect,
}: {
  rows: ServerEntry[];
  selected: string | null;
  onSelect: (a: string) => void;
  favs: Saved[];
  onFav: (e: ServerEntry) => void;
  onConnect: (e: ServerEntry) => void;
}) {
  return (
    <div className="overflow-hidden rounded-xl ring-1 ring-white/[0.07]">
      <div className="grid grid-cols-[36px_minmax(0,1fr)_110px_70px] items-center gap-3 bg-white/[0.04] px-3 py-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
        <span />
        <span>{tr("Server")}</span>
        <span className="text-right">{tr("Players")}</span>
        <span className="text-right">{tr("Ping")}</span>
      </div>
      {rows.map((e) => {
        const fav = favs.some((f) => f.address === e.address);
        const n = e.info.players.length;
        return (
          <div
            key={e.address}
            role="button"
            tabIndex={0}
            onClick={() => onSelect(e.address)}
            onDoubleClick={() => onConnect(e)}
            onKeyDown={(k) => k.key === "Enter" && onConnect(e)}
            className={cn(
              "grid cursor-pointer grid-cols-[36px_minmax(0,1fr)_110px_70px] items-center gap-3 border-t border-white/[0.05] px-3 py-3 transition-colors",
              selected === e.address ? "bg-white/[0.09]" : "hover:bg-white/[0.04]",
            )}
          >
            <button
              type="button"
              title={fav ? tr("Remove from favorites") : tr("Add to favorites")}
              onClick={(ev) => {
                ev.stopPropagation();
                onFav(e);
              }}
              className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full hover:bg-white/10"
            >
              <Star className={cn("h-4 w-4", fav ? "fill-amber-300 text-amber-300" : "text-white/30")} />
            </button>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <span className="truncate text-[15px] font-semibold text-strong">{e.info.name}</span>
                {e.own && <Badge tone={e.local ? "muted" : "brand"}>{e.local ? tr("Test") : tr("Yours")}</Badge>}
              </div>
              <div className="truncate text-[13px] text-muted">
                {e.info.desc ? `${e.info.desc} · ` : ""}
                <span title={e.address}>{shownHost(e)}</span>
              </div>
            </div>
            <span className={cn("text-right font-mono text-sm", n >= e.info.max ? "text-rose-300" : n > 0 ? "text-strong" : "text-muted")}>
              {n}/{e.info.max}
            </span>
            <span className="flex items-center justify-end gap-2 font-mono text-sm text-soft">
              <PingBars ms={e.pingMs} /> {e.pingMs}
            </span>
          </div>
        );
      })}
    </div>
  );
}

function ServerDetails({ e, fav, onFav, onConnect, busy, gameRunning }: { e: ServerEntry; fav: boolean; onFav: () => void; onConnect: () => void; busy: boolean; gameRunning: boolean }) {
  const sp = e.info.spawn;
  const copy = () => void navigator.clipboard?.writeText(e.dnsName ?? e.address);
  return (
    <Panel className="overflow-hidden p-0">
      <LeonidaMap
        interactive={false}
        focus={sp ? [sp[0], sp[1]] : null}
        focusSpan={4200}
        markers={sp ? [{ x: sp[0], y: sp[1], tone: "spawn", label: tr("Spawn point") }] : []}
        className="h-[clamp(180px,24vh,260px)]"
        overlay={
          <div className="pointer-events-none absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/85 via-black/40 to-transparent px-5 pb-4 pt-14">
            <div className="text-[11px] font-semibold uppercase tracking-[0.14em] text-white/60">{sp ? tr("Spawn point") : tr("No spawn point set")}</div>
            <div className="truncate text-xl font-semibold tracking-tight text-white">{e.info.name}</div>
          </div>
        }
      />
      <div className="p-5">
        {e.info.desc && <p className="mb-4 text-sm leading-relaxed text-soft">{e.info.desc}</p>}
        <div className="grid grid-cols-3 gap-2">
          {[
            { k: tr("Players"), v: `${e.info.players.length}/${e.info.max}` },
            { k: tr("Ping"), v: `${e.pingMs} ms` },
            { k: tr("Up"), v: uptime(e.info.uptime) },
          ].map((x) => (
            <div key={x.k} className="rounded-xl bg-white/[0.05] px-3 py-2.5 ring-1 ring-inset ring-white/[0.06]">
              <div className="text-[11px] uppercase tracking-[0.12em] text-muted">{x.k}</div>
              <div className="font-mono text-[15px] text-strong">{x.v}</div>
            </div>
          ))}
        </div>
        <SectionLabel className="mt-5">{tr("Online now")}</SectionLabel>
        {e.info.players.length === 0 ? (
          <p className="text-sm text-muted">{tr("Nobody yet. Be the first.")}</p>
        ) : (
          <ul className="flex max-h-[180px] flex-col gap-1 overflow-auto">
            {e.info.players.map((p) => (
              <li key={p.id} className="flex items-center justify-between rounded-lg bg-white/[0.04] px-3 py-1.5 text-sm">
                <span className="text-strong">{p.name}</span>
                <span className="flex items-center gap-2 font-mono text-xs text-muted">
                  <PingBars ms={p.ping} /> {p.ping} ms
                </span>
              </li>
            ))}
          </ul>
        )}
        <div className="mt-5 flex items-center justify-between gap-3 text-xs text-muted">
          <span className="flex items-center gap-1.5 truncate" title={e.address}>
            <Globe className="h-3.5 w-3.5" /> {shownHost(e)}
          </span>
          {!e.local && (
            <button type="button" onClick={copy} className="flex cursor-pointer items-center gap-1 hover:text-strong" title={tr("Copy the address for a friend")}>
              <Copy className="h-3.5 w-3.5" /> {tr("Copy")}
            </button>
          )}
        </div>
        <div className="mt-4 flex gap-2">
          <Button size="lg" variant="primary" className="flex-1" onClick={onConnect} loading={busy} disabled={e.info.players.length >= e.info.max}>
            <Gamepad2 className="h-4 w-4" /> {gameRunning ? tr("Connect") : tr("Play & connect")}
          </Button>
          <Button size="lg" variant="secondary" onClick={onFav} title={fav ? tr("Remove from favorites") : tr("Add to favorites")}>
            <Star className={cn("h-4 w-4", fav && "fill-amber-300 text-amber-300")} />
          </Button>
        </div>
      </div>
    </Panel>
  );
}

function ServersTab({
  servers,
  browsing,
  onRefresh,
  selected,
  onSelect,
  favs,
  onFav,
  onConnect,
  onDirect,
  busy,
  gameRunning,
}: {
  servers: ServerEntry[] | null;
  browsing: boolean;
  onRefresh: () => void;
  selected: string | null;
  onSelect: (a: string) => void;
  favs: Saved[];
  onFav: (e: ServerEntry) => void;
  onConnect: (e: ServerEntry) => void;
  onDirect: (addr: string) => void;
  busy: boolean;
  gameRunning: boolean;
}) {
  const [q, setQ] = useState("");
  const [hideEmpty, setHideEmpty] = useState(false);
  const [hideFull, setHideFull] = useState(false);
  const [direct, setDirect] = useStored("direct", "");
  const rows = useMemo(() => {
    const ql = q.trim().toLowerCase();
    return (servers ?? []).filter(
      (e) =>
        (!ql || e.info.name.toLowerCase().includes(ql) || e.info.desc.toLowerCase().includes(ql) || e.host.toLowerCase().includes(ql)) &&
        (!hideEmpty || e.info.players.length > 0) &&
        (!hideFull || e.info.players.length < e.info.max),
    );
  }, [servers, q, hideEmpty, hideFull]);
  const sel = rows.find((e) => e.address === selected) ?? rows[0] ?? null;
  const players = (servers ?? []).reduce((n, e) => n + e.info.players.length, 0);

  return (
    <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-[minmax(0,1fr)_minmax(340px,400px)]">
      <Panel>
        <div className="mb-4 flex flex-wrap items-center gap-3">
          <TextInput value={q} onChange={setQ} placeholder={tr("Search servers")} icon={<Search className="h-4 w-4" />} className="min-w-[200px] flex-1" />
          <label className="flex items-center gap-2 text-sm text-soft">
            <Switch label={tr("Hide empty")} checked={hideEmpty} onChange={setHideEmpty} /> {tr("Hide empty")}
          </label>
          <label className="flex items-center gap-2 text-sm text-soft">
            <Switch label={tr("Hide full")} checked={hideFull} onChange={setHideFull} /> {tr("Hide full")}
          </label>
          <Button size="icon" variant="secondary" onClick={onRefresh} title={tr("Refresh")}>
            <RefreshCw className={cn("h-4 w-4", browsing && "animate-spin")} />
          </Button>
        </div>
        <div className="mb-3 flex items-center gap-3 text-xs text-muted">
          <Badge tone="cyan">{tr("{0} servers", String(servers?.length ?? 0))}</Badge>
          <span>{tr("{0} players online", String(players))}</span>
          <span className="ml-auto">{tr("Double-click a server to join")}</span>
        </div>
        {servers === null ? (
          <Spinner label={tr("Looking for servers on your Tailscale network…")} />
        ) : rows.length === 0 ? (
          <div className="flex flex-col items-center gap-2 rounded-xl bg-white/[0.03] px-6 py-12 text-center ring-1 ring-white/[0.06]">
            <Server className="h-8 w-8 text-white/20" />
            <p className="text-[15px] font-medium text-strong">{servers.length ? tr("No server matches") : tr("No servers right now")}</p>
            <p className="max-w-[460px] text-sm text-muted">
              {tr("Start your own from the Host tab, or ask a friend to share their PC with you in Tailscale (Machines > ⋯ > Share) and start theirs.")}
            </p>
          </div>
        ) : (
          <ServerRows rows={rows} selected={sel?.address ?? null} onSelect={onSelect} favs={favs} onFav={onFav} onConnect={onConnect} />
        )}
        <div className="mt-5 flex flex-wrap items-center gap-3 border-t border-white/[0.06] pt-4">
          <span className="text-sm font-medium text-soft">{tr("Direct connect")}</span>
          <TextInput value={direct} onChange={setDirect} placeholder={tr("Tailscale machine name or 100.x address")} className="min-w-[240px] flex-1" mono onEnter={() => direct.trim() && onDirect(direct.trim())} />
          <Button variant="secondary" onClick={() => onDirect(direct.trim())} disabled={!direct.trim() || busy}>
            <Play className="h-4 w-4" /> {tr("Connect")}
          </Button>
        </div>
      </Panel>
      {sel ? (
        <ServerDetails e={sel} fav={favs.some((f) => f.address === sel.address)} onFav={() => onFav(sel)} onConnect={() => onConnect(sel)} busy={busy} gameRunning={gameRunning} />
      ) : (
        <Panel>
          <PanelTitle icon={<Users className="h-4 w-4" />} title={tr("Pick a server")} hint={tr("Its spawn point, who's on and the ping show here.")} />
        </Panel>
      )}
    </div>
  );
}

// --- Favorites / History ---

function SavedTab({ kind, list, onRemove, onConnect, busy, gameRunning }: { kind: "favorites" | "history"; list: Saved[]; onRemove: (a: string) => void; onConnect: (e: { address: string; name: string }) => void; busy: boolean; gameRunning: boolean }) {
  const [live, setLive] = useState<Record<string, ServerEntry | null>>({});
  const [loading, setLoading] = useState(false);
  const load = useCallback(async () => {
    setLoading(true);
    const out: Record<string, ServerEntry | null> = {};
    await Promise.all(
      list.map(async (s) => {
        try {
          out[s.address] = await api.mpQuery(s.address);
        } catch {
          out[s.address] = null;
        }
      }),
    );
    setLive(out);
    setLoading(false);
  }, [list]);
  useEffect(() => {
    void load();
  }, [load]);

  return (
    <Panel>
      <PanelTitle
        icon={kind === "favorites" ? <Star className="h-4 w-4" /> : <Clock className="h-4 w-4" />}
        title={kind === "favorites" ? tr("Favorite servers") : tr("Recently played")}
        hint={kind === "favorites" ? tr("Star a server in the list to keep it here.") : tr("The servers you joined, newest first.")}
        right={
          <Button size="icon" variant="secondary" onClick={() => void load()} title={tr("Refresh")}>
            <RefreshCw className={cn("h-4 w-4", loading && "animate-spin")} />
          </Button>
        }
      />
      {list.length === 0 ? (
        <p className="py-8 text-center text-sm text-muted">{kind === "favorites" ? tr("No favorites yet.") : tr("You haven't joined a server yet.")}</p>
      ) : (
        <ul className="flex flex-col gap-2">
          {list.map((s) => {
            const e = live[s.address];
            const online = !!e;
            return (
              <li key={s.address} className="flex items-center gap-4 rounded-xl bg-white/[0.04] px-4 py-3 ring-1 ring-inset ring-white/[0.06]">
                <span className={cn("h-2.5 w-2.5 shrink-0 rounded-full", online ? "bg-emerald-400" : loading && e === undefined ? "bg-white/20" : "bg-white/15")} />
                <div className="min-w-0 flex-1">
                  <div className="truncate font-semibold text-strong">{e?.info.name ?? s.name}</div>
                  <div className="text-xs text-muted">
                    {online ? `${e.info.players.length}/${e.info.max} ${tr("players")} · ${e.pingMs} ms` : tr("Offline")}
                    {kind === "history" && ` · ${new Date(s.at).toLocaleString()}`}
                  </div>
                </div>
                <Button size="sm" variant={online ? "primary" : "secondary"} disabled={!online || busy} onClick={() => onConnect({ address: s.address, name: e?.info.name ?? s.name })}>
                  <Gamepad2 className="h-4 w-4" /> {gameRunning ? tr("Connect") : tr("Play")}
                </Button>
                <Button size="sm" variant="ghost" onClick={() => onRemove(s.address)}>
                  {tr("Remove")}
                </Button>
              </li>
            );
          })}
        </ul>
      )}
    </Panel>
  );
}

// --- Host ---

type Place = [string, string, number, number, number];

function HostTab({
  st,
  ts,
  onTs,
  onStatus,
  onBrowse,
  onConnect,
  gameRunning,
}: {
  st: MpStatus | null;
  ts: TailscaleStatus | null;
  onTs: () => void;
  onStatus: () => void;
  onBrowse: () => void;
  onConnect: (e: { address: string; name: string }) => void;
  gameRunning: boolean;
}) {
  const toast = useApp((s) => s.toast);
  const [h, setH] = useState<HostSettings | null>(null);
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState(false);
  const [places, setPlaces] = useState<Place[]>([]);
  const [q, setQ] = useState("");

  useEffect(() => {
    void api.mpHostGet().then(setH).catch(() => setH({ name: "FurrVI server", desc: "", maxPlayers: 8, spawn: null, spawnLabel: "" }));
    void fetch("/assets/mp/locations.json")
      .then((r) => r.json())
      .then((d: Place[]) => setPlaces(d))
      .catch(() => setPlaces([]));
  }, []);

  const results = useMemo(() => {
    const ql = q.trim().toLowerCase();
    if (ql.length < 2) return [];
    return places.filter((p) => p[1].toLowerCase().includes(ql) || p[0].toLowerCase().includes(ql)).slice(0, 40);
  }, [q, places]);

  if (!st?.canHost) {
    return (
      <Panel>
        <PanelTitle icon={<Globe className="h-4 w-4" />} title={tr("Hosting isn't set up on this PC")} hint={tr("Hosting needs the FurrVI multiplayer server (FurrVI-mp). You can still join others from the Servers tab.")} />
      </Panel>
    );
  }
  if (!h) return <Spinner label={tr("Loading your server settings…")} />;

  const set = (p: Partial<HostSettings>) => {
    setH({ ...h, ...p });
    setDirty(true);
  };
  const running = st.processes > 0 && !st.bind.startsWith("127.");
  const myAddr = ts?.ip ? `${ts.ip}:7777` : null;

  const save = async () => {
    setBusy(true);
    try {
      setH(await api.mpHostSet(h));
      setDirty(false);
      toast({ kind: "ok", title: tr("Server settings saved"), body: running ? tr("The spawn point applies now; the name and slots when the server restarts.") : undefined });
    } catch (e) {
      toast({ kind: "error", title: tr("Couldn't save"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setBusy(false);
    }
  };
  const start = async () => {
    setBusy(true);
    try {
      await api.mpHostSet(h);
      setDirty(false);
      await api.mpStart(0, 0, 0, false, false, true);
      toast({ kind: "ok", title: tr("Your server is up"), body: tr("Friends on your tailnet see it in their server list.") });
    } catch (e) {
      toast({ kind: "error", title: tr("Couldn't start the server"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setBusy(false);
      onStatus();
      window.setTimeout(onBrowse, 800);
    }
  };
  const stop = async () => {
    setBusy(true);
    try {
      await api.mpStop();
    } finally {
      setBusy(false);
      onStatus();
      window.setTimeout(onBrowse, 500);
    }
  };


  const sp = h.spawn;
  const markers: MapMarker[] = [
    ...results.map((p) => ({
      x: p[2],
      y: p[3],
      tone: "poi" as const,
      label: `${p[1]} (${p[0]})`,
      onClick: () => set({ spawn: [p[2], p[3], p[4] + 0.5, 0], spawnLabel: p[1] }),
    })),
    ...(sp ? [{ x: sp[0], y: sp[1], tone: "spawn" as const, label: h.spawnLabel || tr("Spawn point") }] : []),
  ];

  return (
    <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-[minmax(320px,420px)_minmax(0,1fr)]">
      <div className="flex flex-col gap-[clamp(16px,1.8vh,24px)]">
        <Panel>
          <PanelTitle
            icon={<Server className="h-4 w-4" />}
            title={tr("Your server")}
            right={<Badge tone={running ? "ok" : "muted"}>{running ? tr("Online") : tr("Offline")}</Badge>}
          />
          <div className="flex flex-col gap-3">
            <div>
              <span className="mb-1.5 block text-xs font-medium text-soft">{tr("Server name")}</span>
              <TextInput value={h.name} onChange={(v) => set({ name: v })} maxLength={48} />
            </div>
            <div>
              <span className="mb-1.5 block text-xs font-medium text-soft">{tr("Description")}</span>
              <textarea
                value={h.desc}
                onChange={(e) => set({ desc: e.target.value })}
                maxLength={160}
                rows={3}
                placeholder={tr("What's going on here (optional)")}
                className="w-full resize-none rounded-2xl bg-white/[0.06] px-4 py-2.5 text-sm text-strong ring-1 ring-white/10 outline-none placeholder:text-muted focus:ring-brand/50"
              />
            </div>
            <Select
              label={tr("Player slots")}
              value={String(h.maxPlayers)}
              onChange={(v) => set({ maxPlayers: Number(v) })}
              options={["2", "4", "8", "16", "32"].map((v) => ({ value: v, label: v }))}
            />
          </div>
          <div className="mt-4 flex flex-wrap gap-2">
            {running ? (
              <>
                <Button variant="primary" onClick={() => void start()} loading={busy}>
                  <RefreshCw className="h-4 w-4" /> {tr("Restart")}
                </Button>
                <Button variant="danger" onClick={() => void stop()} disabled={busy}>
                  <Square className="h-4 w-4" /> {tr("Stop")}
                </Button>
                {myAddr && (
                  <Button variant="secondary" onClick={() => onConnect({ address: myAddr, name: h.name })}>
                    <Gamepad2 className="h-4 w-4" /> {gameRunning ? tr("Join") : tr("Play")}
                  </Button>
                )}
              </>
            ) : (
              <Button variant="primary" onClick={() => void start()} loading={busy} disabled={!ts?.connected || !st.serverBuilt}>
                <Play className="h-4 w-4" /> {tr("Start server")}
              </Button>
            )}
            <Button variant="secondary" onClick={() => void save()} disabled={!dirty || busy}>
              {tr("Save")}
            </Button>
          </div>
        </Panel>
        <TailscaleSetup ts={ts} onTs={onTs} />
      </div>
      <Panel className="overflow-hidden p-0">
        <div className="flex flex-wrap items-center gap-3 p-4">
          <MapPin className="h-4 w-4 text-brand" />
          <div className="min-w-0 flex-1">
            <div className="text-sm font-semibold text-strong">{tr("Spawn point")}</div>
            <div className="truncate text-xs text-muted">
              {sp ? `${h.spawnLabel || tr("Map point")} · ${sp[0].toFixed(0)}, ${sp[1].toFixed(0)}` : tr("Click the map or search a place. Players start here when they join.")}
            </div>
          </div>
          <TextInput value={q} onChange={setQ} placeholder={tr("Search places (airport, marina, bar…)")} icon={<Search className="h-4 w-4" />} className="w-[min(340px,100%)]" />
        </div>
        <div className="relative">
          <LeonidaMap
            markers={markers}
            focus={sp ? [sp[0], sp[1]] : null}
            focusSpan={9000}
            onPick={(x, y) => set({ spawn: [x, y, GROUND_Z, 0], spawnLabel: tr("Map point") })}
            className="h-[clamp(420px,62vh,780px)]"
          />
          {results.length > 0 && (
            <ul className="absolute left-3 top-3 max-h-[60%] w-[300px] overflow-auto rounded-xl bg-black/75 p-1.5 ring-1 ring-white/10 backdrop-blur">
              {results.map((p, i) => (
                <li key={i}>
                  <button
                    type="button"
                    onClick={() => {
                      set({ spawn: [p[2], p[3], p[4] + 0.5, 0], spawnLabel: p[1] });
                      setQ("");
                    }}
                    className="w-full cursor-pointer rounded-lg px-3 py-1.5 text-left hover:bg-white/10"
                  >
                    <div className="truncate text-sm text-strong">{p[1]}</div>
                    <div className="truncate text-[11px] text-muted">{p[0]}</div>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      </Panel>
    </div>
  );
}

// --- Profile ---

function ProfileTab({ profile, chars, onSaved }: { profile: MpProfile; chars: MpCharacter[]; onSaved: (p: MpProfile) => void }) {
  const toast = useApp((s) => s.toast);
  const [name, setName] = useState(profile.name);
  const [pick, setPick] = useState(profile.character);
  const [q, setQ] = useState("");
  const [filter, setFilter] = useState<"all" | "story" | "ready">("all");
  const [busy, setBusy] = useState(false);
  const grid = useRef<HTMLDivElement>(null);
  const chosen = chars.find((c) => c.slug === pick);
  const dirty = name !== profile.name || pick !== profile.character;
  const ready = chars.filter((c) => c.portrait).length;

  const shown = useMemo(() => {
    const ql = q.trim().toLowerCase();
    return chars.filter((c) => (!ql || c.name.toLowerCase().includes(ql)) && (filter === "all" || (filter === "story" ? c.story : c.portrait)));
  }, [chars, q, filter]);

  const save = async () => {
    setBusy(true);
    try {
      const p = await api.mpProfileSet({ name, character: pick, model: chosen?.model ?? "" });
      onSaved(p);
      setName(p.name);
      toast({ kind: "ok", title: tr("Profile saved"), body: tr("Used the next time you join a server.") });
    } catch (e) {
      toast({ kind: "error", title: tr("Couldn't save"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[1000px]:grid-cols-[minmax(280px,340px)_minmax(0,1fr)]">
      <Panel className="overflow-hidden p-0">
        <Portrait model={chosen?.model ?? ""} name={chosen?.name ?? name ?? "?"} className="aspect-[4/5] w-full" eager />
        <div className="p-5">
          <div className="text-[11px] font-semibold uppercase tracking-[0.14em] text-muted">{chosen?.story ? tr("Story character") : chosen ? tr("Character") : tr("Your own character")}</div>
          <div className="mb-4 text-xl font-semibold tracking-tight text-strong">{chosen?.name ?? tr("Whoever you're playing")}</div>
          <span className="mb-1.5 block text-xs font-medium text-soft">{tr("Player name")}</span>
          <TextInput value={name} onChange={setName} maxLength={15} placeholder={tr("Up to 15 letters or digits")} />
          <p className="mt-1.5 text-xs text-muted">{tr("Others see this above you and in the server list.")}</p>
          <div className="mt-4 flex gap-2">
            <Button variant="primary" className="flex-1" onClick={() => void save()} loading={busy} disabled={!dirty}>
              {tr("Save profile")}
            </Button>
            {pick && (
              <Button variant="ghost" onClick={() => setPick("")} title={tr("Keep the character you play")}>
                {tr("Clear")}
              </Button>
            )}
          </div>
        </div>
      </Panel>
      <Panel>
        <div className="mb-4 flex flex-wrap items-center gap-3">
          <TextInput value={q} onChange={setQ} placeholder={tr("Search {0} characters", String(chars.length))} icon={<Search className="h-4 w-4" />} className="min-w-[200px] flex-1" />
          <div className="flex gap-1 rounded-full bg-white/[0.05] p-1 ring-1 ring-inset ring-white/10">
            {(
              [
                ["all", tr("All")],
                ["story", tr("Story")],
                ["ready", tr("With preview ({0})", String(ready))],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => setFilter(id)}
                className={cn("h-8 cursor-pointer rounded-full px-3.5 text-[13px] font-medium", filter === id ? "bg-white text-ink" : "text-soft hover:text-strong")}
              >
                {label}
              </button>
            ))}
          </div>
        </div>
        {ready < chars.length && (
          <p className="mb-3 text-xs text-muted">{tr("Previews are rendered from the game's own models; {0} of {1} are ready, the rest appear as they finish.", String(ready), String(chars.length))}</p>
        )}
        <div ref={grid} className="grid max-h-[clamp(420px,62vh,820px)] grid-cols-[repeat(auto-fill,minmax(118px,1fr))] gap-3 overflow-auto pr-1">
          {shown.map((c) => (
            <button
              key={c.slug}
              type="button"
              onClick={() => setPick(c.slug)}
              className={cn(
                "group cursor-pointer overflow-hidden rounded-xl text-left ring-1 transition",
                pick === c.slug ? "ring-2 ring-white" : "ring-white/[0.08] hover:ring-white/30",
              )}
            >
              <Portrait model={c.model} name={c.name} className="aspect-[4/5] w-full transition-transform group-hover:scale-[1.03]" />
              <div className="flex items-center gap-1.5 bg-black/40 px-2.5 py-2">
                <span className="truncate text-[13px] font-medium text-strong">{c.name}</span>
                {c.story && <Star className="h-3 w-3 shrink-0 fill-amber-300 text-amber-300" />}
              </div>
            </button>
          ))}
        </div>
      </Panel>
    </div>
  );
}

// --- Dev: the local test server and bots (this PC only) ---

function LogBox({ lines, empty }: { lines: string[]; empty: string }) {
  return lines.length === 0 ? (
    <p className="text-sm text-muted">{empty}</p>
  ) : (
    <pre className="max-h-[240px] overflow-auto whitespace-pre-wrap break-all rounded-xl bg-black/30 p-3 font-mono text-[11.5px] leading-[1.55] text-white/75 ring-1 ring-white/[0.06]">{lines.join("\n")}</pre>
  );
}

function DevTab({ st, onStatus, onBrowse }: { st: MpStatus; onStatus: () => void; onBrowse: () => void }) {
  const toast = useApp((s) => s.toast);
  const [bots, setBots] = useStored("bots", "2");
  const [follow, setFollow] = useStored("follow", "on");
  const [botMode, setBotMode] = useStored("botMode", "idle");
  const [loss, setLoss] = useStored("loss", "0");
  const [jitter, setJitter] = useStored("jitter", "0");
  const [busy, setBusy] = useState(false);
  const localRunning = st.processes > 0 && st.bind.startsWith("127.");
  const start = async () => {
    setBusy(true);
    try {
      await api.mpStart(Number(bots), Number(loss), Number(jitter), follow === "on", botMode === "idle", false);
      toast({ kind: "ok", title: tr("Test server started"), body: tr("It shows as 'This PC (test)' in the server list.") });
    } catch (e) {
      toast({ kind: "error", title: tr("Couldn't start the test server"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setBusy(false);
      onStatus();
      window.setTimeout(onBrowse, 800);
    }
  };
  return (
    <div className="grid items-start gap-[clamp(16px,1.8vh,24px)] @min-[900px]:grid-cols-2">
      <Panel>
        <PanelTitle
          icon={<Wrench className="h-4 w-4" />}
          title={tr("Test server on this PC")}
          hint={tr("127.0.0.1 only, with replay bots. Stops your Tailscale server while it runs.")}
          right={<Badge tone={localRunning ? "ok" : "muted"}>{localRunning ? tr("Running") : tr("Stopped")}</Badge>}
        />
        <div className="grid grid-cols-3 gap-3">
          <Select label={tr("Bots")} value={bots} onChange={setBots} options={["0", "1", "2", "3", "4"].map((v) => ({ value: v, label: v === "0" ? tr("None") : v }))} />
          <Select label={tr("Bots do")} value={botMode} onChange={setBotMode} options={[{ value: "idle", label: tr("Stand still") }, { value: "replay", label: tr("Replay clip") }]} />
          <Select label={tr("Follow bot")} value={follow} onChange={setFollow} options={[{ value: "on", label: tr("On") }, { value: "off", label: tr("Off") }]} />
          <Select label={tr("Packet loss")} value={loss} onChange={setLoss} options={["0", "2", "5", "10"].map((v) => ({ value: v, label: `${v}%` }))} />
          <Select label={tr("Jitter")} value={jitter} onChange={setJitter} options={["0", "30", "60", "120"].map((v) => ({ value: v, label: v === "0" ? tr("None") : `${v} ms` }))} />
        </div>
        <div className="mt-4 flex flex-wrap gap-2">
          <Button variant="primary" onClick={() => void start()} loading={busy} disabled={!st.serverBuilt}>
            <Play className="h-4 w-4" /> {localRunning ? tr("Restart") : tr("Start")}
          </Button>
          <Button variant="danger" onClick={() => void api.mpStop().then(onStatus)} disabled={busy || st.processes === 0}>
            <Square className="h-4 w-4" /> {tr("Stop")}
          </Button>
          <Button variant="ghost" onClick={() => void api.mpOpenLogs()}>
            <FolderOpen className="h-4 w-4" /> {tr("Logs folder")}
          </Button>
        </div>
        {!st.recording && <p className="mt-3 text-xs text-warn">{tr("No bot clip yet: record one in game (F4 > Developer > Record bot clip).")}</p>}
      </Panel>
      <Panel>
        <SectionLabel>{tr("Game")}</SectionLabel>
        <LogBox lines={st.gameLog} empty={tr("No multiplayer activity from the game yet.")} />
        <SectionLabel className="mt-4">{tr("Server")}</SectionLabel>
        <LogBox lines={[...st.serverLog, ...st.botLog]} empty={tr("No server log yet.")} />
      </Panel>
    </div>
  );
}
