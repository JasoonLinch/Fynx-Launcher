import type { ReactNode } from "react";
import { cn } from "@/lib/cn";

type Tone = "neutral" | "accent" | "success" | "warning" | "danger" | "purple";

const tones: Record<Tone, string> = {
  neutral: "text-fg-2 bg-glass",
  accent: "text-accent-text bg-[color-mix(in_srgb,var(--accent)_16%,transparent)]",
  success: "text-success bg-[color-mix(in_srgb,var(--success)_16%,transparent)]",
  warning: "text-warning bg-[color-mix(in_srgb,var(--warning)_16%,transparent)]",
  danger: "text-danger bg-[color-mix(in_srgb,var(--danger)_16%,transparent)]",
  purple: "text-purple bg-[color-mix(in_srgb,var(--purple)_16%,transparent)]",
};

type Props = {
  children: ReactNode;
  tone?: Tone;
  /** Titik status di depan label; `pulse` untuk status berjalan. */
  dot?: boolean | "pulse";
  icon?: ReactNode;
  className?: string;
};

/** Chip/pill kecil; label tidak pernah terbungkus ke baris kedua. */
export function GlassChip({ children, tone = "neutral", dot, icon, className }: Props) {
  return (
    <span
      className={cn(
        "inline-flex h-6 max-w-full min-w-0 items-center gap-1.5 rounded-pill border border-glass-border px-2.5",
        "text-xs font-medium whitespace-nowrap",
        tones[tone],
        className,
      )}
    >
      {dot && (
        <span
          aria-hidden
          className={cn("h-1.5 w-1.5 shrink-0 rounded-pill bg-current", dot === "pulse" && "pulse-dot")}
        />
      )}
      {icon && (
        <span aria-hidden className="shrink-0">
          {icon}
        </span>
      )}
      <span className="min-w-0 truncate">{children}</span>
    </span>
  );
}
