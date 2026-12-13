import { useMemo } from "react";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { confirm } from "@/stores/confirm";
import { useInstances } from "@/stores/instances";
import { toast } from "@/stores/toast";
import type { Account, AccountPatch, PriorityLevel } from "@/types/models";

/** Semua aksi akun dengan toast error & konfirmasi, dipakai kartu, baris, menu, dan drawer. */
export function useAccountActions() {
  const t = useT();

  return useMemo(() => {
    const fail = (title: string) => (err: unknown) => toast.error(title, errorMessage(err));
    const status = (id: string) => useInstances.getState().byAccount[id]?.status;

    const start = (a: Account) => {
      if (a.cookieStatus === "expired") {
        toast.warning(t("toast.cookieExpired", { name: accountName(a) }), t("toast.cookieExpiredBody"));
        return;
      }
      api.startAccount(a.id).catch(fail(t("toast.startFailed")));
    };
    const stop = (a: Account) => {
      const st = status(a.id);
      const op = st === "launching" ? api.cancelLaunch(a.id) : api.stopAccount(a.id);
      op.catch(fail(t("toast.stopFailed")));
    };
    const update = (a: Account, patch: AccountPatch, okMsg?: string) =>
      useAccounts
        .getState()
        .update(a.id, patch)
        .then(() => okMsg && toast.success(okMsg))
        .catch(fail(t("toast.saveFailed")));

    return {
      start,
      stop,
      toggle: (a: Account) => (status(a.id) ? stop(a) : start(a)),
      update,

      remove: async (a: Account) => {
        const ok = await confirm({
          title: t("confirm.deleteTitle", { name: accountName(a) }),
          body: t("confirm.deleteBody"),
          confirmLabel: t("action.delete"),
          cancelLabel: t("action.cancel"),
          danger: true,
        });
        if (!ok) return;
        useAccounts
          .getState()
          .remove(a.id)
          .then(() => toast.success(t("toast.deleted", { name: accountName(a) })))
          .catch(fail(t("toast.deleteFailed")));
      },

      stopAll: async () => {
        const ok = await confirm({
          title: t("confirm.stopAllTitle"),
          body: t("confirm.stopAllBody"),
          confirmLabel: t("action.stopAll"),
          cancelLabel: t("action.cancel"),
          danger: true,
        });
        if (!ok) return;
        api
          .stopAll()
          .then((n) => toast.success(t("toast.stoppedN", { n })))
          .catch(fail(t("toast.stopFailed")));
      },

      setMain: (a: Account) => update(a, { isMain: true }, t("toast.mainSet", { name: accountName(a) })),

      /** Ubah mode jendela akun; jika sedang berjalan, terapkan langsung ke instance. */
      setHeadless: (a: Account, on: boolean) => {
        const windowMode = on
          ? "headless"
          : a.profile.windowMode === "headless"
            ? "default"
            : a.profile.windowMode;
        void update(a, { profile: { ...a.profile, windowMode } });
        if (status(a.id) === "running") api.setHeadless(a.id, on).catch(fail(t("toast.saveFailed")));
      },

      focus: (a: Account) => api.focusAccount(a.id).catch(fail(t("toast.actionFailed"))),
      trim: (a: Account) =>
        api
          .trimMemory(a.id)
          .then(() => toast.success(t("toast.trimmed", { name: accountName(a) })))
          .catch(fail(t("toast.actionFailed"))),
      setPriority: (a: Account, level: PriorityLevel) =>
        api
          .setPriority(a.id, level)
          .then(() => toast.success(t("toast.prioritySet")))
          .catch(fail(t("toast.actionFailed"))),
      restart: async (a: Account) => {
        try {
          await api.stopAccount(a.id);
          await waitForExit(a.id);
          await api.startAccount(a.id);
        } catch (err) {
          fail(t("toast.actionFailed"))(err);
        }
      },

      copy: (text: string, what: string) =>
        navigator.clipboard
          .writeText(text)
          .then(() => toast.success(t("toast.copied", { what })))
          .catch(fail(t("toast.copyFailed"))),

      refresh: (a: Account) =>
        api
          .refreshAccount(a.id)
          .then((acc) => {
            useAccounts.getState().upsert(acc);
            // Cookie kedaluwarsa → badge "Login ulang" (toast dari event account:invalid_cookie).
            if (acc.cookieStatus === "valid") toast.success(t("toast.refreshed", { name: accountName(acc) }));
            else if (a.cookieStatus === "expired")
              toast.warning(
                t("toast.cookieExpired", { name: accountName(acc) }),
                t("toast.cookieExpiredBody"),
              );
          })
          .catch(fail(t("toast.actionFailed"))),

      soon: (phase: number) => toast.info(t("toast.comingSoon", { n: phase })),
    };
  }, [t]);
}

/** Tunggu sampai ExitWatcher melaporkan instance keluar (maks 10 dtk). */
function waitForExit(id: string, timeoutMs = 10_000): Promise<void> {
  return new Promise((resolve) => {
    if (!useInstances.getState().byAccount[id]) return resolve();
    const timer = window.setTimeout(() => {
      unsub();
      resolve();
    }, timeoutMs);
    const unsub = useInstances.subscribe((s) => {
      if (!s.byAccount[id]) {
        window.clearTimeout(timer);
        unsub();
        resolve();
      }
    });
  });
}

export type AccountActions = ReturnType<typeof useAccountActions>;
