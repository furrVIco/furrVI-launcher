import { cn } from "@/lib/cn";

/**
 * A filled, rounded play triangle centred by eye in its 24×24 box. A triangle centred on its bounding box looks pushed
 * right and one centred on its centroid looks pushed left, so its box centre sits a little right of the middle (~7% of
 * its width), the usual optical compromise. Used by the rail's Launch button and the Play pill, so both match.
 */
export function PlayGlyph({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 24 24" className={cn("shrink-0", className)} aria-hidden>
      <path d="M8.35 4.9c-.75-.45-1.6.1-1.6.97v12.26c0 .87.85 1.42 1.6.97l10.2-6.13c.72-.43.72-1.51 0-1.94z" fill="currentColor" />
    </svg>
  );
}
