import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect } from "react";
import { translate } from "@/i18n";
import { api, errorMessage, inTauri } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { useInstances } from "@/stores/instances";
import { toast } from "@/stores/toast";
import { useUi } from "@/stores/ui";
import { useVault } from "@/stores/vault";
import { useRoblox } from "@/stores/roblox";
import { useGroups } from "@/stores/groups";
import { useAutomation } from "@/stores/automation";
import { confirm } from "@/stores/confirm";
import { useLogs } from "@/stores/logs";
import type {
  AccountAddedEvent,
  AccountIdEvent,
  LaunchFailedEvent,
  ExitedEvent,
  GroupStatusEvent,
  ThumbnailEvent,
  AutomationNotice,
  LogEntry,
  InvalidCookieEvent,
  LaunchingEvent,
  LoginFailedEvent,
  MetricsTick,
  RunningInstance,
} from "@/types/models";

const UNEXPECTED_EXIT = new Set(["crash", "disconnected", "closed"]);

/** Muat data awal & dengarkan event backend (instance:*, account:*, metrics:tick). */
export function useBackendEvents() {
  useEffect(() => {
    if (!inTauri()) return;
    let disposed = false;
    const unlisteners: UnlistenFn[] = [];
    const inst = useInstances.getState();

    const on = <T>(event: string, handler: (payload: T) => void) => {
      listen<T>(event, (e) => handler(e.payload))
        .then((un) => (disposed ? un() : unlisteners.push(un)))
        .catch((err: unknown) => console.error(`listen ${event} gagal`, err));
    };

    on<MetricsTick>("metrics:tick", (t) => inst.tick(t));
    on<LaunchingEvent>("instance:launching", (e) => inst.launching(e.accountId, e.stage));
    on<RunningInstance>("instance:started", (e) => inst.started(e));
    on<ExitedEvent>("instance:exited", (e) => {
      inst.exited(e.accountId);
      if (UNEXPECTED_EXIT.has(e.reason)) {
        const acc = useAccounts.getState().accounts.find((a) => a.id === e.accountId);
        const lang = useUi.getState().lang;
        toast.warning(
          translate(lang, "toast.exitedUnexpected", { name: acc ? accountName(acc) : e.accountId }),
        );
      }
    });

    const tr = (key: Parameters<typeof translate>[1], vars?: Record<string, string | number>) =>
      translate(useUi.getState().lang, key, vars);
    const accounts = useAccounts.getState();
    const nameOf = (id: string) => {
      const acc = useAccounts.getState().accounts.find((a) => a.id === id);
      return acc ? accountName(acc) : id;
    };

    on<LaunchFailedEvent>("instance:launch_failed", (e) => {
      inst.exited(e.accountId);
      toast.error(tr("toast.launchFailed", { name: nameOf(e.accountId) }), e.message);
    });
    on<LogEntry>("log:entry", (e) => useLogs.getState().push(e));
    on<{ running: number }>("app:quit_requested", (e) => {
      const tr = (k: Parameters<typeof translate>[1], v?: Record<string, number>) =>
        translate(useUi.getState().lang, k, v);
      void confirm({
        title: tr("quit.title"),
        body: tr("quit.body", { n: e.running }),
        confirmLabel: tr("quit.confirm"),
        cancelLabel: tr("action.cancel"),
        danger: true,
      }).then((ok) => {
        if (ok) void api.quitApp();
      });
    });
    const stopAllRequested = () => {
      const lang = useUi.getState().lang;
      void confirm({
        title: translate(lang, "confirm.stopAllTitle"),
        body: translate(lang, "confirm.stopAllBody"),
        confirmLabel: translate(lang, "action.stopAll"),
        cancelLabel: translate(lang, "action.cancel"),
        danger: true,
      }).then((ok) => {
        if (!ok) return;
        api
          .stopAll()
          .then((n) => toast.success(translate(lang, "toast.stoppedN", { n })))
          .catch((err: unknown) => toast.error(translate(lang, "toast.stopFailed"), errorMessage(err)));
      });
    };
    on<null>("app:stop_all_requested", stopAllRequested);
    window.addEventListener("fynx:stop-all", stopAllRequested);
    unlisteners.push(() => window.removeEventListener("fynx:stop-all", stopAllRequested));
    on<ThumbnailEvent>("instance:thumbnail", (e) => useInstances.getState().thumb(e.accountId, e.dataUrl));
    on<AutomationNotice>("automation:notice", (e) => {
      if (e.level === "warning") toast.warning(e.message);
      else if (e.level === "success") toast.success(e.message);
      else toast.info(e.message);
    });
    void useAutomation.getState().load().catch(() => undefined);
    on<GroupStatusEvent>("group:status", (e) => useGroups.getState().setActive(e.groupId, e.active));
    void useGroups.getState().loadActive().catch(() => undefined);
    on<AccountIdEvent>("instance:relaunching", (e) =>
      toast.info(tr("toast.relaunching", { name: nameOf(e.accountId) })),
    );
    on<AccountIdEvent>("instance:relaunch_stopped", (e) =>
      toast.warning(tr("toast.relaunchStopped", { name: nameOf(e.accountId) }), tr("toast.relaunchStoppedBody")),
    );

    // Multi Roblox terhalang Roblox lain → dialog "Tutup semua Roblox lalu Coba lagi".
    void useRoblox
      .getState()
      .loadStatus()
      .then((st) => {
        if (st && st.enabled && !st.holding) useRoblox.getState().setBlockedOpen(true);
      });

    // Toast hanya untuk login WebView; tempel cookie & import menampilkan toast sendiri.
    on<AccountAddedEvent>("account:added", (e) => {
      accounts.upsert(e.account);
      if (useAccounts.getState().loginPending) {
        accounts.setLoginPending(false);
        accounts.closeAdd();
        const name = accountName(e.account);
        toast.success(tr(e.created ? "toast.accountAdded" : "toast.accountUpdated", { name }));
      }
    });
    on<LoginFailedEvent>("account:login_failed", (e) => {
      accounts.setLoginPending(false);
      toast.error(tr("toast.loginFailed"), e.message);
    });
    on<null>("account:login_closed", () => accounts.setLoginPending(false));
    on<InvalidCookieEvent>("account:invalid_cookie", (e) => {
      const acc = useAccounts.getState().accounts.find((a) => a.id === e.accountId);
      toast.warning(
        tr("toast.cookieExpired", { name: acc ? accountName(acc) : e.accountId }),
        tr("toast.cookieExpiredBody"),
      );
    });

    useVault
      .getState()
      .load()
      .catch((err: unknown) => toast.error("vault_status", errorMessage(err)));
    api
      .takeStartupNotices()
      .then((notes) => notes.forEach((n) => toast.warning(tr("toast.dataRecovered"), n)))
      .catch(() => undefined);

    void accounts.load();
    api
      .listRunning()
      .then((snap) => !disposed && inst.hydrate(snap))
      .catch((err: unknown) => toast.error("list_running", errorMessage(err)));

    return () => {
      disposed = true;
      unlisteners.forEach((un) => un());
    };
  }, []);
}
