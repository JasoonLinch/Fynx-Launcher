import { create } from "zustand";
import { api } from "@/lib/tauri";
import type { VaultStatus } from "@/types/models";

type VaultState = {
  /** `null` = belum dimuat. */
  status: VaultStatus | null;
  load: () => Promise<void>;
  unlock: (pass: string) => Promise<void>;
  lock: () => Promise<void>;
  setPassphrase: (old: string | null, next: string | null) => Promise<void>;
};

/** Status brankas cookie (DPAPI / passphrase, terkunci atau tidak). */
export const useVault = create<VaultState>()((set) => ({
  status: null,
  load: async () => set({ status: await api.vaultStatus() }),
  unlock: async (pass) => set({ status: await api.unlock(pass) }),
  lock: async () => set({ status: await api.lockVault() }),
  setPassphrase: async (old, next) => set({ status: await api.setPassphrase(old, next) }),
}));

export const useLocked = () => useVault((s) => s.status?.locked ?? false);
