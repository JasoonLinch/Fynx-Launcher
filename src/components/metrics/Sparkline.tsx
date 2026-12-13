import { useId } from "react";
import { Area, AreaChart, ResponsiveContainer, Tooltip, YAxis } from "recharts";
import type { Sample } from "@/stores/instances";

type Props = {
  data: Sample[];
  field: "cpu" | "ram" | "gpu";
  color: string;
  label: string;
  /** Format nilai untuk tooltip & angka terkini. */
  format: (v: number) => string;
  /** Batas atas sumbu Y (mis. 100 untuk persen). */
  max?: number;
  /** Tinggi area grafik (kelas Tailwind), default h-14. */
  heightClass?: string;
};

/** Sparkline area kecil untuk drawer detail (ring buffer 5 menit). */
export function Sparkline({ data, field, color, label, format, max, heightClass = "h-14" }: Props) {
  const gradId = useId();
  const last = data[data.length - 1];
  return (
    <figure className="glass rounded-md p-3">
      <figcaption className="flex items-baseline justify-between">
        <span className="text-xs font-medium text-fg-2">{label}</span>
        <span className="tabular text-sm font-semibold text-fg">
          {last && last[field] !== null ? format(last[field]) : "—"}
        </span>
      </figcaption>
      <div className={`mt-2 ${heightClass}`} aria-hidden>
        {data.length > 1 ? (
          <ResponsiveContainer width="100%" height="100%">
            <AreaChart data={data} margin={{ top: 2, right: 0, bottom: 0, left: 0 }}>
              <defs>
                <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor={color} stopOpacity={0.45} />
                  <stop offset="100%" stopColor={color} stopOpacity={0} />
                </linearGradient>
              </defs>
              <YAxis hide domain={[0, max ?? "auto"]} />
              <Tooltip
                cursor={{ stroke: "var(--glass-border)" }}
                contentStyle={{
                  background: "var(--glass-fill-solid)",
                  border: "1px solid var(--glass-border)",
                  borderRadius: 10,
                  fontSize: 12,
                  color: "var(--text-1)",
                }}
                labelFormatter={() => ""}
                formatter={(v) => [format(Number(v)), label]}
              />
              <Area
                type="monotone"
                dataKey={field}
                stroke={color}
                strokeWidth={1.6}
                fill={`url(#${gradId})`}
                isAnimationActive={false}
              />
            </AreaChart>
          </ResponsiveContainer>
        ) : (
          <div className="skeleton h-full rounded-sm" />
        )}
      </div>
    </figure>
  );
}
