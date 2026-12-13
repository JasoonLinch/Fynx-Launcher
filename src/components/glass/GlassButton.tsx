import { motion, type HTMLMotionProps } from "motion/react";
import { useCursorGlow } from "@/hooks/useCursorGlow";
import { cn } from "@/lib/cn";
import { spring } from "@/lib/motion";

type Variant = "default" | "primary" | "danger" | "ghost";
type Size = "sm" | "md" | "icon";

type Props = HTMLMotionProps<"button"> & {
  variant?: Variant;
  size?: Size;
};

const variants: Record<Variant, string> = {
  default: "glass glass-interactive text-fg hover:bg-glass-hover",
  primary:
    "bg-accent-strong text-on-accent shadow-[0_6px_20px_color-mix(in_srgb,var(--accent)_35%,transparent)] hover:brightness-110",
  danger: "glass glass-interactive text-danger hover:bg-glass-hover",
  ghost: "text-fg-2 hover:text-fg hover:bg-glass",
};

const sizes: Record<Size, string> = {
  sm: "h-8 px-3 text-[13px] gap-1.5 rounded-sm",
  md: "h-10 px-4 text-sm gap-2 rounded-md",
  icon: "h-9 w-9 rounded-sm",
};

/** Tombol kaca; ditekan `scale(0.97)` dengan spring. */
export function GlassButton({
  variant = "default",
  size = "md",
  className,
  type = "button",
  onPointerMove,
  disabled,
  ...rest
}: Props) {
  const glow = useCursorGlow<HTMLButtonElement>();
  return (
    <motion.button
      type={type}
      disabled={disabled}
      whileTap={disabled ? undefined : { scale: 0.97 }}
      transition={spring}
      onPointerMove={(e) => {
        glow(e);
        onPointerMove?.(e);
      }}
      className={cn(
        "relative inline-flex shrink-0 cursor-pointer items-center justify-center font-medium whitespace-nowrap",
        "transition-[background-color,color,filter] duration-200",
        "disabled:cursor-not-allowed disabled:opacity-45",
        variants[variant],
        sizes[size],
        className,
      )}
      {...rest}
    />
  );
}
