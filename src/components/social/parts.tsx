import { useEffect, useRef, type ReactNode } from "react";
import { cn } from "@/lib/cn";
import type { Presence, SocialProfile } from "@/stores/social";

const DOT: Record<Presence, string> = {
  playing: "bg-cyan-300 shadow-[0_0_8px_rgb(103_232_249/0.8)]",
  launcher: "bg-ok",
  online: "bg-ok",
  offline: "bg-white/25",
};

/** Initials on a colour picked from the name, or the uploaded picture; a status dot in the corner. */
export function Avatar({ p, size = 40, dot = true, className }: { p: Pick<SocialProfile, "displayName" | "avatarUrl" | "status" | "id">; size?: number; dot?: boolean; className?: string }) {
  const hue = [...p.id].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);
  const initials = p.displayName.replace(/[^A-Za-z0-9]/g, "").slice(0, 2).toUpperCase() || "?";
  const d = Math.max(8, Math.round(size * 0.27));
  return (
    <span className={cn("relative inline-grid shrink-0 place-items-center", className)} style={{ width: size, height: size }}>
      {p.avatarUrl ? (
        <img src={p.avatarUrl} alt="" draggable={false} className="h-full w-full rounded-full object-cover ring-1 ring-white/15" />
      ) : (
        <span
          className="grid h-full w-full place-items-center rounded-full font-bold text-white ring-1 ring-white/15"
          style={{ background: `linear-gradient(140deg, hsl(${hue} 70% 45%), hsl(${(hue + 50) % 360} 70% 28%))`, fontSize: size * 0.36 }}
          aria-hidden
        >
          {initials}
        </span>
      )}
      {dot && (
        <span
          className={cn("absolute bottom-0 right-0 rounded-full ring-2 ring-[#0b1220]", DOT[p.status])}
          style={{ width: d, height: d }}
          aria-hidden
        />
      )}
    </span>
  );
}

export function presenceTone(s: Presence) {
  return s === "playing" ? "text-cyan-300" : s === "offline" ? "text-muted" : "text-ok";
}

/** A floating panel under its button; closes on a click outside or Esc. */
export function Popover({ open, onClose, children, className }: { open: boolean; onClose: () => void; children: ReactNode; className?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => {
      const host = ref.current?.parentElement;
      if (host && !host.contains(e.target as Node)) onClose();
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
    };
  }, [open, onClose]);
  if (!open) return null;
  return (
    <div
      ref={ref}
      className={cn(
        "absolute right-0 top-[calc(100%+10px)] z-50 rounded-2xl bg-[#0d1524]/95 p-1.5 shadow-[0_30px_80px_-20px_rgb(0_0_0/0.9)] ring-1 ring-white/10 backdrop-blur-2xl",
        className,
      )}
    >
      {children}
    </div>
  );
}

export function MenuItem({ icon, children, onClick, danger }: { icon?: ReactNode; children: ReactNode; onClick: () => void; danger?: boolean }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "flex w-full cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-left text-sm transition-colors",
        danger ? "text-[#ff8f8f] hover:bg-bad/15" : "text-soft hover:bg-white/[0.07] hover:text-white",
      )}
    >
      {icon}
      {children}
    </button>
  );
}
