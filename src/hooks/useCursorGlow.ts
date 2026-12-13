import { useCallback, type PointerEvent } from "react";

/** Set `--mx/--my` pada elemen agar kilau `.glass-interactive` mengikuti kursor. */
export function useCursorGlow<T extends HTMLElement>() {
  return useCallback((e: PointerEvent<T>) => {
    const el = e.currentTarget;
    const rect = el.getBoundingClientRect();
    el.style.setProperty("--mx", `${e.clientX - rect.left}px`);
    el.style.setProperty("--my", `${e.clientY - rect.top}px`);
  }, []);
}
