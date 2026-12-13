import { create } from "zustand";
import type {
  InstanceMetrics,
  InstancesSnapshot,
  LaunchStage,
  MetricsTick,
  RunningInstance,
  SystemMetrics,
} from "@/types/models";

/** Salinan objek tanpa satu key. */
function omit<T>(obj: Record<string, T>, key: string): Record<string, T> {
  return Object.fromEntries(Object.entries(obj).filter(([k]) => k !== key));
}

export type InstanceStatus =
  | { status: "launching"; stage: LaunchStage }
  | { status: "running"; pid: number; startedAt: number; headless: boolean };

export type Sample = { t: number; cpu: number; ram: number; gpu: number | null };

/** Ring buffer 5 menit @ 1 dtk (spec §10). */
const HISTORY_LEN = 300;

function pushSample(list: Sample[] | undefined, s: Sample): Sample[] {
  const next = list ? [...list, s] : [s];
  return next.length > HISTORY_LEN ? next.slice(next.length - HISTORY_LEN) : next;
}

type InstancesState = {
  byAccount: Record<string, InstanceStatus>;
  metrics: Record<string, InstanceMetrics>;
  history: Record<string, Sample[]>;
  /** Thumbnail live terakhir per akun (data URL JPEG kecil). */
  thumbs: Record<string, string>;
  system: SystemMetrics | null;
  systemHistory: Sample[];
  hydrate: (snap: InstancesSnapshot) => void;
  launching: (accountId: string, stage: LaunchStage) => void;
  started: (inst: RunningInstance) => void;
  exited: (accountId: string) => void;
  tick: (tick: MetricsTick) => void;
  thumb: (accountId: string, dataUrl: string) => void;
  clearThumbs: () => void;
};

export const useInstances = create<InstancesState>()((set) => ({
  byAccount: {},
  metrics: {},
  history: {},
  thumbs: {},
  system: null,
  systemHistory: [],

  hydrate: (snap) =>
    set(() => {
      const byAccount: Record<string, InstanceStatus> = {};
      for (const id of snap.launching) byAccount[id] = { status: "launching", stage: "ticket" };
      for (const r of snap.running) {
        byAccount[r.accountId] = {
          status: "running",
          pid: r.pid,
          startedAt: r.startedAt,
          headless: r.headless,
        };
      }
      return { byAccount };
    }),

  launching: (accountId, stage) =>
    set((s) => ({ byAccount: { ...s.byAccount, [accountId]: { status: "launching", stage } } })),

  started: (inst) =>
    set((s) => ({
      byAccount: {
        ...s.byAccount,
        [inst.accountId]: {
          status: "running",
          pid: inst.pid,
          startedAt: inst.startedAt,
          headless: inst.headless,
        },
      },
    })),

  exited: (accountId) =>
    set((s) => {
      return {
        byAccount: omit(s.byAccount, accountId),
        metrics: omit(s.metrics, accountId),
        thumbs: omit(s.thumbs, accountId),
      };
    }),

  thumb: (accountId, dataUrl) =>
    set((s) => (s.byAccount[accountId] ? { thumbs: { ...s.thumbs, [accountId]: dataUrl } } : {})),
  clearThumbs: () => set({ thumbs: {} }),

  tick: (tick) =>
    set((s) => {
      const metrics: Record<string, InstanceMetrics> = {};
      const history = { ...s.history };
      const byAccount = { ...s.byAccount };
      for (const m of tick.instances) {
        metrics[m.accountId] = m;
        history[m.accountId] = pushSample(history[m.accountId], {
          t: tick.ts,
          cpu: m.cpu,
          ram: m.ramMb,
          gpu: m.gpu,
        });
        const cur = byAccount[m.accountId];
        if (cur?.status === "running" && cur.headless !== m.headless) {
          byAccount[m.accountId] = { ...cur, headless: m.headless };
        }
      }
      const sys = tick.system;
      return {
        metrics,
        history,
        byAccount,
        system: sys,
        systemHistory: pushSample(s.systemHistory, {
          t: tick.ts,
          cpu: sys.cpu,
          ram: sys.ramUsedMb,
          gpu: sys.gpu,
        }),
      };
    }),
}));

export function useRunningCount(): number {
  return useInstances((s) => Object.values(s.byAccount).filter((x) => x.status === "running").length);
}
