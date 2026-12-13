import { useEffect } from "react";
import { NAV_ITEMS } from "@/app/routes";
import { useUi } from "@/stores/ui";

/** Ctrl+1 … Ctrl+8 berpindah halaman. */
export function usePageShortcuts() {
  const setPage = useUi((s) => s.setPage);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.altKey || e.shiftKey || e.metaKey) return;
      const idx = Number.parseInt(e.key, 10) - 1;
      const item = NAV_ITEMS[idx];
      if (item) {
        e.preventDefault();
        setPage(item.id);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setPage]);
}
