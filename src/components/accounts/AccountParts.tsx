import { Crown, EyeOff, Gamepad2, Gauge, KeyRound, Loader2 } from "lucide-react";
import { GlassChip } from "@/components/glass";
import { useT } from "@/i18n";
import { formatMb, formatUptime } from "@/lib/format";
import { useAccounts } from "@/stores/accounts";
import { useInstances, type InstanceStatus } from "@/stores/instances";
import type { Account, InstanceMetrics } from "@/types/models";

export type Live = { inst: InstanceStatus | undefined; metrics: InstanceMetrics | undefined };

export function useLive(id: string): Live {
  const inst = useInstances((s) => s.byAccount[id]);
  const metrics = useInstances((s) => s.metrics[id]);
  return { inst, metrics };
}

/** Uptime dari tick metrik; fallback ke startedAt sebelum tick pertama. */
export function uptimeOf(live: Live): number {
  if (live.metrics) return live.metrics.uptimeSec;
  if (live.inst?.status === "running") return (Date.now() - live.inst.startedAt) / 1000;
  return 0;
}

/** Badge status utama: Running / Launching / Login ulang. */
export function StatusBadge({ account, live }: { account: Account; live: Live }) {
  const t = useT();
  if (live.inst?.status === "launching") {
    return (
      <GlassChip
        tone="accent"
        icon={<Loader2 size={12} className="animate-spin motion-reduce:animate-none" />}
      >
        {live.inst.stage === "ticket" ? t("status.ticket") : t("status.opening")}
      </GlassChip>
    );
  }
  if (live.inst?.status === "running") {
    return (
      <GlassChip tone="success" dot="pulse">
        <span className="tabular">{t("status.runningFor", { time: formatUptime(uptimeOf(live)) })}</span>
      </GlassChip>
    );
  }
  if (account.cookieStatus === "expired") {
    return (
      <GlassChip tone="danger" icon={<KeyRound size={12} />}>
        {t("status.relogin")}
      </GlassChip>
    );
  }
  return null;
}

/** Badge sekunder: Headless / Capped. */
export function SecondaryBadges({ live }: { live: Live }) {
  const t = useT();
  if (live.inst?.status !== "running") return null;
  return (
    <>
      {live.inst.headless && (
        <GlassChip tone="purple" icon={<EyeOff size={12} />}>
          {t("status.headless")}
        </GlassChip>
      )}
      {live.metrics?.capPct != null && (
        <GlassChip tone="warning" icon={<Gauge size={12} />}>
          {t("status.capped", { n: live.metrics.capPct })}
        </GlassChip>
      )}
    </>
  );
}

export function MainChip() {
  return (
    <GlassChip tone="warning" icon={<Crown size={11} />} className="h-5 px-2 text-[10px] tracking-wide">
      MAIN
    </GlassChip>
  );
}

/** Chip game + group. */
export function TargetChips({ account, max = 2 }: { account: Account; max?: number }) {
  const t = useT();
  const groups = useAccounts((s) => s.groups);
  const mine = groups.filter((g) => account.groupIds.includes(g.id));
  const shown = mine.slice(0, max);
  return (
    <div className="flex min-w-0 flex-wrap gap-1.5">
      <GlassChip icon={<Gamepad2 size={12} />} className="max-w-[160px]">
        {account.gameName ?? (account.target ? t("target.custom") : t("target.none"))}
      </GlassChip>
      {shown.map((g) => (
        <GlassChip key={g.id} className="max-w-[110px]">
          <span
            aria-hidden
            className="mr-1 inline-block h-2 w-2 rounded-pill"
            style={{ background: g.color }}
          />
          {g.name}
        </GlassChip>
      ))}
      {mine.length > shown.length && <GlassChip>+{mine.length - shown.length}</GlassChip>}
    </div>
  );
}

/** "CPU 12% · RAM 820 MB · GPU 6%" atau "● Tidak berjalan". */
export function MetricsLine({ live }: { live: Live }) {
  const t = useT();
  if (live.inst?.status === "running" && live.metrics) {
    const m = live.metrics;
    return (
      <p className="tabular truncate text-xs text-fg-2">
        CPU <b className="font-semibold text-fg">{m.cpu.toFixed(0)}%</b> · RAM{" "}
        <b className="font-semibold text-fg">{formatMb(m.ramMb)}</b> · GPU{" "}
        <b className="font-semibold text-fg">{m.gpu === null ? "—" : `${m.gpu.toFixed(0)}%`}</b>
      </p>
    );
  }
  if (live.inst?.status === "running") {
    return <p className="text-xs text-fg-3">{t("status.measuring")}</p>;
  }
  return (
    <p className="flex items-center gap-1.5 text-xs text-fg-3">
      <span aria-hidden className="h-1.5 w-1.5 rounded-pill bg-current" />
      {live.inst?.status === "launching" ? t("status.launching") : t("status.notRunning")}
    </p>
  );
}
