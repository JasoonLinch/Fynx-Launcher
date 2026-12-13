import { motion } from "motion/react";
import { useId, type ReactNode, type SelectHTMLAttributes } from "react";
import { cn } from "@/lib/cn";
import { spring } from "@/lib/motion";

/* ---------- Segmented control (Cards | Compact, Dark | Light | Auto) ---------- */

type SegOption<T extends string> = { value: T; label: string; icon?: ReactNode };

export function GlassSegmented<T extends string>(props: {
  value: T;
  options: SegOption<T>[];
  onChange: (v: T) => void;
  label: string;
  /** Tampilkan hanya ikon (label tetap jadi aria-label). */
  iconOnly?: boolean;
  className?: string;
}) {
  const layoutId = useId();
  return (
    <div
      role="radiogroup"
      aria-label={props.label}
      className={cn("glass inline-flex rounded-pill p-0.5", props.className)}
    >
      {props.options.map((o) => {
        const active = o.value === props.value;
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={active}
            aria-label={props.iconOnly ? o.label : undefined}
            title={props.iconOnly ? o.label : undefined}
            onClick={() => props.onChange(o.value)}
            className={cn(
              "relative flex h-8 cursor-pointer items-center gap-1.5 rounded-pill px-3 text-[13px] font-medium outline-offset-[-2px]",
              active ? "text-fg" : "text-fg-2 hover:text-fg",
            )}
          >
            {active && (
              <motion.span
                layoutId={layoutId}
                transition={spring}
                aria-hidden
                className="absolute inset-0 rounded-pill border border-glass-border bg-glass-strong"
              />
            )}
            {o.icon && (
              <span aria-hidden className="relative flex">
                {o.icon}
              </span>
            )}
            {!props.iconOnly && <span className="relative">{o.label}</span>}
          </button>
        );
      })}
    </div>
  );
}

/* ---------- Select (native agar aksesibel & ringan) ---------- */

export function GlassSelect({
  label,
  hideLabel,
  hint,
  className,
  children,
  id,
  ...rest
}: SelectHTMLAttributes<HTMLSelectElement> & { label: string; hideLabel?: boolean; hint?: string }) {
  const autoId = useId();
  const selectId = id ?? autoId;
  return (
    <div className={cn("flex flex-col gap-1.5", className)}>
      <label htmlFor={selectId} className={cn("text-[13px] font-medium text-fg-2", hideLabel && "sr-only")}>
        {label}
      </label>
      <select
        id={selectId}
        className="glass h-10 cursor-pointer rounded-md bg-glass px-3 text-sm text-fg outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent [&>option]:bg-[var(--glass-fill-solid)]"
        {...rest}
      >
        {children}
      </select>
      {hint && <p className="text-xs text-fg-3">{hint}</p>}
    </div>
  );
}

/* ---------- Slider ---------- */

export function GlassSlider(props: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number) => void;
  /** Teks nilai yang ditampilkan, mis. "Otomatis" untuk 0. */
  display?: string;
  disabled?: boolean;
}) {
  const id = useId();
  const pct = ((props.value - props.min) / (props.max - props.min)) * 100;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between">
        <label htmlFor={id} className="text-[13px] font-medium text-fg-2">
          {props.label}
        </label>
        <span className="tabular text-[13px] font-medium text-fg">{props.display ?? props.value}</span>
      </div>
      <input
        id={id}
        type="range"
        min={props.min}
        max={props.max}
        step={props.step ?? 1}
        value={props.value}
        disabled={props.disabled}
        aria-valuetext={props.display}
        onChange={(e) => props.onChange(Number(e.target.value))}
        style={{ "--pct": `${pct}%` } as React.CSSProperties}
        className="glass-range h-6 w-full cursor-pointer disabled:cursor-not-allowed disabled:opacity-45"
      />
    </div>
  );
}

/* ---------- Tabs ---------- */

export function GlassTabs<T extends string>(props: {
  value: T;
  tabs: { value: T; label: string }[];
  onChange: (v: T) => void;
  label: string;
  idPrefix: string;
}) {
  const layoutId = useId();
  const onKey = (e: React.KeyboardEvent, index: number) => {
    const dir = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!dir) return;
    e.preventDefault();
    const next = props.tabs[(index + dir + props.tabs.length) % props.tabs.length];
    if (next) {
      props.onChange(next.value);
      document.getElementById(`${props.idPrefix}-tab-${next.value}`)?.focus();
    }
  };
  return (
    <div role="tablist" aria-label={props.label} className="glass inline-flex rounded-pill p-0.5">
      {props.tabs.map((t, i) => {
        const active = t.value === props.value;
        return (
          <button
            key={t.value}
            id={`${props.idPrefix}-tab-${t.value}`}
            type="button"
            role="tab"
            aria-selected={active}
            aria-controls={`${props.idPrefix}-panel-${t.value}`}
            tabIndex={active ? 0 : -1}
            onClick={() => props.onChange(t.value)}
            onKeyDown={(e) => onKey(e, i)}
            className={cn(
              "relative h-8 cursor-pointer rounded-pill px-4 text-[13px] font-medium outline-offset-[-2px]",
              active ? "text-fg" : "text-fg-2 hover:text-fg",
            )}
          >
            {active && (
              <motion.span
                layoutId={layoutId}
                transition={spring}
                aria-hidden
                className="absolute inset-0 rounded-pill border border-glass-border bg-glass-strong"
              />
            )}
            <span className="relative">{t.label}</span>
          </button>
        );
      })}
    </div>
  );
}

/* ---------- Checkbox bulat (seleksi kartu) ---------- */

export function SelectCheck({ checked, className }: { checked: boolean; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn(
        "flex h-5 w-5 items-center justify-center rounded-pill border-[1.5px] transition-colors",
        checked ? "border-accent bg-accent-strong text-white" : "border-white/50 bg-black/20",
        className,
      )}
    >
      {checked && (
        <svg viewBox="0 0 12 12" width="11" height="11" fill="none" stroke="currentColor" strokeWidth="2">
          <path d="M2.5 6.2 5 8.5l4.5-5" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      )}
    </span>
  );
}
