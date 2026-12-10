// Dialogs on Liquid Glass UI's GlassDialog (components/liquid-glass, kept as copied): the pane's layout is the kit's.
import type { ReactNode } from "react";
import {
  GlassDialog,
  GlassDialogClose,
  GlassDialogContent,
  GlassDialogDescription,
  GlassDialogFooter,
  GlassDialogTitle,
} from "@/components/liquid-glass/glass-dialog";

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
    <GlassDialog open={open} onOpenChange={(o) => onOpenChange(o)} dismissible={!keepOnEscape}>
      <GlassDialogContent className={wide ? "!w-[min(48rem,calc(100%-2rem))]" : undefined}>
        <GlassDialogTitle>{tr(title)}</GlassDialogTitle>
        {description && <GlassDialogDescription>{tr(description)}</GlassDialogDescription>}
        {/* the pane never scrolls: long content scrolls in here */}
        {children && <div className="-mx-1 max-h-[62vh] min-h-0 overflow-y-auto px-1">{tr(children)}</div>}
        {footer && <div className="flex justify-end gap-2">{tr(footer)}</div>}
      </GlassDialogContent>
    </GlassDialog>
  );
}

/**
 * A question before something that cannot be taken back. Cancel first, the action last; the action's
 * button stays pending while `onConfirm`'s work runs (when it returns a promise), then the dialog closes.
 */
export function ConfirmDialog({
  open,
  onOpenChange,
  title,
  body,
  confirmLabel,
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
  onConfirm: () => unknown;
}) {
  return (
    <GlassDialog alert open={open} onOpenChange={(o) => (o || !busy) && onOpenChange(o)}>
      <GlassDialogContent>
        <GlassDialogTitle>{tr(title)}</GlassDialogTitle>
        <div className="-mt-2.5 text-[15px] leading-5 text-pretty opacity-70">{tr(body)}</div>
        <GlassDialogFooter>
          <GlassDialogClose disabled={busy}>{tr("Cancel")}</GlassDialogClose>
          <GlassDialogClose variant="solid" className="!bg-brand !text-white" disabled={busy} action={() => onConfirm()}>
            {tr(confirmLabel)}
          </GlassDialogClose>
        </GlassDialogFooter>
      </GlassDialogContent>
    </GlassDialog>
  );
}
