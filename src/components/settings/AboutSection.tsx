import { Info } from "lucide-react";
import { motion } from "motion/react";
import { GlassChip, GlassPanel } from "@/components/glass";
import { APP_CONFIG } from "@/config/app";
import { useT } from "@/i18n";
import { fadeUp } from "@/lib/motion";

/** Settings → Tentang: versi, disclaimer, credits (spec §15). */
export function AboutSection() {
  const t = useT();
  return (
    <motion.div variants={fadeUp} id="setting-about">
      <GlassPanel className="p-6">
        <div className="flex flex-wrap items-center gap-3">
          <Info size={18} className="text-accent-text" aria-hidden />
          <h2 className="text-base font-semibold text-fg">{t("about.title")}</h2>
          <GlassChip tone="accent">
            {APP_CONFIG.name} v{APP_CONFIG.version}
          </GlassChip>
        </div>
        <div className="mt-4 flex max-w-3xl flex-col gap-2 text-sm leading-relaxed text-fg-2">
          <p>{t("about.disclaimer")}</p>
          <p>{t("about.risk")}</p>
          <p>{t("about.gpu")}</p>
          <p className="text-fg-3">{t("about.credits")}</p>
        </div>
      </GlassPanel>
    </motion.div>
  );
}
