import * as RDialog from "@radix-ui/react-dialog";
import { X } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "./button";
import { cn } from "@/lib/cn";

import { tr } from "@/lib/i18n";
export function Dialog({
  open,
  onOpenChange,
  title,
  description,
  children,
  footer,
  wide,
  keepOnEscape,
}: {
  open: boolean;
  onOpenChange: (o: boolean) => void;
  title: string;
  description?: ReactNode;
  children?: ReactNode;
  footer?: ReactNode;
  wide?: boolean;
  /** Esc belongs to something inside (an inline rename) and does not close the dialog */
  keepOnEscape?: boolean;
}) {
  return (
    <RDialog.Root open={open} onOpenChange={onOpenChange}>
      <RDialog.Portal>
        <RDialog.Overlay className="fixed inset-0 z-40 bg-black/55 backdrop-blur-md" />
        <RDialog.Content
          onEscapeKeyDown={(e) => keepOnEscape && e.preventDefault()}
          className={cn(
            // a dark glass sheet
            "fixed left-1/2 top-1/2 z-50 w-[92vw] -translate-x-1/2 -translate-y-1/2 rounded-[24px] bg-[#111113]/85 p-6 shadow-[0_40px_100px_-30px_rgb(0_0_0/0.9)] ring-1 ring-white/10 backdrop-blur-2xl",
            wide ? "max-w-3xl" : "max-w-md",
          )}
        >
          <div className="mb-4 flex items-start justify-between gap-4">
            <div>
              <RDialog.Title className="text-xl font-semibold tracking-[-0.02em] text-strong">{tr(title)}</RDialog.Title>
              {description && <RDialog.Description className="mt-1 text-sm text-white/55">{tr(description)}</RDialog.Description>}
            </div>
            <RDialog.Close asChild>
              <Button variant="secondary" size="icon" className="h-8 w-8" aria-label={tr("Close")}>
                <X className="h-4 w-4" />
              </Button>
            </RDialog.Close>
          </div>
          {tr(children)}
          {footer && <div className="mt-6 flex justify-end gap-2">{tr(footer)}</div>}
        </RDialog.Content>
      </RDialog.Portal>
    </RDialog.Root>
  );
}

export function ConfirmDialog({
  open,
  onOpenChange,
  title,
  body,
  confirmLabel,
  danger,
  busy,
  onConfirm,
}: {
  open: boolean;
  onOpenChange: (o: boolean) => void;
  title: string;
  body: ReactNode;
  confirmLabel: string;
  danger?: boolean;
  busy?: boolean;
  onConfirm: () => void;
}) {
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={tr(title)}
      footer={
        <>
          <Button variant="ghost" onClick={() => onOpenChange(false)} disabled={busy}>{tr("Cancel")}</Button>
          <Button variant={danger ? "danger" : "primary"} onClick={onConfirm} loading={busy}>
            {tr(confirmLabel)}
          </Button>
        </>
      }
    >
      <div className="text-sm leading-relaxed text-soft">{tr(body)}</div>
    </Dialog>
  );
}
