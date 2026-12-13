import type { LucideIcon } from "lucide-react";
import { motion } from "motion/react";
import type { ReactNode } from "react";
import { GlassChip, GlassPanel } from "@/components/glass";
import { fadeUp } from "@/lib/motion";

type Props = {
  icon: LucideIcon;
  title: string;
  body: string;
  badge?: string;
  actions?: ReactNode;
};

/** Empty state kaca: ikon, judul, deskripsi, dan aksi opsional. */
export function EmptyState({ icon: Icon, title, body, badge, actions }: Props) {
  return (
    <motion.div variants={fadeUp}>
      <GlassPanel interactive className="flex flex-col items-center px-8 py-14 text-center">
        <div className="glass glass-strong mb-5 flex h-16 w-16 items-center justify-center rounded-xl text-accent-text">
          <Icon size={28} strokeWidth={1.8} aria-hidden />
        </div>
        {badge && <GlassChip tone="accent">{badge}</GlassChip>}
        <h2 className="mt-3 text-lg font-semibold text-fg">{title}</h2>
        <p className="mt-2 max-w-[52ch] text-sm leading-relaxed text-fg-2">{body}</p>
        {actions && <div className="mt-6 flex flex-wrap justify-center gap-2">{actions}</div>}
      </GlassPanel>
    </motion.div>
  );
}
