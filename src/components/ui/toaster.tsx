import { AnimatePresence, motion } from "framer-motion";
import { AlertTriangle, CheckCircle2, Info, X, XCircle } from "lucide-react";
import { useApp } from "@/stores/app";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
export function Toaster() {
  const toasts = useApp((s) => s.toasts);
  const dismiss = useApp((s) => s.dismiss);
  return (
    <div className="pointer-events-none fixed bottom-5 right-5 z-[60] flex w-[380px] flex-col gap-2" aria-live="polite">
      <AnimatePresence initial={false}>
        {toasts.map((t) => {
          const Icon = { ok: CheckCircle2, warn: AlertTriangle, error: XCircle, info: Info }[t.kind];
          return (
            <motion.div
              key={t.id}
              layout
              initial={{ opacity: 0, y: 12, scale: 0.97 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, x: 40 }}
              transition={{ duration: 0.18 }}
              className="pointer-events-auto flex gap-3 rounded-2xl bg-[#111113]/80 p-3.5 shadow-[0_24px_60px_-20px_rgb(0_0_0/0.85)] ring-1 ring-white/10 backdrop-blur-2xl"
              role={t.kind === "error" ? "alert" : "status"}
            >
              <Icon
                className={cn(
                  "mt-0.5 h-4 w-4 shrink-0",
                  t.kind === "ok" && "text-ok",
                  t.kind === "warn" && "text-warn",
                  t.kind === "error" && "text-bad",
                  t.kind === "info" && "text-white/70",
                )}
              />
              <div className="min-w-0 flex-1">
                <div className="text-sm font-semibold tracking-[-0.01em] text-strong">{tr(t.title)}</div>
                {t.body && <div className="selectable mt-0.5 whitespace-pre-wrap break-words text-xs text-muted">{tr(t.body)}</div>}
              </div>
              <button onClick={() => dismiss(t.id)} aria-label={tr("Dismiss")} className="flex h-6 w-6 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted transition-colors hover:bg-white/10 hover:text-strong">
                <X className="h-3.5 w-3.5" />
              </button>
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
