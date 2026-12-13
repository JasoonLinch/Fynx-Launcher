import { EyeOff, Gamepad2, Gauge, Layers, Play, Square, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";
import { GlassButton } from "@/components/glass";
import { useT } from "@/i18n";
import { spring } from "@/lib/motion";
import { useAccounts } from "@/stores/accounts";
import { BulkModal, type BulkKind } from "./BulkModal";
import type { AccountActions } from "./useAccountActions";

/** Bar aksi massal yang muncul saat ada akun terpilih (Ctrl/Shift+klik). */
export function SelectionBar({ actions }: { actions: AccountActions }) {
  const t = useT();
  const selected = useAccounts((s) => s.selected);
  const accounts = useAccounts((s) => s.accounts);
  const clear = useAccounts((s) => s.clearSelection);
  const [bulk, setBulk] = useState<BulkKind | null>(null);
  const picked = accounts.filter((a) => selected.includes(a.id));

  return (
    <>
      <AnimatePresence>
        {picked.length > 0 && (
          <motion.div
            role="toolbar"
            aria-label={t("bulk.toolbar")}
            initial={{ opacity: 0, y: 24, x: "-50%" }}
            animate={{ opacity: 1, y: 0, x: "-50%", transition: spring }}
            exit={{ opacity: 0, y: 24, x: "-50%", transition: { duration: 0.15 } }}
            className="glass glass-strong fixed bottom-5 left-1/2 z-40 flex items-center gap-1.5 rounded-pill py-1.5 pr-1.5 pl-4"
          >
            <span
              className="tabular mr-2 text-[13px] font-semibold whitespace-nowrap text-fg"
              aria-live="polite"
            >
              {t("bulk.selected", { n: picked.length })}
            </span>
            <GlassButton size="sm" variant="primary" onClick={() => picked.forEach(actions.start)}>
              <Play size={13} aria-hidden />
              {t("action.start")}
            </GlassButton>
            <GlassButton size="sm" onClick={() => picked.forEach(actions.stop)}>
              <Square size={13} aria-hidden />
              {t("action.stop")}
            </GlassButton>
            <GlassButton size="sm" variant="ghost" onClick={() => setBulk("game")}>
              <Gamepad2 size={14} aria-hidden />
              {t("bulk.setGame")}
            </GlassButton>
            <GlassButton size="sm" variant="ghost" onClick={() => setBulk("group")}>
              <Layers size={14} aria-hidden />
              {t("bulk.setGroup")}
            </GlassButton>
            <GlassButton size="sm" variant="ghost" onClick={() => setBulk("profile")}>
              <Gauge size={14} aria-hidden />
              {t("bulk.setProfile")}
            </GlassButton>
            <GlassButton
              size="sm"
              variant="ghost"
              onClick={() => picked.forEach((a) => actions.setHeadless(a, true))}
            >
              <EyeOff size={14} aria-hidden />
              Headless
            </GlassButton>
            <GlassButton size="icon" variant="ghost" aria-label={t("bulk.clear")} onClick={clear}>
              <X size={16} aria-hidden />
            </GlassButton>
          </motion.div>
        )}
      </AnimatePresence>
      <BulkModal kind={bulk} accounts={picked} onClose={() => setBulk(null)} />
    </>
  );
}
