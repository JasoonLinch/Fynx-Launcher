import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { createPortal } from "react-dom";
import { cn } from "@/lib/cn";
import { spring } from "@/lib/motion";
import { useToasts, type ToastTone } from "@/stores/toast";

const icons: Record<ToastTone, typeof Info> = {
  info: Info,
  success: CircleCheck,
  warning: TriangleAlert,
  danger: CircleAlert,
};
const tones: Record<ToastTone, string> = {
  info: "text-accent-text",
  success: "text-success",
  warning: "text-warning",
  danger: "text-danger",
};

/** Toast kaca kanan bawah, hilang otomatis setelah 4 dtk (spec §12.10). */
export function GlassToastViewport() {
  const toasts = useToasts((s) => s.toasts);
  const dismiss = useToasts((s) => s.dismiss);
  return createPortal(
    <div
      role="region"
      aria-label="Notifikasi"
      aria-live="polite"
      className="pointer-events-none fixed right-4 bottom-4 z-[80] flex w-[360px] flex-col gap-2"
    >
      <AnimatePresence initial={false}>
        {toasts.map((t) => {
          const Icon = icons[t.tone];
          return (
            <motion.div
              key={t.id}
              layout
              role={t.tone === "danger" ? "alert" : "status"}
              initial={{ opacity: 0, y: 12, scale: 0.96 }}
              animate={{ opacity: 1, y: 0, scale: 1, transition: spring }}
              exit={{ opacity: 0, x: 24, transition: { duration: 0.15 } }}
              className="glass glass-strong pointer-events-auto flex items-start gap-3 rounded-md p-3.5"
            >
              <Icon size={18} aria-hidden className={cn("mt-0.5 shrink-0", tones[t.tone])} />
              <div className="min-w-0 flex-1">
                <p className="text-[13px] font-semibold text-fg">{t.title}</p>
                {t.body && <p className="mt-0.5 text-xs leading-relaxed break-words text-fg-2">{t.body}</p>}
              </div>
              <button
                type="button"
                aria-label="Tutup notifikasi"
                onClick={() => dismiss(t.id)}
                className="flex h-6 w-6 shrink-0 cursor-pointer items-center justify-center rounded-pill text-fg-3 hover:bg-glass-hover hover:text-fg"
              >
                <X size={14} aria-hidden />
              </button>
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>,
    document.body,
  );
}
