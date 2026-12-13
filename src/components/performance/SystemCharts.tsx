import { motion } from "motion/react";
import { Sparkline } from "@/components/metrics/Sparkline";
import { useT } from "@/i18n";
import { formatMb } from "@/lib/format";
import { fadeUp } from "@/lib/motion";
import { useInstances } from "@/stores/instances";

/** Grafik live sistem (ring buffer 5 menit): CPU, RAM, GPU. */
export function SystemCharts() {
  const t = useT();
  const history = useInstances((s) => s.systemHistory);
  const system = useInstances((s) => s.system);
  const total = system?.ramTotalMb ?? 0;
  return (
    <motion.section
      variants={fadeUp}
      aria-label={t("performance.system")}
      className="grid gap-3 md:grid-cols-3"
    >
      <Sparkline
        data={history}
        field="cpu"
        color="var(--accent)"
        label={t("performance.cpuSystem")}
        format={(v) => `${v.toFixed(1)}%`}
        max={100}
        heightClass="h-24"
      />
      <Sparkline
        data={history}
        field="ram"
        color="var(--purple)"
        label={total ? t("performance.ramOf", { total: formatMb(total) }) : "RAM"}
        format={formatMb}
        max={total || undefined}
        heightClass="h-24"
      />
      <Sparkline
        data={history}
        field="gpu"
        color="var(--success)"
        label={
          system?.gpuMemMb != null
            ? t("performance.gpuWithMem", { mem: formatMb(system.gpuMemMb) })
            : t("performance.gpu")
        }
        format={(v) => `${v.toFixed(0)}%`}
        max={100}
        heightClass="h-24"
      />
    </motion.section>
  );
}
