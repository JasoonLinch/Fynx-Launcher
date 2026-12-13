import { create } from "zustand";
import { api } from "@/lib/tauri";
import type { LogEntry } from "@/types/models";

const MAX = 5000;

type LogsState = {
  entries: LogEntry[];
  loaded: boolean;
  /** Ambil isi ring buffer backend (sekali saat halaman Logs pertama dibuka). */
  load: () => Promise<void>;
  push: (e: LogEntry) => void;
  clear: () => void;
};

export const useLogs = create<LogsState>()((set, get) => ({
  entries: [],
  loaded: false,
  load: async () => {
    if (get().loaded) return;
    const list = await api.getLogs({ limit: MAX });
    // Gabungkan dengan entri live yang mungkin sudah masuk duluan (urut id).
    const seen = new Set(list.map((e) => e.id));
    const merged = [...list, ...get().entries.filter((e) => !seen.has(e.id))].sort((a, b) => a.id - b.id);
    set({ entries: merged.slice(-MAX), loaded: true });
  },
  push: (e) =>
    set((s) => {
      // Sebelum halaman Logs dibuka cukup simpan sedikit (hemat memori).
      if (!s.loaded && s.entries.length >= 200) return { entries: [...s.entries.slice(1), e] };
      const next = s.entries.length >= MAX ? s.entries.slice(1) : s.entries.slice();
      next.push(e);
      return { entries: next };
    }),
  clear: () => set({ entries: [] }),
}));
