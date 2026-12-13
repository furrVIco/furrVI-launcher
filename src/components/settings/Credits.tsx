import { Heart } from "lucide-react";
import { SectionLabel } from "@/components/ui/primitives";

import { tr } from "@/lib/i18n";
/** who made FurrVI, and what each made */
const CREATORS = [{ name: "Hugo" }, { name: "Java" }];

const BUILDS: { title: string; repos: { repo: string; note: string }[] }[] = [
  {
    title: "Core",
    repos: [
      { repo: "Marvisak/VIctory", note: "VIctory, the Xbox Series runtime both builds are based on" },
      { repo: "viper-community/viper", note: "VIper, the .viper patcher that links the trainer in" },
      { repo: "modpapi/scripthook-vi", note: "ScriptHookVI, the scripting core the trainer runs on" },
      { repo: "xcl-dev/xcl", note: "xcl, the game package tooling" },
    ],
  },
  {
    title: "MID build",
    repos: [
      { repo: "codec-d/cool_fox", note: "cool_fox, the Strong3 frozen recipe MID plays" },
      { repo: "fxceless/victory-fork", note: "victory-fork, fixes and the Series S upscaler path" },
      { repo: "avatarmanz/VIctory-7900XTX", note: "reflection and ambient patches" },
      { repo: "DexNom/VIctory", note: "fork patches" },
      { repo: "Belobug/VIctory-Belobug-AMD", note: "AMD fork patches" },
      { repo: "realblastex/flamingo", note: "flamingo, performance work" },
      { repo: "readmet3xt-lab/foxhound", note: "foxhound" },
      { repo: "Spexivus/victory-fork", note: "fork patches" },
      { repo: "uiliannn/VItoriaBr", note: "VItoriaBr" },
    ],
  },
  {
    title: "HIGH build",
    repos: [
      { repo: "trustno1-coder/VIctory-NVIDIA", note: "VIctory-NVIDIA, the DLSS host HIGH plays" },
      { repo: "NVIDIA-RTX/Streamline", note: "NVIDIA Streamline (DLSS)" },
    ],
  },
  {
    title: "References",
    repos: [
      { repo: "ZigZagBoi1/ScarlettPort", note: "ScarlettPort" },
      { repo: "ProjectLeonida/Leonida", note: "Leonida" },
      { repo: "Geckomacabre/vx-layer", note: "vx-layer" },
      { repo: "4lwayz/portwatch-vi", note: "portwatch-vi" },
      { repo: "ZiZc3/VI-Patch", note: "VI-Patch" },
      { repo: "NotHGM/save-garage", note: "save-garage" },
      { repo: "R0Y00/Xbox2Windows", note: "Xbox2Windows" },
    ],
  },
];

const DONATORS = ["dascooleschaf", "eightyhd", "saiti1917", "hulkspacca2011", "vxndr", "egkcoupe"];

export function Credits() {
  return (
    <div className="space-y-6 py-1">
      <div className="glass-tile rounded-2xl p-4">
        <p className="label-micro">{tr("Created by")}</p>
        <p className="mt-1 text-[clamp(24px,2.8vh,32px)] font-semibold tracking-[-0.025em] text-white">
          {CREATORS.map((c) => c.name).join(" & ")}
        </p>
      </div>

      {BUILDS.map((b) => (
        <section key={b.title}>
          <SectionLabel>{tr(b.title)}</SectionLabel>
          <ul className="grid grid-cols-2 gap-2">
            {b.repos.map((r) => (
              <li key={r.repo} className="glass-tile rounded-2xl px-3.5 py-[clamp(8px,1.1vh,12px)]">
                <div className="selectable font-mono text-[clamp(12px,1.25vh,13.5px)] text-strong">{tr("github.com/{0}", tr(r.repo))}</div>
                <div className="mt-0.5 text-[clamp(11px,1.15vh,12.5px)] text-muted">{tr(r.note)}</div>
              </li>
            ))}
          </ul>
        </section>
      ))}

      <section>
        <SectionLabel>{tr("Donators")}</SectionLabel>
        <div className="flex flex-wrap gap-2">
          {DONATORS.map((d) => (
            <span key={d} className="inline-flex items-center gap-1.5 rounded-full bg-white/[0.07] px-3 py-1.5 text-sm font-medium text-strong ring-1 ring-inset ring-white/[0.12]">
              <Heart className="h-3.5 w-3.5 fill-current text-white/60" /> {tr(d)}
            </span>
          ))}
        </div>
        <p className="mt-2 text-[clamp(12px,1.25vh,13.5px)] text-muted">{tr("Thank you for supporting FurrVI.")}</p>
      </section>
    </div>
  );
}
