import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { ThemePresetId } from "@/config/themes";
import type { WindowEffect } from "@/lib/tauri";

export type PageId =
  "accounts" | "groups" | "games" | "mixer" | "performance" | "automation" | "logs" | "settings";

export type ThemeMode = "dark" | "light" | "auto";
export type Lang = "id" | "en";
export type ViewMode = "cards" | "compact";

type UiState = {
  page: PageId;
  themeMode: ThemeMode;
  themePreset: ThemePresetId;
  lang: Lang;
  reduceTransparency: boolean;
  viewMode: ViewMode;
  /** Tiruan sampai Fase 7. */
  antiAfk: boolean;
  antiAfkDisclaimerSeen: boolean;
  headlessAll: boolean;
  windowEffect: WindowEffect;
  setPage: (page: PageId) => void;
  setThemeMode: (mode: ThemeMode) => void;
  setThemePreset: (id: ThemePresetId) => void;
  setLang: (lang: Lang) => void;
  setReduceTransparency: (on: boolean) => void;
  setViewMode: (mode: ViewMode) => void;
  setAntiAfk: (on: boolean) => void;
  markAntiAfkDisclaimerSeen: () => void;
  setHeadlessAll: (on: boolean) => void;
  setWindowEffect: (effect: WindowEffect) => void;
};

// Fase 1: preferensi disimpan di localStorage; pindah ke tabel `settings` SQLite di Fase 2.
export const useUi = create<UiState>()(
  persist(
    (set) => ({
      page: "accounts",
      themeMode: "dark",
      themePreset: "graphite",
      lang: "id",
      reduceTransparency: false,
      viewMode: "cards",
      antiAfk: false,
      antiAfkDisclaimerSeen: false,
      headlessAll: false,
      windowEffect: "none",
      setPage: (page) => set({ page }),
      setThemeMode: (themeMode) => set({ themeMode }),
      setThemePreset: (themePreset) => set({ themePreset }),
      setLang: (lang) => set({ lang }),
      setReduceTransparency: (reduceTransparency) => set({ reduceTransparency }),
      setViewMode: (viewMode) => set({ viewMode }),
      setAntiAfk: (antiAfk) => set({ antiAfk }),
      markAntiAfkDisclaimerSeen: () => set({ antiAfkDisclaimerSeen: true }),
      setHeadlessAll: (headlessAll) => set({ headlessAll }),
      setWindowEffect: (windowEffect) => set({ windowEffect }),
    }),
    {
      name: "prism-ui",
      version: 1,
      partialize: (s) => ({
        themeMode: s.themeMode,
        themePreset: s.themePreset,
        lang: s.lang,
        reduceTransparency: s.reduceTransparency,
        viewMode: s.viewMode,
        antiAfkDisclaimerSeen: s.antiAfkDisclaimerSeen,
      }),
    },
  ),
);
