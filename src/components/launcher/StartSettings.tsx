import { CloudSun, Clock, ShieldCheck, ShieldOff, Timer, Wand2 } from "lucide-react";
import type { StartCommands } from "@/types/api";
import { useApp } from "@/stores/app";
import { PanelTitle } from "@/components/ui/primitives";
import { Select, Slider, Switch } from "@/components/ui/controls";
import { SettingRow } from "@/components/settings/SettingRow";

import { tr } from "@/lib/i18n";
const HOURS = [{ value: "keep", label: "Leave as saved" }, ...Array.from({ length: 24 }, (_, h) => ({ value: String(h), label: `${String(h).padStart(2, "0")}:00` }))];

/** Trainer features the launcher queues for the start of every game (via shvi\trainer_cmd.txt). */
export function StartSettings() {
  const s = useApp((st) => st.config!.trainer.onStart);
  const menuOn = useApp((st) => st.config!.trainer.enabled);
  const update = useApp((st) => st.update);
  const set = <K extends keyof StartCommands>(k: K, v: StartCommands[K]) => update((c) => void (c.trainer.onStart[k] = v));
  const off = !menuOn || !s.enabled;
  return (
    <>
      <PanelTitle
        icon={<Wand2 className="h-4 w-4" />}
        title={tr("When the game starts")}
        hint={tr("The trainer turns these on by itself · not tested in a game yet")}
        right={<Switch label={tr("Apply at game start")} checked={s.enabled} disabled={!menuOn} onChange={(v) => set("enabled", v)} />}
      />
      <p className="mb-2 text-xs leading-relaxed text-muted">
        {menuOn
          ? tr("FurrVI hands these to the trainer when you press Play. They run once, after the delay below, so the story has loaded. They change this session only: nothing is written into your saves.")
          : tr("Turn the mod menu on to use these: they run through the trainer.")}
      </p>
      <SettingRow
        icon={<Timer />}
        title={tr("Delay")}
        description={tr("Seconds after the trainer starts (it starts with the game, before the loading screens end).")}
        control={
          <div className="w-[230px]">
            <Slider label={tr("Delay")} min={10} max={300} step={5} value={s.delaySecs} disabled={off} format={(v) => `${v} s`} onChange={(v) => set("delaySecs", v)} />
          </div>
        }
      />
      <SettingRow icon={<ShieldCheck />} title={tr("God mode")} description={tr("player.god on")} control={<Switch label={tr("God mode")} checked={s.god} disabled={off} onChange={(v) => set("god", v)} />} />
      <SettingRow
        icon={<ShieldOff />}
        title={tr("Never wanted")}
        description={tr("player.neverwanted on. Not fully verified yet: police may still react in some chases.")}
        control={<Switch label={tr("Never wanted")} checked={s.neverWanted} disabled={off} onChange={(v) => set("neverWanted", v)} />}
      />
      <SettingRow icon={<CloudSun />} title={tr("Clear weather")} description="weather.clear" control={<Switch label={tr("Clear weather")} checked={s.clearWeather} disabled={off} onChange={(v) => set("clearWeather", v)} />} />
      <SettingRow
        icon={<Clock />}
        title={tr("Time of day")}
        description="time.hour"
        control={<Select label={tr("Time of day")} value={s.hour == null ? "keep" : String(s.hour)} disabled={off} options={HOURS} onChange={(v) => set("hour", v === "keep" ? null : Number(v))} />}
      />
    </>
  );
}
