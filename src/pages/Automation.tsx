import { motion } from "motion/react";
import { AntiAfkPanel } from "@/components/automation/AntiAfkPanel";
import { LaunchPanel } from "@/components/automation/LaunchPanel";
import { LayoutPanel, WindowExtrasPanel } from "@/components/automation/LayoutPanel";
import { SchedulePanel } from "@/components/automation/SchedulePanel";
import { TrackingPanel } from "@/components/automation/TrackingPanel";
import { PageHeader } from "@/components/layout/PageHeader";
import { useT } from "@/i18n";
import { staggerContainer } from "@/lib/motion";
import { useAutomation } from "@/stores/automation";

/** Anti-AFK, layout jendela, thumbnail, tracking Discord, scheduler, jeda launch & auto-relaunch. */
export default function AutomationPage() {
  const t = useT();
  const s = useAutomation((st) => st.settings);
  return (
    <>
      <PageHeader title={t("page.automation.title")} subtitle={t("page.automation.subtitle")} />
      {s === null ? (
        <div className="flex flex-col gap-4" aria-hidden>
          {[0, 1, 2].map((i) => (
            <div key={i} className="glass h-40 animate-pulse rounded-xl" />
          ))}
        </div>
      ) : (
        <motion.div
          variants={staggerContainer}
          initial="hidden"
          animate="show"
          className="flex flex-col gap-4 pb-8"
        >
          <AntiAfkPanel s={s} />
          <LayoutPanel s={s} />
          <WindowExtrasPanel s={s} />
          <TrackingPanel key={s.webhookUrl ?? ""} s={s} />
          <SchedulePanel />
          <LaunchPanel />
        </motion.div>
      )}
    </>
  );
}
