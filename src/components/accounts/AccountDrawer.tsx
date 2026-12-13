import { useQuery } from "@tanstack/react-query";
import { Eye, EyeOff, Focus, MemoryStick, Pencil, Play, RotateCcw, Square } from "lucide-react";
import { GlassButton, GlassChip, GlassDrawer } from "@/components/glass";
import { Sparkline } from "@/components/metrics/Sparkline";
import { useT, type TKey } from "@/i18n";
import { formatDateTime, formatMb } from "@/lib/format";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { useInstances, type Sample } from "@/stores/instances";
import { useUi } from "@/stores/ui";
import { AccountAvatar } from "./AccountAvatar";
import { MainChip, MetricsLine, SecondaryBadges, StatusBadge, TargetChips, useLive } from "./AccountParts";
import type { AccountActions } from "./useAccountActions";

const EMPTY: Sample[] = [];

function Info({ label, value }: { label: string; value: string }) {
  return (
    <div className="min-w-0">
      <dt className="text-xs text-fg-3">{label}</dt>
      <dd className="truncate text-[13px] font-medium text-fg">{value}</dd>
    </div>
  );
}

function SessionHistory({ accountId }: { accountId: string }) {
  const t = useT();
  const lang = useUi((s) => s.lang);
  const q = useQuery({ queryKey: ["sessions", accountId], queryFn: () => api.listSessions(accountId) });
  if (q.isPending) {
    return (
      <div className="flex flex-col gap-2" aria-busy>
        {[0, 1, 2].map((i) => (
          <div key={i} className="skeleton h-12 rounded-md" />
        ))}
      </div>
    );
  }
  if (q.isError) return <p className="text-sm text-danger">{errorMessage(q.error)}</p>;
  if (q.data.length === 0) return <p className="text-sm text-fg-3">{t("drawer.noSessions")}</p>;
  return (
    <ul className="flex flex-col gap-1.5">
      {q.data.map((s) => (
        <li key={s.id} className="glass flex items-center justify-between gap-3 rounded-md px-3 py-2">
          <div className="min-w-0">
            <p className="truncate text-[13px] font-medium text-fg">{formatDateTime(s.startedAt, lang)}</p>
            <p className="truncate text-xs text-fg-3">{s.gameName ?? "—"}</p>
          </div>
          <div className="flex shrink-0 flex-col items-end gap-1">
            {s.endReason && (
              <GlassChip
                tone={s.endReason === "crash" || s.endReason === "disconnected" ? "danger" : "neutral"}
              >
                {t(`reason.${s.endReason}` as TKey)}
              </GlassChip>
            )}
            {s.avgRamMb !== null && (
              <span className="tabular text-[11px] text-fg-3">
                CPU {s.avgCpu?.toFixed(0)}% · {formatMb(s.avgRamMb)}
              </span>
            )}
          </div>
        </li>
      ))}
    </ul>
  );
}

/** Drawer detail akun: sparkline, info, riwayat sesi, aksi cepat (spec §12.6). */
export function AccountDrawer({ actions }: { actions: AccountActions }) {
  const t = useT();
  const id = useAccounts((s) => s.drawerId);
  const account = useAccounts((s) => s.accounts.find((a) => a.id === s.drawerId));
  const close = () => useAccounts.getState().openDrawer(null);
  const live = useLive(id ?? "");
  const history = useInstances((s) => (id ? s.history[id] : undefined)) ?? EMPTY;
  const groups = useAccounts((s) => s.groups);

  const running = live.inst?.status === "running";
  const active = live.inst !== undefined;
  const headless = running && live.inst?.status === "running" ? live.inst.headless : false;

  return (
    <GlassDrawer
      open={!!account}
      onClose={close}
      label={account ? t("drawer.label", { name: accountName(account) }) : ""}
      closeLabel={t("action.close")}
      header={
        account && (
          <div className="flex items-center gap-3">
            <AccountAvatar account={account} size={48} />
            <div className="min-w-0">
              <div className="flex items-center gap-1.5">
                <h2 className="truncate text-base font-semibold text-fg">{accountName(account)}</h2>
                {account.isMain && <MainChip />}
              </div>
              <p className="truncate text-xs text-fg-3">
                @{account.username} · {account.displayName}
              </p>
              <div className="mt-1.5 flex flex-wrap gap-1">
                <StatusBadge account={account} live={live} />
                <SecondaryBadges live={live} />
              </div>
            </div>
          </div>
        )
      }
    >
      {account && (
        <div className="flex flex-col gap-6">
          <div className="grid grid-cols-2 gap-2">
            <GlassButton
              size="sm"
              variant={active ? "danger" : "primary"}
              onClick={() => actions.toggle(account)}
            >
              {active ? <Square size={13} aria-hidden /> : <Play size={13} aria-hidden />}
              {active ? t("action.stop") : t("action.start")}
            </GlassButton>
            <GlassButton size="sm" disabled={!running} onClick={() => void actions.focus(account)}>
              <Focus size={14} aria-hidden />
              {t("action.focus")}
            </GlassButton>
            <GlassButton size="sm" disabled={!running} onClick={() => void actions.trim(account)}>
              <MemoryStick size={14} aria-hidden />
              {t("action.trim")}
            </GlassButton>
            <GlassButton size="sm" disabled={!running} onClick={() => void actions.restart(account)}>
              <RotateCcw size={14} aria-hidden />
              {t("action.restart")}
            </GlassButton>
            <GlassButton
              size="sm"
              disabled={!running}
              onClick={() => actions.setHeadless(account, !headless)}
            >
              {headless ? <Eye size={14} aria-hidden /> : <EyeOff size={14} aria-hidden />}
              {headless ? t("action.showWindow") : t("action.hideWindow")}
            </GlassButton>
            <GlassButton size="sm" onClick={() => useAccounts.getState().openEdit(account.id)}>
              <Pencil size={14} aria-hidden />
              {t("action.edit")}
            </GlassButton>
          </div>

          <section aria-labelledby="drawer-live" className="flex flex-col gap-2">
            <div className="flex items-baseline justify-between">
              <h3 id="drawer-live" className="text-[13px] font-semibold text-fg">
                {t("drawer.live")}
              </h3>
              <MetricsLine live={live} />
            </div>
            <div className="grid grid-cols-3 gap-2">
              <Sparkline
                data={running ? history : EMPTY}
                field="cpu"
                color="var(--accent)"
                label="CPU"
                format={(v) => `${v.toFixed(1)}%`}
                max={100}
              />
              <Sparkline
                data={running ? history : EMPTY}
                field="ram"
                color="var(--purple)"
                label="RAM"
                format={formatMb}
              />
              <Sparkline
                data={running ? history : EMPTY}
                field="gpu"
                color="var(--success)"
                label="GPU"
                format={(v) => `${v.toFixed(1)}%`}
                max={100}
              />
            </div>
          </section>

          <section aria-labelledby="drawer-info" className="flex flex-col gap-3">
            <h3 id="drawer-info" className="text-[13px] font-semibold text-fg">
              {t("drawer.info")}
            </h3>
            <TargetChips account={account} max={4} />
            <dl className="glass grid grid-cols-2 gap-x-4 gap-y-3 rounded-md p-3">
              <Info label={t("field.userId")} value={String(account.robloxUserId)} />
              <Info label={t("perf.windowMode")} value={t(`window.${account.profile.windowMode}`)} />
              <Info
                label={t("perf.fps")}
                value={
                  account.profile.fpsCap === null
                    ? t("common.followGlobal")
                    : account.profile.fpsCap === 0
                      ? t("perf.unlimited")
                      : String(account.profile.fpsCap)
                }
              />
              <Info label={t("perf.cpuProfile")} value={t(`cpu.${account.profile.cpuProfile}`)} />
              <Info
                label={t("perf.ramLimit")}
                value={account.profile.ramLimitMb ? formatMb(account.profile.ramLimitMb) : t("perf.noLimit")}
              />
              <Info
                label={t("edit.autoRelaunch")}
                value={account.autoRelaunch ? t("common.on") : t("common.off")}
              />
              <Info
                label={t("field.groups")}
                value={
                  groups
                    .filter((g) => account.groupIds.includes(g.id))
                    .map((g) => g.name)
                    .join(", ") || "—"
                }
              />
              <Info label={t("field.tags")} value={account.tags.map((x) => `#${x}`).join(" ") || "—"} />
            </dl>
          </section>

          <section aria-labelledby="drawer-sessions" className="flex flex-col gap-3">
            <h3 id="drawer-sessions" className="text-[13px] font-semibold text-fg">
              {t("drawer.sessions")}
            </h3>
            <SessionHistory accountId={account.id} />
          </section>
        </div>
      )}
    </GlassDrawer>
  );
}
