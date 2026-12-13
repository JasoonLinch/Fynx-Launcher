import { Check, ChevronRight } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { cn } from "@/lib/cn";

export type MenuAction = {
  type?: "item";
  id: string;
  label: string;
  icon?: ReactNode;
  hint?: string;
  danger?: boolean;
  disabled?: boolean;
  /** Item radio/checkbox: tampilkan tanda centang. */
  checked?: boolean;
  onSelect?: () => void;
  submenu?: MenuEntry[];
};
export type MenuSeparator = { type: "separator"; id: string };
export type MenuLabel = { type: "label"; id: string; label: string };
export type MenuEntry = MenuAction | MenuSeparator | MenuLabel;

type Point = { x: number; y: number };

type Props = {
  open: boolean;
  /** Posisi kursor (context menu) atau titik kiri-bawah tombol pemicu. */
  at: Point | null;
  entries: MenuEntry[];
  onClose: () => void;
  label: string;
};

const isAction = (e: MenuEntry): e is MenuAction => e.type === undefined || e.type === "item";

function MenuList({
  entries,
  at,
  onClose,
  label,
  depth,
  onBack,
}: {
  entries: MenuEntry[];
  at: Point;
  onClose: () => void;
  label: string;
  depth: number;
  onBack?: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<Point>(at);
  const actions = entries.map((e, i) => (isAction(e) && !e.disabled ? i : -1)).filter((i) => i >= 0);
  // Submenu langsung menyorot item pertama (dibuka dari keyboard/hover).
  const [active, setActive] = useState(() => (depth > 0 ? (actions[0] ?? -1) : -1));
  const [sub, setSub] = useState<{ index: number; at: Point } | null>(null);

  // Jaga menu tetap di dalam viewport.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const pad = 8;
    setPos({
      x: Math.max(pad, Math.min(at.x, window.innerWidth - r.width - pad)),
      y: Math.max(pad, Math.min(at.y, window.innerHeight - r.height - pad)),
    });
  }, [at]);

  useEffect(() => {
    ref.current?.focus({ preventScroll: true });
  }, []);

  const openSub = (index: number) => {
    const el = ref.current?.querySelector<HTMLElement>(`[data-index="${index}"]`);
    const r = el?.getBoundingClientRect();
    if (r) setSub({ index, at: { x: r.right + 4, y: r.top - 5 } });
  };

  const activate = (index: number) => {
    const entry = entries[index];
    if (!entry || !isAction(entry) || entry.disabled) return;
    if (entry.submenu) {
      openSub(index);
      return;
    }
    onClose();
    entry.onSelect?.();
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (sub) return;
    const pos = actions.indexOf(active);
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        setActive(actions[(pos + 1) % actions.length] ?? -1);
        break;
      case "ArrowUp":
        e.preventDefault();
        setActive(actions[(pos - 1 + actions.length) % actions.length] ?? -1);
        break;
      case "Home":
        e.preventDefault();
        setActive(actions[0] ?? -1);
        break;
      case "End":
        e.preventDefault();
        setActive(actions[actions.length - 1] ?? -1);
        break;
      case "Enter":
      case " ":
        e.preventDefault();
        activate(active);
        break;
      case "ArrowRight": {
        const entry = entries[active];
        if (entry && isAction(entry) && entry.submenu) {
          e.preventDefault();
          openSub(active);
        }
        break;
      }
      case "ArrowLeft":
        if (onBack) {
          e.preventDefault();
          onBack();
        }
        break;
      case "Escape":
        e.preventDefault();
        e.stopPropagation();
        if (onBack) onBack();
        else onClose();
        break;
      case "Tab":
        e.preventDefault();
        onClose();
        break;
    }
  };

  const subEntry = sub ? entries[sub.index] : undefined;

  return (
    <>
      <motion.div
        ref={ref}
        role="menu"
        aria-label={label}
        tabIndex={-1}
        onKeyDown={onKeyDown}
        initial={{ opacity: 0, scale: 0.96 }}
        animate={{ opacity: 1, scale: 1 }}
        transition={{ duration: 0.12, ease: "easeOut" }}
        style={{ left: pos.x, top: pos.y, transformOrigin: "top left" }}
        className="glass glass-strong fixed z-[70] min-w-[210px] rounded-md p-1.5 outline-none"
      >
        {entries.map((entry, i) => {
          if (entry.type === "separator") {
            return <div key={entry.id} role="separator" className="mx-2 my-1 h-px bg-glass-border" />;
          }
          if (entry.type === "label") {
            return (
              <div
                key={entry.id}
                className="px-2.5 pt-2 pb-1 text-[11px] font-semibold tracking-wide text-fg-3 uppercase"
              >
                {entry.label}
              </div>
            );
          }
          const hasCheck = entry.checked !== undefined;
          return (
            <div
              key={entry.id}
              data-index={i}
              role={hasCheck ? "menuitemradio" : "menuitem"}
              aria-checked={hasCheck ? entry.checked : undefined}
              aria-disabled={entry.disabled || undefined}
              aria-haspopup={entry.submenu ? "menu" : undefined}
              aria-expanded={entry.submenu ? sub?.index === i : undefined}
              onPointerEnter={() => {
                setActive(entry.disabled ? -1 : i);
                if (entry.submenu && !entry.disabled) openSub(i);
                else setSub(null);
              }}
              onClick={() => activate(i)}
              className={cn(
                "flex h-8 cursor-pointer items-center gap-2.5 rounded-sm px-2.5 text-[13px]",
                entry.danger ? "text-danger" : "text-fg",
                active === i && "bg-glass-hover",
                entry.disabled && "cursor-default opacity-40",
              )}
            >
              <span aria-hidden className="flex w-4 shrink-0 justify-center text-fg-2">
                {hasCheck ? entry.checked && <Check size={14} /> : entry.icon}
              </span>
              <span className="flex-1 whitespace-nowrap">{entry.label}</span>
              {entry.hint && <span className="font-mono text-[11px] text-fg-3">{entry.hint}</span>}
              {entry.submenu && <ChevronRight size={14} aria-hidden className="text-fg-3" />}
            </div>
          );
        })}
      </motion.div>
      {sub && subEntry && isAction(subEntry) && subEntry.submenu && (
        <MenuList
          entries={subEntry.submenu}
          at={sub.at}
          onClose={onClose}
          label={subEntry.label}
          depth={depth + 1}
          onBack={() => {
            setSub(null);
            ref.current?.focus({ preventScroll: true });
          }}
        />
      )}
    </>
  );
}

/** Context menu / dropdown kaca dengan navigasi keyboard dan submenu. */
export function GlassMenu({ open, at, entries, onClose, label }: Props) {
  useEffect(() => {
    if (!open) return;
    // Kembalikan fokus ke pemicu saat menu ditutup.
    const previous = document.activeElement as HTMLElement | null;
    const onPointer = (e: PointerEvent) => {
      if (!(e.target as HTMLElement).closest('[role="menu"]')) onClose();
    };
    const onBlur = () => onClose();
    window.addEventListener("pointerdown", onPointer, true);
    window.addEventListener("blur", onBlur);
    window.addEventListener("resize", onBlur);
    return () => {
      window.removeEventListener("pointerdown", onPointer, true);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("resize", onBlur);
      previous?.focus?.({ preventScroll: true });
    };
  }, [open, onClose]);

  if (!open || !at) return null;
  return createPortal(
    <MenuList entries={entries} at={at} onClose={onClose} label={label} depth={0} />,
    document.body,
  );
}
