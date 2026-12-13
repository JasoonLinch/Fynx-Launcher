import { BarChart3 } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { Bar, BarChart, ResponsiveContainer, Tooltip, XAxis } from "recharts";
import { EmptyState } from "@/components/common/EmptyState";
import { GlassPanel, GlassSegmented } from "@/components/glass";
import { useT } from "@/i18n";
import { formatMb } from "@/lib/format";
import { fadeUp } from "@/lib/motion";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import type { StatsRange, StatsSummary } from "@/types/models";

/** Durasi singkat: "3j 20m" / "45m". */
function hours(sec: number, t: ReturnType<typeof useT>): string {
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  return h > 0 ? t("stats.hm", { h, m }) : t("stats.m", { m });
}

function Tile({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-md border border-glass-border bg-glass px-4 py-3">
      <p className="text-xs text-fg-3">{label}</p>
      <p className="mt-1 text-xl font-semibold text-fg tabular">{value}</p>
    </div>
  );
}

/** Statistik pemakaian dari riwayat sesi (spec §13 `get_stats`). */
export function StatsPanel() {
  const t = useT();
  const accounts = useAccounts((s) => s.accounts);
  const [range, setRange] = useState<StatsRange>("week");
  const [data, setData] = useState<StatsSummary | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    api
      .getStats(range)
      .then((d) => {
        if (!alive) return;
        setData(d);
        setError(null);
      })
      .catch((err: unknown) => alive && setError(errorMessage(err)));
    return () => {
      alive = false;
    };
  }, [range]);

  const name = (id: string) => {
    const a = accounts.find((x) => x.id === id);
    return a ? accountName(a) : t("stats.deleted");
  };
  const chart = (data?.days ?? []).map((d) => ({
    day: d.day.slice(5),
    hours: Math.round((d.seconds / 3600) * 10) / 10,
  }));

  return (
    <motion.div variants={fadeUp}>
      <GlassPanel className="p-6">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold text-fg">{t("stats.title")}</h2>
            <p className="mt-1 text-sm text-fg-2">{t("stats.body")}</p>
          </div>
          <GlassSegmented<StatsRange>
            label={t("stats.range")}
            value={range}
            onChange={setRange}
            options={[
              { value: "day", label: t("stats.range.day") },
              { value: "week", label: t("stats.range.week") },
              { value: "month", label: t("stats.range.month") },
            ]}
          />
        </div>
        {error ? (
          <p role="alert" className="mt-4 text-sm text-danger">
            {error}
          </p>
        ) : !data ? (
          <div className="mt-5 h-40 animate-pulse rounded-md bg-glass" aria-hidden />
        ) : data.sessions === 0 ? (
          <div className="mt-5">
            <EmptyState icon={BarChart3} title={t("stats.emptyTitle")} body={t("stats.emptyBody")} />
          </div>
        ) : (
          <div className="mt-5 flex flex-col gap-5">
            <div className="grid gap-3 sm:grid-cols-4">
              <Tile label={t("stats.playtime")} value={hours(data.seconds, t)} />
              <Tile label={t("stats.sessions")} value={String(data.sessions)} />
              <Tile label={t("stats.crashes")} value={String(data.crashes)} />
              <Tile label={t("stats.restarts")} value={String(data.relaunches)} />
            </div>
            {chart.length > 1 && (
              <div className="h-40" aria-label={t("stats.perDay")} role="img">
                <ResponsiveContainer width="100%" height="100%">
                  <BarChart data={chart} margin={{ top: 4, right: 4, bottom: 0, left: 4 }}>
                    <XAxis
                      dataKey="day"
                      tick={{ fill: "var(--fg-3)", fontSize: 11 }}
                      axisLine={false}
                      tickLine={false}
                    />
                    <Tooltip
                      cursor={{ fill: "var(--glass-hover)" }}
                      contentStyle={{
                        background: "var(--glass-fill-solid)",
                        border: "1px solid var(--glass-border)",
                        borderRadius: 8,
                      }}
                      formatter={(v) => [t("stats.hoursN", { n: Number(v) }), t("stats.playtime")]}
                    />
                    <Bar dataKey="hours" fill="var(--accent)" radius={[4, 4, 0, 0]} />
                  </BarChart>
                </ResponsiveContainer>
              </div>
            )}
            <div className="grid gap-5 lg:grid-cols-2">
              <div>
                <h3 className="mb-2 text-[13px] font-semibold text-fg-2">{t("stats.perAccount")}</h3>
                <table className="w-full text-sm">
                  <thead>
                    <tr className="text-left text-xs text-fg-3">
                      <th className="py-1 font-medium">{t("stats.account")}</th>
                      <th className="py-1 font-medium">{t("stats.playtime")}</th>
                      <th className="py-1 font-medium">{t("stats.sessions")}</th>
                      <th className="py-1 font-medium">CPU / RAM</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.accounts.map((a) => (
                      <tr key={a.accountId} className="border-t border-white/5">
                        <td className="max-w-[160px] truncate py-1.5 text-fg">{name(a.accountId)}</td>
                        <td className="py-1.5 tabular text-fg-2">{hours(a.seconds, t)}</td>
                        <td className="py-1.5 tabular text-fg-2">
                          {a.sessions}
                          {a.crashes > 0 && (
                            <span className="ml-1 text-danger">({t("stats.crashN", { n: a.crashes })})</span>
                          )}
                        </td>
                        <td className="py-1.5 tabular text-fg-2">
                          {a.avgCpu != null ? `${a.avgCpu}%` : "—"} /{" "}
                          {a.avgRamMb != null ? formatMb(a.avgRamMb) : "—"}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <div>
                <h3 className="mb-2 text-[13px] font-semibold text-fg-2">{t("stats.topGames")}</h3>
                {data.games.length === 0 ? (
                  <p className="text-sm text-fg-3">{t("stats.noGames")}</p>
                ) : (
                  <ul className="flex flex-col gap-1.5">
                    {data.games.map((g) => {
                      const top = data.games[0]?.seconds || 1;
                      return (
                        <li key={g.placeId} className="text-sm">
                          <div className="flex justify-between gap-3">
                            <span className="truncate text-fg">{g.name ?? `Place ${g.placeId}`}</span>
                            <span className="shrink-0 tabular text-fg-2">{hours(g.seconds, t)}</span>
                          </div>
                          <div className="mt-1 h-1.5 rounded-pill bg-glass">
                            <div
                              className="h-full rounded-pill bg-accent"
                              style={{ width: `${(g.seconds / top) * 100}%` }}
                            />
                          </div>
                        </li>
                      );
                    })}
                  </ul>
                )}
              </div>
            </div>
          </div>
        )}
      </GlassPanel>
    </motion.div>
  );
}
