import { motion } from "motion/react";
import { PageHeader } from "@/components/layout/PageHeader";
import { AboutSection } from "@/components/settings/AboutSection";
import { AppearanceSection } from "@/components/settings/AppearanceSection";
import { GeneralSection } from "@/components/settings/GeneralSection";
import { GraphicsSection } from "@/components/settings/GraphicsSection";
import { RobloxSection } from "@/components/settings/RobloxSection";
import { SecuritySection } from "@/components/settings/SecuritySection";
import { useT } from "@/i18n";
import { staggerContainer } from "@/lib/motion";

export default function SettingsPage() {
  const t = useT();
  return (
    <>
      <PageHeader title={t("page.settings.title")} subtitle={t("page.settings.subtitle")} />
      <motion.div
        variants={staggerContainer}
        initial="hidden"
        animate="show"
        className="flex flex-col gap-4 pb-8"
      >
        <GeneralSection />
        <div id="setting-appearance">
          <AppearanceSection />
        </div>
        <div id="setting-roblox">
          <RobloxSection />
        </div>
        <div id="setting-graphics">
          <GraphicsSection />
        </div>
        <div id="setting-security">
          <SecuritySection />
        </div>
        <AboutSection />
      </motion.div>
    </>
  );
}
