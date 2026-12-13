import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

type Props = {
  label: string;
  /** Teks tambahan kecil, mis. shortcut keyboard. */
  hint?: string;
  children: ReactNode;
  disabled?: boolean;
  delay?: number;
};

type Pos = { x: number; y: number };

/**
 * Tooltip kaca yang muncul saat hover atau fokus keyboard, dirender di portal
 * agar tidak terpotong `overflow: hidden` milik panel kaca.
 * Bersifat visual saja — elemen pemicu wajib punya `aria-label` sendiri.
 */
export function GlassTooltip({ label, hint, children, disabled, delay = 350 }: Props) {
  const anchor = useRef<HTMLSpanElement>(null);
  const timer = useRef<number | undefined>(undefined);
  const [pos, setPos] = useState<Pos | null>(null);

  const show = () => {
    if (disabled) return;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      const rect = anchor.current?.getBoundingClientRect();
      if (rect) setPos({ x: rect.left + rect.width / 2, y: rect.bottom + 8 });
    }, delay);
  };
  const hide = () => {
    window.clearTimeout(timer.current);
    setPos(null);
  };

  useEffect(() => {
    if (!pos) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && hide();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pos]);

  useEffect(() => () => window.clearTimeout(timer.current), []);

  return (
    <span
      ref={anchor}
      className="inline-flex"
      onPointerEnter={show}
      onPointerLeave={hide}
      onPointerDown={hide}
      onFocus={show}
      onBlur={hide}
    >
      {children}
      {createPortal(
        <AnimatePresence>
          {pos && !disabled && (
            <motion.div
              aria-hidden
              initial={{ opacity: 0, y: -4, scale: 0.96 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, transition: { duration: 0.1 } }}
              transition={{ duration: 0.16, ease: "easeOut" }}
              style={{ left: pos.x, top: pos.y }}
              className="glass glass-strong pointer-events-none fixed z-50 -translate-x-1/2 rounded-sm px-2.5 py-1.5 text-xs font-medium whitespace-nowrap text-fg"
            >
              {label}
              {hint && <span className="ml-2 font-mono text-[11px] text-fg-3">{hint}</span>}
            </motion.div>
          )}
        </AnimatePresence>,
        document.body,
      )}
    </span>
  );
}
