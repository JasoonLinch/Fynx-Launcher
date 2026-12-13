import { create } from "zustand";
import { api } from "@/lib/tauri";
import type { FlagDef, GraphicsPatch, GraphicsSettings } from "@/types/models";

type GraphicsState = {
  settings: GraphicsSettings | null;
  allowlist: FlagDef[];
  load: () => Promise<void>;
  update: (patch: GraphicsPatch) => Promise<void>;
  setFps: (fps: number | null, guard: boolean) => Promise<void>;
  setFlags: (flags: Record<string, string>) => Promise<void>;
};

/** Settings → Grafik: FPS global + Guard, graphics API, FFlags, SETTLE, ukuran "small". */
export const useGraphics = create<GraphicsState>()((set) => ({
  settings: null,
  allowlist: [],
  load: async () => {
    const [settings, allowlist] = await Promise.all([api.getGraphicsSettings(), api.getFflagAllowlist()]);
    set({ settings, allowlist });
  },
  update: async (patch) => set({ settings: await api.updateGraphicsSettings(patch) }),
  setFps: async (fps, guard) => set({ settings: await api.setGlobalFps(fps, guard) }),
  setFlags: async (flags) => set({ settings: await api.setCustomFflags(flags) }),
}));
