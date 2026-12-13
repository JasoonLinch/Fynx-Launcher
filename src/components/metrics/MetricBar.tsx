import { cn } from "@/lib/cn";

/** Bar kecil "CPU ▬ 31%" di toolbar. `value` null = belum ada data (tampil "—"). */
export function MetricBar({
  label,
  value,
  className,
}: {
  label: string;
  value: number | null;
  className?: string;
}) {
  const v = value === null ? 0 : Math.max(0, Math.min(100, value));
  const tone = v >= 85 ? "bg-danger" : v >= 60 ? "bg-warning" : "bg-accent";
  return (
    <div className={cn("flex items-center gap-2", className)}>
      <span className="text-xs font-medium text-fg-2">{label}</span>
      <span
        role="meter"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={value === null ? undefined : Math.round(v)}
        className="relative h-1.5 w-14 overflow-hidden rounded-pill bg-[var(--toggle-off)]"
      >
        <span
          className={cn("absolute inset-y-0 left-0 rounded-pill transition-[width] duration-500", tone)}
          style={{ width: `${v}%` }}
        />
      </span>
      <span className="tabular w-11 text-xs font-semibold text-fg">
        {value === null ? "—" : `${value.toFixed(v < 10 ? 1 : 0)}%`}
      </span>
    </div>
  );
}
