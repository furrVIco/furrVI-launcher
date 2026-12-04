// Tailscale, set up from the launcher: install, sign in / switch on, allow hosting through the firewall, and invite a
// friend. Each step has one button; the page polls Tailscale, so the ticks appear by themselves. Only this PC's own
// 100.x address and MagicDNS name are ever shown (never a public IP).
import { useState, type ReactNode } from "react";
import { Check, Copy, Download, ExternalLink, LogIn, Network, Share2, Shield, AppWindow } from "lucide-react";
import { api, openExternalUrl, type TailscaleStatus } from "@/services/api";
import { useApp } from "@/stores/app";
import { Badge, Panel, PanelTitle } from "@/components/ui/primitives";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/cn";
import { tr } from "@/lib/i18n";

const DOWNLOAD = "https://tailscale.com/download/windows";
const MACHINES = "https://login.tailscale.com/admin/machines";

function Step({ n, done, title, desc, children }: { n: number; done: boolean; title: string; desc: ReactNode; children?: ReactNode }) {
  return (
    <div className="flex items-start gap-3 py-3">
      <div
        className={cn(
          "mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-xs font-semibold ring-1",
          done ? "bg-ok/15 text-ok ring-ok/30" : "bg-white/[0.06] text-soft ring-white/15",
        )}
      >
        {done ? <Check className="h-4 w-4" /> : n}
      </div>
      <div className="min-w-0 flex-1">
        <div className={cn("text-sm font-semibold", done ? "text-soft" : "text-strong")}>{title}</div>
        <div className="mt-0.5 text-xs leading-relaxed text-muted">{desc}</div>
        {children && <div className="mt-2 flex flex-wrap gap-2">{children}</div>}
      </div>
    </div>
  );
}

const STATE_TEXT: Record<string, string> = {
  NeedsLogin: "Not signed in",
  Stopped: "Switched off",
  NeedsMachineAuth: "Waiting for approval",
  Starting: "Starting…",
  NoState: "Starting…",
  NoService: "Service not running",
};

export function TailscaleSetup({ ts, onTs, className }: { ts: TailscaleStatus | null; onTs: () => void; className?: string }) {
  const toast = useApp((s) => s.toast);
  const [busy, setBusy] = useState<string | null>(null);
  const installed = !!ts?.installed;
  const connected = !!ts?.connected;
  const done = [installed, connected, !!ts?.firewall].filter(Boolean).length;

  const run = async (key: string, f: () => Promise<void>) => {
    setBusy(key);
    try {
      await f();
    } catch (e) {
      toast({ kind: "error", title: tr("Tailscale"), body: String(e instanceof Error ? e.message : e) });
    } finally {
      setBusy(null);
      onTs();
      window.setTimeout(onTs, 2500);
    }
  };

  const connect = () =>
    run("connect", async () => {
      const r = await api.mpTailscaleConnect();
      if (r.url) await openExternalUrl(r.url);
      toast({ kind: r.url ? "info" : "ok", title: tr("Tailscale"), body: tr(r.message) });
    });

  const invite = () => {
    const name = ts?.dnsName ?? "";
    const text = [
      tr("Join my FurrVI server:"),
      tr("1. Install Tailscale ({0}) and sign in with any account.", DOWNLOAD),
      tr("2. Open the share link I send you and accept it."),
      tr("3. In the FurrVI launcher, open Multiplayer: my server shows up under Servers."),
      name ? tr("   (Or type {0} into Direct connect.)", name) : "",
    ]
      .filter(Boolean)
      .join("\n");
    void navigator.clipboard?.writeText(text);
    toast({ kind: "ok", title: tr("Invite copied"), body: tr("Paste it to your friend, then send them the share link from step 4.") });
  };

  return (
    <Panel className={className}>
      <PanelTitle
        icon={<Network className="h-4 w-4" />}
        title={tr("Tailscale setup")}
        hint={tr("Your private network with friends. Nobody else can reach your server, and your real IP stays hidden.")}
        right={<Badge tone={done === 3 ? "ok" : "warn"}>{tr("{0} of 3", String(done))}</Badge>}
      />
      <div className="divide-y divide-white/[0.06]">
        <Step n={1} done={installed} title={tr("Install Tailscale")} desc={installed ? tr("Installed.") : tr("Free. Takes a minute; this page notices when it's done.")}>
          {!installed && (
            <Button size="sm" variant="primary" onClick={() => void openExternalUrl(DOWNLOAD)}>
              <Download className="h-4 w-4" /> {tr("Download Tailscale")}
            </Button>
          )}
        </Step>
        <Step
          n={2}
          done={connected}
          title={tr("Sign in and connect")}
          desc={
            connected ? (
              <>
                {tr("Connected as")} <span className="font-mono text-soft">{ts?.dnsName?.split(".")[0] ?? ts?.ip}</span>
                {" · "}
                {ts?.peersOnline === 1 ? tr("1 other machine online") : tr("{0} other machines online", String(ts?.peersOnline ?? 0))}
              </>
            ) : installed ? (
              tr(STATE_TEXT[ts?.state ?? ""] ?? "Not connected") + " · " + tr("One click signs you in (opens your browser) or switches Tailscale back on.")
            ) : (
              tr("After installing.")
            )
          }
        >
          {installed && !connected && (
            <Button size="sm" variant="primary" loading={busy === "connect"} onClick={() => void connect()}>
              <LogIn className="h-4 w-4" /> {tr("Connect")}
            </Button>
          )}
          {installed && (
            <Button size="sm" variant="ghost" onClick={() => void run("open", () => api.mpTailscaleOpen())}>
              <AppWindow className="h-4 w-4" /> {tr("Open Tailscale")}
            </Button>
          )}
        </Step>
        <Step
          n={3}
          done={!!ts?.firewall}
          title={tr("Let friends reach your server")}
          desc={ts?.firewall ? tr("Windows Firewall lets UDP 7777 in from your Tailscale network only.") : tr("Only needed to host. Opens UDP 7777 to Tailscale addresses only (Windows asks for admin).")}
        >
          {installed && (
            <Button size="sm" variant={ts?.firewall ? "ghost" : "secondary"} loading={busy === "fw"} onClick={() => void run("fw", async () => void (await api.mpFirewall(!ts?.firewall)))}>
              <Shield className="h-4 w-4" /> {ts?.firewall ? tr("Remove rule") : tr("Allow")}
            </Button>
          )}
        </Step>
        <Step
          n={4}
          done={false}
          title={tr("Invite a friend")}
          desc={tr("Share this PC with them in Tailscale (Machines > ⋯ next to this PC > Share…), then send them the link it gives you. They don't need to share anything back to join you.")}
        >
          <Button size="sm" variant="secondary" disabled={!connected} onClick={() => void openExternalUrl(MACHINES)}>
            <Share2 className="h-4 w-4" /> {tr("Share this PC")} <ExternalLink className="h-3.5 w-3.5 opacity-60" />
          </Button>
          <Button size="sm" variant="ghost" disabled={!connected} onClick={invite}>
            <Copy className="h-4 w-4" /> {tr("Copy invite")}
          </Button>
        </Step>
      </div>
      {ts?.warp && <p className="mt-2 text-xs text-warn">{tr("Cloudflare WARP is on: if friends can't connect, turn it off while playing.")}</p>}
    </Panel>
  );
}
