import { create } from "zustand";
import { api, errorMessage } from "@/lib/tauri";
import type { LaunchSettings, MultiRobloxStatus, RobloxInstall } from "@/types/models";

type RobloxState = {
  installs: RobloxInstall[] | null;
  scanning: boolean;
  scanError: string | null;
  settings: LaunchSettings | null;
  status: MultiRobloxStatus | null;
  /** Dialog "Roblox sudah berjalan" saat Multi Roblox tidak bisa aktif. */
  blockedOpen: boolean;
  scan: () => Promise<void>;
  loadSettings: () => Promise<void>;
  loadStatus: () => Promise<MultiRobloxStatus | null>;
  setMulti: (on: boolean) => Promise<MultiRobloxStatus>;
  selectInstall: (root: string | "auto") => Promise<void>;
  setDelay: (ms: number) => Promise<void>;
  setBlockedOpen: (open: boolean) => void;
};

/** Settings → Roblox: install, Multi Roblox, jeda launch. */
export const useRoblox = create<RobloxState>()((set) => ({
  installs: null,
  scanning: false,
  scanError: null,
  settings: null,
  status: null,
  blockedOpen: false,

  scan: async () => {
    set({ scanning: true, scanError: null });
    try {
      set({ installs: await api.listRobloxInstalls() });
    } catch (err) {
      set({ scanError: errorMessage(err) });
    } finally {
      set({ scanning: false });
    }
  },
  loadSettings: async () => set({ settings: await api.getLaunchSettings() }),
  loadStatus: async () => {
    try {
      const status = await api.getMultiRobloxStatus();
      set({ status });
      return status;
    } catch {
      return null;
    }
  },
  setMulti: async (on) => {
    const status = await api.setMultiRoblox(on);
    set((s) => ({ status, settings: s.settings ? { ...s.settings, multiRoblox: on } : s.settings }));
    return status;
  },
  selectInstall: async (root) => set({ settings: await api.selectRobloxInstall(root) }),
  setDelay: async (ms) => set({ settings: await api.updateLaunchSettings({ launchDelayMs: ms }) }),
  setBlockedOpen: (blockedOpen) => set({ blockedOpen }),
}));
