import { X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useFocusTrap } from "@/hooks/useFocusTrap";
import { spring } from "@/lib/motion";

type Props = {
  open: boolean;
  onClose: () => void;
  label: string;
  header: ReactNode;
  children: ReactNode;
  closeLabel?: string;
};

function DrawerPanel({ onClose, label, header, children, closeLabel }: Omit<Props, "open">) {
  const ref = useRef<HTMLElement>(null);
  useFocusTrap(ref, true);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="fixed inset-0 z-50" style={{ top: "var(--titlebar-h)" }}>
      <motion.div
        aria-hidden
        className="absolute inset-0 bg-black/25"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        onClick={onClose}
      />
      <motion.aside
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-label={label}
        tabIndex={-1}
        initial={{ x: "100%", opacity: 0.6 }}
        animate={{ x: 0, opacity: 1, transition: spring }}
        exit={{ x: "100%", opacity: 0, transition: { duration: 0.18, ease: "easeIn" } }}
        className="glass glass-strong absolute top-2 right-2 bottom-2 flex w-[440px] max-w-[calc(100vw-16px)] flex-col rounded-xl outline-none"
      >
        <div className="flex items-start gap-3 border-b border-glass-border p-5">
          <div className="min-w-0 flex-1">{header}</div>
          <button
            type="button"
            aria-label={closeLabel ?? "Tutup"}
            onClick={onClose}
            className="flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-pill text-fg-2 hover:bg-glass-hover hover:text-fg"
          >
            <X size={17} aria-hidden />
          </button>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto p-5">{children}</div>
      </motion.aside>
    </div>
  );
}

/** Panel samping kanan (detail akun). */
export function GlassDrawer({ open, ...rest }: Props) {
  return createPortal(<AnimatePresence>{open && <DrawerPanel {...rest} />}</AnimatePresence>, document.body);
}
