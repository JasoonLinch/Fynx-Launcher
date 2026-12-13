import { Plus } from "lucide-react";
import { motion } from "motion/react";
import { useT } from "@/i18n";
import { cn } from "@/lib/cn";
import { fadeUp } from "@/lib/motion";

/** Kartu "Tambah akun" dengan border putus-putus (dashed glass). */
export function AddAccountCard({ onClick, compact }: { onClick: () => void; compact?: boolean }) {
  const t = useT();
  return (
    <motion.div layout="position" variants={fadeUp} className="flex min-w-0 flex-1">
      <button
        type="button"
        onClick={onClick}
        className={cn(
          "group flex w-full cursor-pointer items-center justify-center gap-3 rounded-lg border-[1.5px] border-dashed border-glass-border",
          "bg-glass/40 text-fg-2 transition-colors duration-200 hover:border-accent hover:bg-glass hover:text-fg",
          compact ? "h-14 flex-row" : "min-h-[260px] flex-col",
        )}
      >
        <span className="glass flex h-11 w-11 items-center justify-center rounded-pill text-accent-text transition-transform group-hover:scale-105">
          <Plus size={20} aria-hidden />
        </span>
        <span className="text-sm font-medium">{t("page.accounts.add")}</span>
      </button>
    </motion.div>
  );
}
