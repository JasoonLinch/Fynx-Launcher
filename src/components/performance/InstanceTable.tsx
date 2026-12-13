import { Eraser, Gauge } from "lucide-react";
import { motion } from "motion/react";
import { useState } from "react";
import { AccountAvatar } from "@/components/accounts/AccountAvatar";
import { EmptyState } from "@/components/common/EmptyState";
import { GlassButton, GlassChip, GlassInput, GlassPanel, GlassSelect } from "@/components/glass";
import { useT } from "@/i18n";
import { formatMb, formatUptime } from "@/lib/format";
import { api, errorMessage } from "@/lib/tauri";
import { fadeUp } from "@/lib/motion";
import { accountName, useAccounts } from "@/stores/accounts";
import { useInstances } from "@/stores/instances";
import { toast } from "@/stores/toast";
import type { InstanceMetrics, PriorityLevel } from "@/types/models";

const PRIORITIES: PriorityLevel[] = ["idle", "below_normal", "normal", "above_normal", "high"];

/** Tabel instance berjalan: metrik live + prioritas, affinity & trim manual. */
export function InstanceTable() {
  const t = useT();
  const metrics = useInstances((s) => s.metrics);
  const rows = Object.values(metrics).sort((a, b) => b.cpu - a.cpu);

  if (rows.length === 0) {
    return <EmptyState icon={Gauge} title={t("performance.emptyTitle")} body={t("performance.emptyBody")} />;
  }
  return (
    <motion.div variants={fadeUp}>
      <GlassPanel className="p-2">
        <ul className="flex flex-col">
          {rows.map((m) => (
            <Row key={m.accountId} m={m} />
          ))}
        </ul>
      </GlassPanel>
    </motion.div>
  );
}

function Row({ m }: { m: InstanceMetrics }) {
  const t = useT();
  const acc = useAccounts((s) => s.accounts.find((a) => a.id === m.accountId));
  const [priority, setPriority] = useState<PriorityLevel | "">("");
  const [affinity, setAffinity] = useState("");
  const [committed, setCommitted] = useState("");
  const name = acc ? accountName(acc) : m.accountId;
  const fail = (err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err));

  const commitAffinity = () => {
    const v = affinity.trim();
    if (v === committed) return;
    const mask = v === "" ? null : Number(v.startsWith("0x") ? parseInt(v, 16) : v);
    if (mask !== null && (!Number.isSafeInteger(mask) || mask < 0)) {
      toast.error(t("performance.affinityInvalid"));
      return;
    }
    api
      .setAffinity(m.accountId, mask || null)
      .then(() => {
        setCommitted(v);
        toast.success(t("performance.affinitySet"));
      })
      .catch(fail);
  };

  return (
    <li className="flex flex-wrap items-center gap-x-5 gap-y-3 rounded-md px-3 py-3 hover:bg-glass">
      <div className="flex min-w-[180px] flex-1 items-center gap-3">
        {acc && <AccountAvatar account={acc} size={36} />}
        <div className="min-w-0">
          <p className="truncate text-sm font-semibold text-fg">{name}</p>
          <p className="tabular text-xs text-fg-3">
            PID {m.pid} · {formatUptime(m.uptimeSec)}
          </p>
        </div>
      </div>
      <dl className="tabular flex gap-5 text-xs">
        <Stat label="CPU" value={`${m.cpu.toFixed(1)}%`} />
        <Stat label="RAM" value={formatMb(m.ramMb)} />
        <Stat label="GPU" value={m.gpu === null ? "—" : `${m.gpu.toFixed(0)}%`} />
      </dl>
      <div className="flex min-w-[120px] flex-wrap gap-1.5">
        {m.capPct !== null && (
          <GlassChip tone="warning">{t("performance.capped", { n: m.capPct })}</GlassChip>
        )}
        {m.headless && <GlassChip>Headless</GlassChip>}
      </div>
      <div className="flex items-end gap-2">
        <GlassSelect
          label={t("performance.priority")}
          className="w-36"
          value={priority}
          onChange={(e) => {
            const level = e.target.value as PriorityLevel;
            setPriority(level);
            api
              .setPriority(m.accountId, level)
              .then(() => toast.success(t("toast.prioritySet")))
              .catch(fail);
          }}
        >
          <option value="" disabled>
            {t("performance.priorityAuto")}
          </option>
          {PRIORITIES.map((p) => (
            <option key={p} value={p}>
              {t(`priority.${p}`)}
            </option>
          ))}
        </GlassSelect>
        <GlassInput
          label={t("performance.affinity")}
          className="w-28"
          placeholder={t("performance.affinityAuto")}
          value={affinity}
          onChange={(e) => setAffinity(e.target.value)}
          onBlur={commitAffinity}
          onKeyDown={(e) => e.key === "Enter" && commitAffinity()}
        />
        <GlassButton
          size="icon"
          variant="ghost"
          aria-label={t("action.trim")}
          title={t("action.trim")}
          onClick={() =>
            api
              .trimMemory(m.accountId)
              .then(() => toast.success(t("toast.trimmed", { name })))
              .catch(fail)
          }
        >
          <Eraser size={16} aria-hidden />
        </GlassButton>
      </div>
    </li>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="w-16">
      <dt className="text-fg-3">{label}</dt>
      <dd className="text-sm font-semibold text-fg">{value}</dd>
    </div>
  );
}
