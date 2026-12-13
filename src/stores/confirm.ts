import { create } from "zustand";

export type ConfirmRequest = {
  title: string;
  body: string;
  confirmLabel: string;
  cancelLabel?: string;
  danger?: boolean;
};

type ConfirmState = {
  current: (ConfirmRequest & { resolve: (ok: boolean) => void }) | null;
  ask: (req: ConfirmRequest) => Promise<boolean>;
  settle: (ok: boolean) => void;
};

export const useConfirm = create<ConfirmState>()((set, get) => ({
  current: null,
  ask: (req) =>
    new Promise<boolean>((resolve) => {
      get().current?.resolve(false); // dialog lama dianggap batal
      set({ current: { ...req, resolve } });
    }),
  settle: (ok) => {
    get().current?.resolve(ok);
    set({ current: null });
  },
}));

/** `await confirm({...})` → true bila user menekan tombol konfirmasi. */
export const confirm = (req: ConfirmRequest) => useConfirm.getState().ask(req);
