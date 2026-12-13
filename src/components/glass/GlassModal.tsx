import { X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useId, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useFocusTrap } from "@/hooks/useFocusTrap";
import { cn } from "@/lib/cn";
import { spring } from "@/lib/motion";

type Props = {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  children: ReactNode;
  footer?: ReactNode;
  /** Lebar maksimum panel. */
  size?: "sm" | "md" | "lg";
  closeLabel?: string;
  /** role="alertdialog" untuk konfirmasi. */
  alert?: boolean;
};

const sizes = { sm: "max-w-[420px]", md: "max-w-[560px]", lg: "max-w-[720px]" };

function ModalPanel(props: Omit<Props, "open">) {
  const ref = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const descId = useId();
  useFocusTrap(ref, true);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        props.onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [props]);

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center p-6">
      <motion.div
        aria-hidden
        className="absolute inset-0 bg-black/45 backdrop-blur-[3px]"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0, transition: { duration: 0.15 } }}
        onClick={props.onClose}
      />
      <motion.div
        ref={ref}
        role={props.alert ? "alertdialog" : "dialog"}
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={props.description ? descId : undefined}
        tabIndex={-1}
        initial={{ opacity: 0, scale: 0.96, y: 8 }}
        animate={{ opacity: 1, scale: 1, y: 0, transition: spring }}
        exit={{ opacity: 0, scale: 0.97, transition: { duration: 0.14 } }}
        className={cn(
          "glass glass-strong relative flex max-h-[calc(100vh-48px)] w-full flex-col rounded-xl outline-none",
          sizes[props.size ?? "md"],
        )}
      >
        <header className="flex items-start gap-4 px-6 pt-5 pb-4">
          <div className="min-w-0 flex-1">
            <h2 id={titleId} className="text-[17px] font-semibold text-fg">
              {props.title}
            </h2>
            {props.description && (
              <p id={descId} className="mt-1 text-sm leading-relaxed text-fg-2">
                {props.description}
              </p>
            )}
          </div>
          <button
            type="button"
            aria-label={props.closeLabel ?? "Tutup"}
            onClick={props.onClose}
            className="-mr-2 flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-pill text-fg-2 hover:bg-glass-hover hover:text-fg"
          >
            <X size={17} aria-hidden />
          </button>
        </header>
        <div className="min-h-0 flex-1 overflow-y-auto px-6 pb-5">{props.children}</div>
        {props.footer && (
          <footer className="flex flex-wrap items-center justify-end gap-2 border-t border-glass-border px-6 py-4">
            {props.footer}
          </footer>
        )}
      </motion.div>
    </div>
  );
}

/** Dialog kaca modal dengan focus trap, Esc, dan klik latar untuk menutup. */
export function GlassModal({ open, ...rest }: Props) {
  return createPortal(<AnimatePresence>{open && <ModalPanel {...rest} />}</AnimatePresence>, document.body);
}
