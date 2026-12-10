// Toasts on Liquid Glass UI's GlassToaster (components/liquid-glass, kept as copied). The app store stays the
// one place that raises a toast (useApp().toast); this hands each new one to the glass stack.
import { useEffect, useRef } from "react";
import { GlassToaster, toast } from "@/components/liquid-glass/glass-toast";
import { useApp } from "@/stores/app";

import { tr } from "@/lib/i18n";
export function Toaster() {
  const toasts = useApp((s) => s.toasts);
  const shown = useRef(new Set<number>());
  useEffect(() => {
    for (const t of toasts) {
      if (shown.current.has(t.id)) continue;
      shown.current.add(t.id);
      const show = { ok: toast.success, warn: toast.warning, error: toast.error, info: toast.info }[t.kind];
      show(tr(t.title), { description: t.body ? tr(t.body) : undefined, duration: t.kind === "error" ? 9000 : 4500 });
    }
  }, [toasts]);
  return <GlassToaster side="bottom" align="end" aria-label={tr("Notifications")} title={tr("Notifications")} labels={{ less: tr("Show less"), clear: tr("Clear") }} />;
}
