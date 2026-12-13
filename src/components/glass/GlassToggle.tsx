import { motion } from "motion/react";
import { useId } from "react";
import { cn } from "@/lib/cn";
import { spring } from "@/lib/motion";

type Props = {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: string;
  /** Sembunyikan label secara visual (tetap terbaca screen reader). */
  hideLabel?: boolean;
  disabled?: boolean;
  className?: string;
};

/** Switch bergaya iOS dengan role="switch". */
export function GlassToggle({ checked, onChange, label, hideLabel, disabled, className }: Props) {
  const labelId = useId();
  return (
    <div className={cn("inline-flex items-center gap-2.5", className)}>
      <span id={labelId} className={cn("text-[13px] text-fg-2", hideLabel && "sr-only")}>
        {label}
      </span>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-labelledby={labelId}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cn(
          "relative flex h-[26px] w-[44px] shrink-0 cursor-pointer items-center rounded-pill p-[3px]",
          "border border-glass-border transition-colors duration-200",
          "disabled:cursor-not-allowed disabled:opacity-45",
          checked ? "justify-end bg-success" : "justify-start bg-[var(--toggle-off)]",
        )}
      >
        <motion.span
          layout
          transition={spring}
          className="block h-5 w-5 rounded-pill bg-white shadow-[0_2px_6px_rgba(0,0,0,0.35)]"
        />
      </button>
    </div>
  );
}
