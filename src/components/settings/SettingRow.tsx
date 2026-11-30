import type { ReactNode } from "react";
import { AlertTriangle } from "lucide-react";
import type { ApplyStatus, SettingApplication } from "@/types/api";
import { Badge } from "@/components/ui/primitives";
import { Tip } from "@/components/ui/controls";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
const STATUS: Record<ApplyStatus, { label: string; tone: "ok" | "warn" | "muted" | "brand" | "cyan" | "bad" }> = {
  applied: { label: "Applied at launch", tone: "ok" },
  fixed: { label: "Set by launcher", tone: "muted" },
  "no-effect": { label: "No effect on this build", tone: "warn" },
  unsupported: { label: "Not supported", tone: "muted" },
  driver: { label: "NVIDIA driver", tone: "brand" },
};

/** Shows what the tier launcher really does with a setting, from the backend's launch plan. */
export function ApplyBadge({ app }: { app?: SettingApplication }) {
  if (!app) return null;
  const s = STATUS[app.status];
  if (app.status === "applied") {
    return !app.matches ? (
      <Tip content={<div className="space-y-1"><div>{tr(app.note)}</div><div className="text-warn">{tr("Game gets:")}{" "}<span className="font-mono">{tr(app.effective)}</span></div></div>}>
        <span className="inline-flex cursor-help items-center"><AlertTriangle className="h-3.5 w-3.5 text-warn" aria-label={tr("Your choice differs from what the game gets")} /></span>
      </Tip>
    ) : null;
  }
  return (
    <Tip
      content={
        <div className="space-y-1">
          <div>{tr(app.note)}</div>
          {app.via && <div className="font-mono text-2xs text-muted">{tr("via {0}", tr(app.via))}</div>}
          {!app.matches && (
            <div className="text-warn">{tr("Game gets:")}{" "}<span className="font-mono">{tr(app.effective)}</span>
            </div>
          )}
        </div>
      }
    >
      <span className="inline-flex cursor-help items-center gap-1">
        <Badge tone={s.tone}>{tr(s.label)}</Badge>
        {!app.matches && <AlertTriangle className="h-3.5 w-3.5 text-warn" aria-label={tr("Your choice differs from what the game gets")} />}
      </span>
    </Tip>
  );
}

export function SettingRow({
  title,
  description,
  tip,
  tags,
  control,
  app,
  disabled,
  icon,
  children,
}: {
  title: string;
  description?: ReactNode;
  tip?: ReactNode;
  tags?: ReactNode;
  control: ReactNode;
  app?: SettingApplication;
  disabled?: boolean;
  icon?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className={cn("-mx-3 rounded-2xl px-3 py-[clamp(12px,1.6vh,18px)] transition-colors hover:bg-white/[0.04]", disabled && "opacity-70")}>
      <div className="flex items-center justify-between gap-6">
        <div className="flex min-w-0 items-start gap-3">
          {icon && <span className="mt-[0.2em] shrink-0 text-white/50 [&>svg]:h-[clamp(15px,1.6vh,18px)] [&>svg]:w-[clamp(15px,1.6vh,18px)]">{tr(icon)}</span>}
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-[clamp(14px,1.5vh,16px)] font-medium tracking-[-0.01em] text-strong">{tr(title)}</span>
              {tip && <Tip content={tr(tip)} />}
              {tr(tags)}
              <ApplyBadge app={app} />
            </div>
            {description && <p className="mt-1 text-[clamp(12px,1.25vh,13.5px)] leading-relaxed text-muted">{tr(description)}</p>}
          </div>
        </div>
        <div className="shrink-0">{tr(control)}</div>
      </div>
      {tr(children)}
    </div>
  );
}
