import { useEffect, useState } from "react";
import { MessagesSquare } from "lucide-react";
import type { ChatBridgeStatus, ChatPlatformStatus } from "@/types/api";
import { api } from "@/services/api";
import { useApp } from "@/stores/app";
import { usePolling } from "@/hooks";
import { Badge, PanelTitle } from "@/components/ui/primitives";
import { Select, Switch } from "@/components/ui/controls";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
const TONE: Record<string, "ok" | "warn" | "bad" | undefined> = { live: "ok", connecting: "warn", waiting: undefined, error: "bad", off: undefined };
const LABEL: Record<string, string> = { live: "Reading chat", connecting: "Connecting", waiting: "Waits for the game", error: "Problem", off: "Off" };

function Status({ name, s }: { name: string; s: ChatPlatformStatus | undefined }) {
  if (!s) return null;
  return (
    <div className="flex items-start justify-between gap-3 text-xs">
      <div className="min-w-0">
        <span className="font-medium text-strong">{tr(name)}</span>
        <span className="ml-2 text-muted">{tr(s.detail)}</span>
      </div>
      <div className="flex shrink-0 items-center gap-2">
        {s.forwarded > 0 && <span className="tabular-nums text-2xs text-muted">{tr("{0} sent", tr(s.forwarded))}</span>}
        <Badge tone={TONE[s.state]}>{LABEL[s.state] ?? s.state}</Badge>
      </div>
    </div>
  );
}

/**
 * Chat voting for the chaos mod. Twitch the trainer reads itself (the channel goes into the package's viper.toml,
 * no login); Kick and Rumble FurrVI reads while the game runs and hands to the mod. Rumble's public chat needs no
 * login either; Kick now refuses the anonymous key, so it needs a signed-in connection FurrVI doesn't have yet.
 */
export function ChaosChat() {
  const bridge = useApp((s) => s.config!.chatBridge);
  const update = useApp((s) => s.update);
  const toast = useApp((s) => s.toast);
  const [status, setStatus] = useState<ChatBridgeStatus | null>(null);
  // the Twitch channel as saved in viper.toml, and the field (saved on Enter or when the field is left)
  const [twitch, setTwitch] = useState<string | null>(null);
  const [twitchDraft, setTwitchDraft] = useState("");
  // how far the stream runs behind the game: each vote stays open that much longer
  const [delay, setDelay] = useState(0);
  useEffect(() => {
    api.voteDelayGet().then(setDelay).catch(() => undefined);
  }, []);
  const saveDelay = async (secs: number) => {
    try {
      const s = await api.voteDelaySet(secs);
      setDelay(s);
      toast({ kind: "ok", title: s ? tr("Votes wait {0} s for the stream", s) : tr("No stream delay"), body: tr("Takes effect the next time the game starts.") });
    } catch (e) {
      toast({ kind: "error", title: tr("Stream delay not saved"), body: String(e instanceof Error ? e.message : e) });
    }
  };
  // The channel the trainer reads (viper.toml). A channel set there before the launcher kept one is adopted.
  useEffect(() => {
    api
      .twitchChannelGet()
      .then((c) => {
        setTwitch(c);
        const kept = useApp.getState().config?.chatBridge.twitchChannel ?? "";
        if (c && !kept) update((x) => void ((x.chatBridge.twitchChannel = c), (x.chatBridge.twitchOn = true)));
        setTwitchDraft(kept || c || "");
      })
      .catch(() => undefined);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  // writes the channel for the trainer when Twitch is on, takes it out when it's off
  const applyTwitch = async (on: boolean, channel: string, quiet = false) => {
    try {
      const c = await api.twitchChannelSet(on ? channel : "");
      setTwitch(c);
      if (on) {
        setTwitchDraft(c ?? "");
        update((x) => void (x.chatBridge.twitchChannel = c ?? ""));
      }
      if (!quiet)
        toast({
          kind: "ok",
          title: on ? (c ? tr("Twitch channel set to {0}", c) : tr("Twitch channel removed")) : tr("Twitch voting off"),
          body: tr("Takes effect the next time the game starts."),
        });
    } catch (e) {
      toast({ kind: "error", title: tr("Twitch channel not saved"), body: String(e instanceof Error ? e.message : e) });
      setTwitchDraft(bridge.twitchChannel ?? "");
    }
  };
  const saveTwitch = async () => {
    const draft = twitchDraft.trim();
    if (draft === (bridge.twitchChannel ?? "")) return;
    if (!bridge.twitchOn) {
      update((x) => void (x.chatBridge.twitchChannel = draft));
      return;
    }
    await applyTwitch(true, draft);
  };
  const toggleTwitch = (on: boolean) => {
    update((x) => void (x.chatBridge.twitchOn = on));
    void applyTwitch(on, bridge.twitchChannel || twitchDraft.trim());
  };
  usePolling(
    async () => {
      try {
        setStatus(await api.chatBridgeStatus());
      } catch {
        /* preview */
      }
    },
    2000,
  );
  const twitchOn = bridge.twitchOn ?? true;
  const rumbleOn = bridge.rumbleOn ?? true;
  return (
    <>
      <PanelTitle icon={<MessagesSquare className="h-4 w-4" />} title={tr("Chaos chat")} hint={tr("Twitch and Rumble votes")} />
      <p className="mb-4 text-xs leading-relaxed text-muted">
        {tr("Viewers vote on the next chaos effect by typing 1, 2 or 3. No login is needed for Twitch or Rumble: only your channel. In game, turn on Chaos mode and Chat voting in the trainer's Chaos menu.")}
      </p>
      <div className="grid grid-cols-2 gap-x-8 gap-y-4">
        <div>
          <div className="mb-2 flex items-center gap-2.5">
            <Switch label={tr("Twitch voting")} checked={twitchOn} onChange={toggleTwitch} />
            <span className="text-xs font-medium text-soft">{tr("Twitch channel")}</span>
          </div>
          <input
            value={twitchDraft}
            onChange={(e) => setTwitchDraft(e.target.value)}
            onBlur={() => void saveTwitch()}
            onKeyDown={(e) => e.key === "Enter" && (e.currentTarget as HTMLInputElement).blur()}
            placeholder={tr("channel name")}
            spellCheck={false}
            className={cn(
              "h-10 w-full rounded-full bg-white/[0.06] px-4 font-mono text-sm text-strong ring-1 ring-white/10 outline-none transition-opacity placeholder:text-muted focus:ring-brand/50",
              !twitchOn && "opacity-50",
            )}
          />
          <span className="mt-1 block text-2xs text-muted">{tr("As in twitch.tv/<name>. The trainer reads it itself.")}</span>
        </div>
        <div>
          <div className="mb-2 flex items-center gap-2.5">
            <Switch label={tr("Rumble voting")} checked={rumbleOn} onChange={(v) => update((c) => void (c.chatBridge.rumbleOn = v))} />
            <span className="text-xs font-medium text-soft">{tr("Rumble live stream")}</span>
          </div>
          <input
            value={bridge.rumble}
            onChange={(e) => update((c) => void (c.chatBridge.rumble = e.target.value))}
            placeholder="https://rumble.com/v…html or chat id"
            spellCheck={false}
            className={cn(
              "h-10 w-full rounded-full bg-white/[0.06] px-4 font-mono text-sm text-strong ring-1 ring-white/10 outline-none transition-opacity placeholder:text-muted focus:ring-brand/50",
              !rumbleOn && "opacity-50",
            )}
          />
          <span className="mt-1 block text-2xs text-muted">{tr("The live video's URL, its chat popup URL or the chat id.")}</span>
        </div>
      </div>
      <div className="mt-4 flex items-center justify-between gap-4">
        <div className="min-w-0">
          <div className="text-xs font-medium text-soft">{tr("Stream delay")}</div>
          <div className="text-2xs text-muted">{tr("Your viewers watch a few seconds behind the game. Each vote stays open this much longer, so late votes still count.")}</div>
        </div>
        <Select
          label={tr("Stream delay")}
          className="min-w-[120px]"
          value={String(delay)}
          onChange={(v) => void saveDelay(Number(v))}
          options={[0, 2, 4, 6, 8, 10, 15, 20, 30].map((n) => ({ value: String(n), label: n ? tr("{0} s", n) : tr("None") }))}
        />
      </div>
      <div className="mt-4 space-y-2 glass-tile rounded-2xl p-3">
        <div className="flex items-start justify-between gap-3 text-xs">
          <div className="min-w-0">
            <span className="font-medium text-strong">Twitch</span>
            <span className="ml-2 text-muted">{twitch ? tr("#{0}, read by the trainer in game", twitch) : twitchOn ? tr("No channel set") : tr("Switched off")}</span>
          </div>
          <Badge tone={twitch ? "ok" : undefined}>{twitch ? tr("Set") : tr("Off")}</Badge>
        </div>
                {rumbleOn ? <Status name="Rumble" s={status?.rumble} /> : null}
        <div className="truncate pt-1 font-mono text-2xs text-muted" title={status?.file ?? undefined}>
          {!status
            ? tr("Reading status…")
            : status.file
              ? `${status.file}${status.buffered ? ` · ${status.buffered} waiting for the mod` : ""}`
              : tr("The package has no shvi folder, so there is nowhere to hand messages over.")}
        </div>
      </div>
    </>
  );
}
