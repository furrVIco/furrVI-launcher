import { Check } from "lucide-react";
import { useApp } from "@/stores/app";
import { Flag } from "@/components/ui/flags";
import { LANGS, language, type Lang } from "@/lib/i18n";
import { cn } from "@/lib/cn";

/**
 * The languages as cards: the flag, the language's own name, and its name in English underneath. A pick
 * applies at once (the launcher re-draws in it) and is saved with the other settings.
 */
export function LanguagePicker({ size = "md", onPick }: { size?: "md" | "lg"; onPick?: (lang: Lang) => void }) {
  const update = useApp((s) => s.update);
  // the config's value, or what the launcher is showing (English until one is chosen)
  const chosen = useApp((s) => s.config?.app.language) || language();
  const lg = size === "lg";
  return (
    <div role="radiogroup" aria-label="Language" className={cn("grid gap-[clamp(10px,1.3vh,16px)]", lg ? "grid-cols-2 @min-[760px]:grid-cols-3" : "grid-cols-[repeat(auto-fill,minmax(230px,1fr))]")}>
      {LANGS.map((l) => {
        const on = chosen === l.id;
        return (
          <button
            key={l.id}
            type="button"
            role="radio"
            aria-checked={on}
            lang={l.id}
            dir={l.rtl ? "rtl" : "ltr"}
            onClick={() => {
              update((c) => void (c.app.language = l.id));
              onPick?.(l.id);
            }}
            className={cn(
              "group relative flex cursor-pointer items-center overflow-hidden rounded-2xl text-start outline-none transition-all duration-200",
              "bg-white/[0.04] ring-1 backdrop-blur-xl focus-visible:ring-2 focus-visible:ring-white",
              lg ? "gap-4 px-5 py-4" : "gap-3 px-4 py-3",
              on ? "bg-white/[0.1] ring-white shadow-[0_18px_40px_-22px_rgb(255_255_255/0.45)]" : "ring-white/10 hover:-translate-y-0.5 hover:bg-white/[0.07] hover:ring-white/30",
            )}
          >
            {/* a soft glow of the accent behind the chosen card */}
            {on && <span className="pointer-events-none absolute -inset-px bg-[radial-gradient(120%_90%_at_0%_0%,color-mix(in_srgb,var(--accent)_22%,transparent),transparent_60%)]" aria-hidden />}
            <Flag lang={l.id} className={cn("relative transition-transform duration-200 group-hover:scale-105", lg ? "h-[clamp(34px,4.2vh,44px)]" : "h-8")} />
            <span className="relative min-w-0 flex-1">
              <span className={cn("block truncate font-semibold tracking-[-0.01em] text-white", lg ? "text-[clamp(16px,1.8vh,19px)]" : "text-[15px]")}>{l.native}</span>
              {l.native !== l.english && <span className="mt-0.5 block truncate text-[clamp(11.5px,1.2vh,13px)] text-white/50" dir="ltr">{l.english}</span>}
            </span>
            <span
              className={cn(
                "relative grid size-6 shrink-0 place-items-center rounded-full transition-all",
                on ? "bg-white text-ink" : "ring-1 ring-white/25 group-hover:ring-white/50",
              )}
              aria-hidden
            >
              {on && <Check className="size-3.5" strokeWidth={3} />}
            </span>
          </button>
        );
      })}
    </div>
  );
}
