import { cva, type VariantProps } from "class-variance-authority";
import { forwardRef, type ButtonHTMLAttributes } from "react";
import { cn } from "@/lib/cn";
import { Loader2 } from "lucide-react";
import { GlassButton } from "@/components/liquid-glass/glass-button";

import { tr } from "@/lib/i18n";
// The website's pills: white for the main action, glass for the rest. No gradients or glows on buttons.
const button = cva(
  "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-full font-sans font-medium tracking-[-0.01em] transition-[background-color,color,box-shadow,opacity,transform] duration-200 disabled:pointer-events-none disabled:opacity-45 active:scale-[0.98] cursor-pointer select-none",
  {
    variants: {
      variant: {
        primary: "bg-white text-ink hover:bg-white/90",
        secondary: "bg-white/[0.07] text-strong ring-1 ring-inset ring-white/[0.12] backdrop-blur-xl hover:bg-white/[0.12]",
        ghost: "text-soft hover:bg-white/[0.06] hover:text-strong",
        danger: "bg-bad/[0.12] text-[#ff8f8f] ring-1 ring-inset ring-bad/25 hover:bg-bad/[0.2]",
        cyan: "bg-cyan-300 text-ink hover:bg-cyan-200",
      },
      size: {
        // grow with the window: 720 tall keeps 32/40/48px, ~1086 tall reaches about 37/45/54px
        sm: "h-[clamp(32px,3.4vh,38px)] px-[clamp(14px,1.5vh,18px)] text-[clamp(12px,1.25vh,13.5px)]",
        md: "h-[clamp(40px,4.15vh,46px)] px-[clamp(20px,2vh,24px)] text-[clamp(14px,1.45vh,15.5px)]",
        lg: "h-[clamp(48px,5vh,56px)] px-[clamp(28px,2.8vh,36px)] text-[clamp(15px,1.6vh,17px)]",
        icon: "h-[clamp(36px,3.8vh,42px)] w-[clamp(36px,3.8vh,42px)] shrink-0 p-0",
      },
    },
    defaultVariants: { variant: "secondary", size: "md" },
  },
);

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement>, VariantProps<typeof button> {
  loading?: boolean;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { className, variant, size, loading, children, disabled, ...rest },
  ref,
) {
  // the main action of a screen is Liquid Glass UI's tinted glass button (white, as the website's main pill)
  if (variant === "primary") {
    const { type, onClick, ...glassRest } = rest;
    return (
      <GlassButton
        ref={ref}
        material="tinted"
        size={size === "sm" ? "sm" : size === "lg" ? "lg" : "md"}
        type={type === "submit" || type === "reset" ? type : "button"}
        disabled={disabled || loading}
        icon={loading ? <Loader2 className="animate-spin" aria-hidden /> : undefined}
        iconPosition="start"
        className={cn("bg-white text-ink", size === "icon" && "w-10 !px-0", className)}
        onClick={onClick as ((e: React.MouseEvent<HTMLElement>) => void) | undefined}
        {...(glassRest as object)}
      >
        {tr(children)}
      </GlassButton>
    );
  }
  return (
    <button ref={ref} className={cn(button({ variant, size }), className)} disabled={disabled || loading} {...rest}>
      {loading && <Loader2 className="h-4 w-4 animate-spin" aria-hidden />}
      {tr(children)}
    </button>
  );
});
