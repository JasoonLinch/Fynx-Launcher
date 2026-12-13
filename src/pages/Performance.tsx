import { motion } from "motion/react";
import { useEffect } from "react";
import { PageHeader } from "@/components/layout/PageHeader";
import { BandwidthPanel } from "@/components/performance/BandwidthPanel";
import { GovernorPanel } from "@/components/performance/GovernorPanel";
import { InstanceTable } from "@/components/performance/InstanceTable";
import { StatsPanel } from "@/components/performance/StatsPanel";
import { SystemCharts } from "@/components/performance/SystemCharts";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/tauri";
import { staggerContainer } from "@/lib/motion";
import { useGovernor } from "@/stores/governor";
import { toast } from "@/stores/toast";

/** Monitoring live (sistem & per instance) + Resource Governor + batas bandwidth. */
export default function PerformancePage() {
  const t = useT();

  useEffect(() => {
    useGovernor
      .getState()
      .load()
      .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)));
  }, [t]);

  return (
    <>
      <PageHeader title={t("page.performance.title")} subtitle={t("page.performance.subtitle")} />
      <motion.div
        variants={staggerContainer}
        initial="hidden"
        animate="show"
        className="flex flex-col gap-4 pb-8"
      >
        <SystemCharts />
        <h2 className="mt-2 text-sm font-semibold text-fg-2">{t("performance.instances")}</h2>
        <InstanceTable />
        <div id="perf-governor">
          <GovernorPanel />
        </div>
        <div id="perf-bandwidth">
          <BandwidthPanel />
        </div>
        <div id="perf-stats">
          <StatsPanel />
        </div>
      </motion.div>
    </>
  );
}
