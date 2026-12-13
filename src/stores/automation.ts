import { create } from "zustand";
import { api } from "@/lib/tauri";
import { useInstances } from "@/stores/instances";
import type { AutomationSettings, MonitorArea, Schedule, ScheduleInput } from "@/types/models";

type AutomationState = {
  settings: AutomationSettings | null;
  monitors: MonitorArea[];
  schedules: Schedule[];
  load: () => Promise<void>;
  /** Simpan perubahan sebagian (digabung dengan pengaturan saat ini). */
  update: (patch: Partial<AutomationSettings>) => Promise<void>;
  loadMonitors: () => Promise<void>;
  loadSchedules: () => Promise<void>;
  saveSchedule: (s: ScheduleInput) => Promise<void>;
  deleteSchedule: (id: string) => Promise<void>;
};

export const useAutomation = create<AutomationState>()((set, get) => ({
  settings: null,
  monitors: [],
  schedules: [],
  load: async () => set({ settings: await api.getAutomation() }),
  update: async (patch) => {
    const cur = get().settings ?? (await api.getAutomation());
    const next = await api.setAutomation({ ...cur, ...patch });
    set({ settings: next });
    if (!next.thumbnails) useInstances.getState().clearThumbs();
  },
  loadMonitors: async () => set({ monitors: await api.listMonitors() }),
  loadSchedules: async () => set({ schedules: await api.listSchedules() }),
  saveSchedule: async (s) => {
    await api.saveSchedule(s);
    await get().loadSchedules();
  },
  deleteSchedule: async (id) => {
    await api.deleteSchedule(id);
    await get().loadSchedules();
  },
}));
