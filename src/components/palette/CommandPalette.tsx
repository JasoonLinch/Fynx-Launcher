import { Search } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { useFocusTrap } from "@/hooks/useFocusTrap";
import { useT, type TKey } from "@/i18n";
import { cn } from "@/lib/cn";
import { useGames } from "@/stores/games";
import { score, usePaletteItems, type PaletteItem } from "./usePaletteItems";

const GROUP_ORDER: PaletteItem["group"][] = ["pages", "accounts", "games", "settings", "actions"];
const MAX = 40;

/** Command palette Ctrl+K (spec §12.8): akun, game, halaman, setting, aksi. */
export function CommandPalette() {
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setOpen((o) => !o);
      }
    };
    const onOpen = () => setOpen(true);
    window.addEventListener("keydown", onKey);
    window.addEventListener("fynx:palette", onOpen);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("fynx:palette", onOpen);
    };
  }, []);

  useEffect(() => {
    // Favorit game dimuat saat palet dibuka pertama kali.
    if (open && useGames.getState().favorites.length === 0) {
      void useGames
        .getState()
        .loadFavorites()
        .catch(() => undefined);
    }
  }, [open]);

  return <AnimatePresence>{open && <Palette onClose={() => setOpen(false)} />}</AnimatePresence>;
}

function Palette({ onClose }: { onClose: () => void }) {
  const t = useT();
  const all = usePaletteItems();
  const [q, setQ] = useState("");
  const [active, setActive] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLUListElement>(null);
  useFocusTrap(box, true);

  const results = useMemo(() => {
    const scored = all
      .map((it) => ({ it, s: score(it, q) }))
      .filter((x) => x.s > 0)
      // Tanpa query: sembunyikan aksi per akun agar daftar tetap ringkas.
      .filter((x) => q.trim() !== "" || !x.it.id.startsWith("start:"));
    scored.sort((a, b) => b.s - a.s || GROUP_ORDER.indexOf(a.it.group) - GROUP_ORDER.indexOf(b.it.group));
    const top = scored.slice(0, MAX).map((x) => x.it);
    // Tampilkan berkelompok, urutan grup mengikuti skor terbaik di grup itu.
    const groups: PaletteItem["group"][] = [];
    for (const it of top) if (!groups.includes(it.group)) groups.push(it.group);
    return groups.flatMap((g) => top.filter((it) => it.group === g));
  }, [all, q]);

  const choose = (it: PaletteItem | undefined) => {
    if (!it) return;
    onClose();
    it.run();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setActive((i) => Math.min(results.length - 1, i + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActive((i) => Math.max(0, i - 1));
    } else if (e.key === "Enter") {
      e.preventDefault();
      choose(results[active]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    }
  };

  useEffect(() => {
    list.current?.querySelector(`[data-index="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [active]);

  let lastGroup: string | null = null;
  return (
    <motion.div
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/40 pt-[12vh]"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.12 }}
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <motion.div
        ref={box}
        role="dialog"
        aria-modal="true"
        aria-label={t("palette.title")}
        className="glass glass-strong w-[min(640px,92vw)] overflow-hidden rounded-xl shadow-2xl"
        initial={{ opacity: 0, y: -8, scale: 0.98 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        exit={{ opacity: 0, y: -6, scale: 0.98 }}
        transition={{ duration: 0.16, ease: "easeOut" }}
        onKeyDown={onKeyDown}
      >
        <div className="flex items-center gap-3 border-b border-glass-border px-4">
          <Search size={17} className="text-fg-3" aria-hidden />
          <input
            autoFocus
            role="combobox"
            aria-expanded="true"
            aria-controls="palette-list"
            aria-activedescendant={results[active] ? `palette-${results[active].id}` : undefined}
            aria-label={t("palette.title")}
            placeholder={t("palette.placeholder")}
            value={q}
            onChange={(e) => {
              setQ(e.target.value);
              setActive(0);
            }}
            className="h-13 min-w-0 flex-1 bg-transparent text-[15px] text-fg outline-none placeholder:text-fg-3"
          />
          <kbd className="rounded border border-glass-border px-1.5 py-0.5 text-[11px] text-fg-3">Esc</kbd>
        </div>
        <ul id="palette-list" ref={list} role="listbox" className="max-h-[52vh] overflow-y-auto p-2">
          {results.length === 0 && (
            <li className="px-3 py-8 text-center text-sm text-fg-3">{t("palette.noResults")}</li>
          )}
          {results.map((it, i) => {
            const header = it.group !== lastGroup;
            lastGroup = it.group;
            const Icon = it.icon;
            return (
              <li key={it.id} role="presentation">
                {header && (
                  <p className="px-3 pt-2 pb-1 text-[11px] font-semibold tracking-wide text-fg-3 uppercase">
                    {t(`palette.group.${it.group}` as TKey)}
                  </p>
                )}
                <div
                  id={`palette-${it.id}`}
                  role="option"
                  aria-selected={i === active}
                  data-index={i}
                  onMouseMove={() => i !== active && setActive(i)}
                  onClick={() => choose(it)}
                  className={cn(
                    "flex cursor-pointer items-center gap-3 rounded-md px-3 py-2 text-sm",
                    i === active ? "bg-glass-strong text-fg" : "text-fg-2",
                  )}
                >
                  <Icon size={15} className={i === active ? "text-accent-text" : "text-fg-3"} aria-hidden />
                  <span className="min-w-0 flex-1 truncate">{it.label}</span>
                  {it.hint && <span className="shrink-0 text-xs text-fg-3">{it.hint}</span>}
                </div>
              </li>
            );
          })}
        </ul>
      </motion.div>
    </motion.div>
  );
}
