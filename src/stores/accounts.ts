import { create } from "zustand";
import { api, errorMessage } from "@/lib/tauri";
import type { Account, AccountPatch, Group } from "@/types/models";

export type StatusFilter = "all" | "running" | "stopped";
export type Filters = { status: StatusFilter; groupId: string | null; tag: string | null };
export type EditTab = "general" | "game" | "performance";

const DEFAULT_FILTERS: Filters = { status: "all", groupId: null, tag: null };

type AccountsState = {
  accounts: Account[];
  groups: Group[];
  status: "idle" | "loading" | "ready" | "error";
  error: string | null;
  search: string;
  filters: Filters;
  selected: string[];
  /** Jangkar untuk Shift+klik. */
  anchor: string | null;
  drawerId: string | null;
  edit: { id: string; tab: EditTab } | null;
  /** Modal tambah akun terbuka. */
  addOpen: boolean;
  /** Jendela login Roblox sedang terbuka & menunggu. */
  loginPending: boolean;

  load: () => Promise<void>;
  update: (id: string, patch: AccountPatch) => Promise<Account>;
  remove: (id: string) => Promise<void>;
  reorder: (ids: string[]) => Promise<void>;
  setSearch: (q: string) => void;
  setFilters: (f: Partial<Filters>) => void;
  resetFilters: () => void;
  select: (id: string, mode: "toggle" | "range" | "single", visibleIds: string[]) => void;
  selectAll: (ids: string[]) => void;
  clearSelection: () => void;
  openDrawer: (id: string | null) => void;
  openEdit: (id: string, tab?: EditTab) => void;
  closeEdit: () => void;
  /** Sisipkan akun baru atau ganti yang sudah ada (event account:added). */
  upsert: (account: Account) => void;
  openAdd: () => void;
  closeAdd: () => void;
  setLoginPending: (on: boolean) => void;
};

export const useAccounts = create<AccountsState>()((set, get) => ({
  accounts: [],
  groups: [],
  status: "idle",
  error: null,
  search: "",
  filters: DEFAULT_FILTERS,
  selected: [],
  anchor: null,
  drawerId: null,
  edit: null,
  addOpen: false,
  loginPending: false,

  load: async () => {
    set({ status: "loading", error: null });
    try {
      const [accounts, groups] = await Promise.all([api.listAccounts(), api.listGroups()]);
      set({ accounts, groups, status: "ready" });
    } catch (err) {
      set({ status: "error", error: errorMessage(err) });
    }
  },

  update: async (id, patch) => {
    const updated = await api.updateAccount(id, patch);
    // MAIN eksklusif: refresh semua bila MAIN berubah agar badge lain ikut hilang.
    if (patch.isMain) {
      const accounts = await api.listAccounts();
      set({ accounts });
    } else {
      set((s) => ({ accounts: s.accounts.map((a) => (a.id === id ? updated : a)) }));
    }
    return updated;
  },

  remove: async (id) => {
    await api.deleteAccount(id);
    set((s) => ({
      accounts: s.accounts.filter((a) => a.id !== id),
      selected: s.selected.filter((x) => x !== id),
      drawerId: s.drawerId === id ? null : s.drawerId,
      edit: s.edit?.id === id ? null : s.edit,
    }));
  },

  /** Optimistis: urutan langsung berubah, dikembalikan jika backend menolak. */
  reorder: async (ids) => {
    const prev = get().accounts;
    const byId = new Map(prev.map((a) => [a.id, a]));
    const next = ids.flatMap((id, i) => {
      const a = byId.get(id);
      return a ? [{ ...a, sortOrder: i }] : [];
    });
    set({ accounts: next });
    try {
      await api.reorderAccounts(ids);
    } catch (err) {
      set({ accounts: prev });
      throw err;
    }
  },

  setSearch: (search) => set({ search }),
  setFilters: (f) => set((s) => ({ filters: { ...s.filters, ...f } })),
  resetFilters: () => set({ filters: DEFAULT_FILTERS }),

  select: (id, mode, visibleIds) =>
    set((s) => {
      if (mode === "single") return { selected: [id], anchor: id };
      if (mode === "toggle") {
        const has = s.selected.includes(id);
        return {
          selected: has ? s.selected.filter((x) => x !== id) : [...s.selected, id],
          anchor: id,
        };
      }
      const from = s.anchor ? visibleIds.indexOf(s.anchor) : -1;
      const to = visibleIds.indexOf(id);
      if (from < 0 || to < 0) return { selected: [id], anchor: id };
      const [a, b] = from < to ? [from, to] : [to, from];
      const range = visibleIds.slice(a, b + 1);
      return { selected: Array.from(new Set([...s.selected, ...range])) };
    }),
  selectAll: (ids) => set({ selected: ids }),
  clearSelection: () => set({ selected: [], anchor: null }),
  openDrawer: (drawerId) => set({ drawerId }),
  openEdit: (id, tab = "general") => set({ edit: { id, tab } }),
  closeEdit: () => set({ edit: null }),
  upsert: (account) =>
    set((s) =>
      s.accounts.some((a) => a.id === account.id)
        ? { accounts: s.accounts.map((a) => (a.id === account.id ? account : a)) }
        : { accounts: [...s.accounts, account] },
    ),
  openAdd: () => set({ addOpen: true }),
  closeAdd: () => set({ addOpen: false }),
  setLoginPending: (loginPending) => set({ loginPending }),
}));

export const accountName = (a: Account): string => a.alias ?? a.username;
