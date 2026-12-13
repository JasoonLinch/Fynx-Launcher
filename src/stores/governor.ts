import { create } from "zustand";
import { api } from "@/lib/tauri";
import type { BandwidthStatus, GovernorPreset, GovernorSettings } from "@/types/models";

type GovernorState = {
  settings: GovernorSettings | null;
  bandwidth: BandwidthStatus | null;
  load: () => Promise<void>;
  update: (patch: Partial<GovernorSettings>) => Promise<void>;
  preset: (name: GovernorPreset) => Promise<void>;
  setBandwidth: (kbps: number | null) => Promise<void>;
};

/** Pengaturan Resource Governor & status batas bandwidth (halaman Performance). */
export const useGovernor = create<GovernorState>()((set) => ({
  settings: null,
  bandwidth: null,
  load: async () => {
    const [settings, bandwidth] = await Promise.all([api.getGovernor(), api.getBandwidth()]);
    set({ settings, bandwidth });
  },
  update: async (patch) => set({ settings: await api.setGovernor(patch) }),
  preset: async (name) => set({ settings: await api.applyPreset(name) }),
  setBandwidth: async (kbps) => set({ bandwidth: await api.setBandwidthLimit(kbps) }),
}));

const PRESETS: Record<GovernorPreset, Partial<GovernorSettings>> = {
  performance: {
    bgCap: 0,
    ecoQos: false,
    trimMinutes: 0,
    fairCap: false,
    spreadCores: false,
    lowPriority: false,
  },
  balanced: {
    bgCap: 25,
    ecoQos: true,
    trimMinutes: 15,
    fairCap: false,
    spreadCores: false,
    lowPriority: true,
    lowPriorityMin: 4,
  },
  eco: {
    bgCap: 10,
    ecoQos: true,
    trimMinutes: 5,
    fairCap: true,
    spreadCores: false,
    lowPriority: true,
    lowPriorityMin: 3,
  },
  farm: {
    bgCap: 5,
    ecoQos: true,
    trimMinutes: 5,
    fairCap: true,
    spreadCores: true,
    lowPriority: true,
    lowPriorityMin: 2,
  },
};

/** Preset yang cocok persis dengan pengaturan sekarang (atau null = custom). */
export function matchPreset(s: GovernorSettings): GovernorPreset | null {
  for (const [name, p] of Object.entries(PRESETS) as [GovernorPreset, Partial<GovernorSettings>][]) {
    const keys = Object.keys(p) as (keyof GovernorSettings)[];
    // lowPriorityMin hanya relevan bila prioritas rendah aktif.
    if (keys.every((k) => (k === "lowPriorityMin" && !s.lowPriority) || s[k] === p[k])) return name;
  }
  return null;
}
