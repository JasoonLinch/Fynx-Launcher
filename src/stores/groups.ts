import { create } from "zustand";
import { api } from "@/lib/tauri";
import { useAccounts } from "@/stores/accounts";
import type { GroupInput } from "@/types/models";

type GroupsState = {
  /** Group yang sedang diluncurkan (event `group:status`). */
  active: string[];
  /** Modal edit: `null` tertutup, `"new"` group baru, atau id group. */
  editing: string | null;
  setActive: (groupId: string, on: boolean) => void;
  loadActive: () => Promise<void>;
  openEdit: (id: string | "new") => void;
  closeEdit: () => void;
  save: (input: GroupInput) => Promise<void>;
  remove: (id: string) => Promise<void>;
};

/** Data group ada di store akun (dipakai juga oleh filter & edit akun); di sini status UI-nya. */
export const useGroups = create<GroupsState>()((set) => ({
  active: [],
  editing: null,
  setActive: (groupId, on) =>
    set((s) => ({
      active: on
        ? [...s.active.filter((g) => g !== groupId), groupId]
        : s.active.filter((g) => g !== groupId),
    })),
  loadActive: async () => set({ active: await api.launchingGroups() }),
  openEdit: (id) => set({ editing: id }),
  closeEdit: () => set({ editing: null }),
  save: async (input) => {
    await api.saveGroup(input);
    // Keanggotaan juga tampil di akun → muat ulang keduanya.
    await useAccounts.getState().load();
  },
  remove: async (id) => {
    await api.deleteGroup(id);
    await useAccounts.getState().load();
  },
}));
