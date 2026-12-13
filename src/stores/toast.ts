import { create } from "zustand";

export type ToastTone = "info" | "success" | "warning" | "danger";
export type Toast = { id: number; tone: ToastTone; title: string; body?: string };

type ToastState = {
  toasts: Toast[];
  push: (t: Omit<Toast, "id">) => void;
  dismiss: (id: number) => void;
};

let seq = 0;
const TOAST_MS = 4000;
const MAX_TOASTS = 4;

export const useToasts = create<ToastState>()((set, get) => ({
  toasts: [],
  push: (t) => {
    const id = ++seq;
    set((s) => ({ toasts: [...s.toasts, { ...t, id }].slice(-MAX_TOASTS) }));
    window.setTimeout(() => get().dismiss(id), TOAST_MS);
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((x) => x.id !== id) })),
}));

/** Pintasan di luar komponen React. */
export const toast = {
  info: (title: string, body?: string) => useToasts.getState().push({ tone: "info", title, body }),
  success: (title: string, body?: string) => useToasts.getState().push({ tone: "success", title, body }),
  warning: (title: string, body?: string) => useToasts.getState().push({ tone: "warning", title, body }),
  error: (title: string, body?: string) => useToasts.getState().push({ tone: "danger", title, body }),
};
