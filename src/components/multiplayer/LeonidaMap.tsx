// The Leonida map (the game's own HD map, 6144 x 7168 at 3 m per pixel) with world coordinates: pan with the mouse,
// zoom with the wheel, click to pick a point. World box of the image: x -12800..5632, y -9728..11776 (north up).
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Minus, Plus, LocateFixed, X } from "lucide-react";
import { cn } from "@/lib/cn";

const IMG = "/assets/mp/leonida-map.webp";
const IMG_W = 6144;
const IMG_H = 7168;
const MIN_X = -12800;
const MAX_Y = 11776;
const SPAN_X = 18432;
const SPAN_Y = 21504;
// closest zoom: 3 screen pixels per map pixel (closer only blurs)
const MAX_K = 3;

export function worldToImage(x: number, y: number): [number, number] {
  return [((x - MIN_X) / SPAN_X) * IMG_W, ((MAX_Y - y) / SPAN_Y) * IMG_H];
}
export function imageToWorld(px: number, py: number): [number, number] {
  return [MIN_X + (px / IMG_W) * SPAN_X, MAX_Y - (py / IMG_H) * SPAN_Y];
}

export type MapMarker = { x: number; y: number; tone?: "spawn" | "poi" | "player"; label?: string; onClick?: () => void };

export function LeonidaMap({
  markers = [],
  focus,
  focusSpan = 3200,
  onPick,
  interactive = true,
  className,
  overlay,
  onClear,
}: {
  markers?: MapMarker[];
  /** world point to centre on (re-centres when it changes) */
  focus?: [number, number] | null;
  /** metres across the view when focusing */
  focusSpan?: number;
  onPick?: (x: number, y: number) => void;
  interactive?: boolean;
  className?: string;
  overlay?: ReactNode;
  /** Shows an X under the zoom buttons that removes the pin. */
  onClear?: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  // view: image pixel at the box's top-left (ox, oy) and screen pixels per image pixel (k)
  const [view, setView] = useState({ ox: 0, oy: 0, k: 0.1 });
  const drag = useRef<{ x: number; y: number; ox: number; oy: number; moved: boolean } | null>(null);
  // where a click would drop the pin (screen pixels in the box), shown as a ghost pin under the cursor
  const [hover, setHover] = useState<[number, number] | null>(null);

  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    setSize({ w: el.clientWidth, h: el.clientHeight });
    return () => ro.disconnect();
  }, []);

  const fitK = size.w && size.h ? Math.min(size.w / IMG_W, size.h / IMG_H) : 0.1;

  const centreOn = useCallback(
    (wx: number, wy: number, spanM: number) => {
      if (!size.w) return;
      const [px, py] = worldToImage(wx, wy);
      const k = Math.max(fitK, Math.min(MAX_K, size.w / ((spanM / SPAN_X) * IMG_W)));
      setView({ ox: px - size.w / 2 / k, oy: py - size.h / 2 / k, k });
    },
    [size.w, size.h, fitK],
  );

  const fit = useCallback(() => {
    if (!size.w) return;
    const k = fitK;
    setView({ ox: (IMG_W - size.w / k) / 2, oy: (IMG_H - size.h / k) / 2, k });
  }, [size.w, size.h, fitK]);

  const fx = focus?.[0];
  const fy = focus?.[1];
  useEffect(() => {
    if (fx !== undefined && fy !== undefined) centreOn(fx, fy, focusSpan);
    else fit();
  }, [fx, fy, focusSpan, centreOn, fit]);

  const zoomAt = (sx: number, sy: number, factor: number) => {
    setView((v) => {
      const k = Math.max(fitK * 0.9, Math.min(MAX_K, v.k * factor));
      const ix = v.ox + sx / v.k;
      const iy = v.oy + sy / v.k;
      return { ox: ix - sx / k, oy: iy - sy / k, k };
    });
  };

  // the wheel zooms the map and never scrolls the page under it: React's onWheel is passive (it can't stop the
  // scroll), so this is a native listener with passive: false
  const zoomRef = useRef(zoomAt);
  zoomRef.current = zoomAt;
  useEffect(() => {
    const el = box.current;
    if (!el || !interactive) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const r = el.getBoundingClientRect();
      zoomRef.current(e.clientX - r.left, e.clientY - r.top, e.deltaY < 0 ? 1.2 : 1 / 1.2);
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [interactive]);

  const onDown = (e: React.PointerEvent) => {
    if (!interactive || e.button !== 0) return;
    (e.target as Element).setPointerCapture?.(e.pointerId);
    drag.current = { x: e.clientX, y: e.clientY, ox: view.ox, oy: view.oy, moved: false };
  };
  const onMove = (e: React.PointerEvent) => {
    const d = drag.current;
    if (onPick && interactive) {
      const r = box.current!.getBoundingClientRect();
      setHover(d?.moved ? null : [e.clientX - r.left, e.clientY - r.top]);
    }
    if (!d) return;
    const dx = e.clientX - d.x;
    const dy = e.clientY - d.y;
    if (Math.abs(dx) + Math.abs(dy) > 4) d.moved = true;
    setView((v) => ({ ...v, ox: d.ox - dx / v.k, oy: d.oy - dy / v.k }));
  };
  const onUp = (e: React.PointerEvent) => {
    const d = drag.current;
    drag.current = null;
    if (!d || d.moved || !onPick) return;
    const r = box.current!.getBoundingClientRect();
    const [wx, wy] = imageToWorld(view.ox + (e.clientX - r.left) / view.k, view.oy + (e.clientY - r.top) / view.k);
    onPick(Math.round(wx * 10) / 10, Math.round(wy * 10) / 10);
  };

  const toScreen = (x: number, y: number) => {
    const [px, py] = worldToImage(x, y);
    return [(px - view.ox) * view.k, (py - view.oy) * view.k];
  };

  return (
    <div
      ref={box}
      className={cn(
        "relative overflow-hidden bg-[#3f8aa8] select-none",
        interactive && (onPick ? "cursor-crosshair active:cursor-grabbing" : "cursor-grab active:cursor-grabbing"),
        className,
      )}
      onPointerLeave={() => setHover(null)}
      onPointerDown={onDown}
      onPointerMove={onMove}
      onPointerUp={onUp}
      onPointerCancel={() => (drag.current = null)}
    >
      <img
        src={IMG}
        alt=""
        draggable={false}
        className="pointer-events-none absolute left-0 top-0 max-w-none origin-top-left"
        style={{ width: IMG_W, height: IMG_H, transform: `translate(${-view.ox * view.k}px, ${-view.oy * view.k}px) scale(${view.k})` }}
      />
      {markers.map((m, i) => {
        const [sx, sy] = toScreen(m.x, m.y);
        if (sx < -20 || sy < -20 || sx > size.w + 20 || sy > size.h + 20) return null;
        return (
          <button
            key={i}
            type="button"
            title={m.label}
            onPointerDown={(e) => e.stopPropagation()}
            onPointerUp={(e) => e.stopPropagation()}
            onClick={m.onClick}
            className={cn("absolute -translate-x-1/2 -translate-y-1/2", m.onClick ? "cursor-pointer" : "pointer-events-none")}
            style={{ left: sx, top: sy }}
          >
            {m.tone === "spawn" ? (
              <span className="relative flex h-6 w-6 items-center justify-center">
                <span className="absolute h-6 w-6 animate-ping rounded-full bg-[rgb(var(--brand,236_72_153)/0.45)]" />
                <span className="h-3.5 w-3.5 rounded-full bg-white ring-[3px] ring-[rgb(236_72_153)] shadow-[0_0_12px_rgb(236_72_153)]" />
              </span>
            ) : m.tone === "player" ? (
              <span className="block h-3 w-3 rounded-full bg-cyan-300 ring-2 ring-black/40" />
            ) : (
              <span className="block h-2.5 w-2.5 rounded-full bg-amber-300 ring-2 ring-black/50 hover:scale-150" />
            )}
          </button>
        );
      })}
      {hover && (
        <span className="pointer-events-none absolute -translate-x-1/2 -translate-y-1/2 opacity-70" style={{ left: hover[0], top: hover[1] }} aria-hidden>
          <span className="block h-3.5 w-3.5 rounded-full bg-white/80 ring-[3px] ring-[rgb(236_72_153)]" />
        </span>
      )}
      {interactive && (
        <div className="absolute right-3 top-3 flex flex-col gap-1.5">
          {[
            { icon: Plus, f: () => zoomAt(size.w / 2, size.h / 2, 1.4), t: "Zoom in" },
            { icon: Minus, f: () => zoomAt(size.w / 2, size.h / 2, 1 / 1.4), t: "Zoom out" },
            { icon: LocateFixed, f: () => (fx !== undefined && fy !== undefined ? centreOn(fx, fy, focusSpan) : fit()), t: "Re-centre" },
            ...(onClear ? [{ icon: X, f: onClear, t: "Remove the pin" }] : []),
          ].map(({ icon: I, f, t }) => (
            <button
              key={t}
              type="button"
              title={t}
              onPointerDown={(e) => e.stopPropagation()}
              onPointerUp={(e) => e.stopPropagation()}
              onClick={f}
              className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg bg-black/55 text-white/85 ring-1 ring-white/15 backdrop-blur hover:bg-black/75"
            >
              <I className="h-4 w-4" />
            </button>
          ))}
        </div>
      )}
      {overlay}
    </div>
  );
}
