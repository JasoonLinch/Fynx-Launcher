import { Gamepad2, Loader2, Pencil, Play, Square, Timer, Trash2 } from "lucide-react";
import { motion } from "motion/react";
import { useState } from "react";
import { AccountAvatar } from "@/components/accounts/AccountAvatar";
import { GlassButton, GlassChip, GlassPanel } from "@/components/glass";
import { useT, type TKey } from "@/i18n";
import { fadeUp } from "@/lib/motion";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { confirm } from "@/stores/confirm";
import { useGroups } from "@/stores/groups";
import { useInstances } from "@/stores/instances";
import { toast } from "@/stores/toast";
import type { Group } from "@/types/models";

const MAX_FACES = 8;

/** Kartu group: warna, game, join mode, anggota (status berjalan), Launch / Kill / Edit / Hapus. */
export function GroupCard({ group }: { group: Group }) {
  const t = useT();
  const accounts = useAccounts((s) => s.accounts);
  const byAccount = useInstances((s) => s.byAccount);
  const launching = useGroups((s) => s.active.includes(group.id));
  const [busy, setBusy] = useState(false);

  const members = group.memberIds
    .map((id) => accounts.find((a) => a.id === id))
    .filter((a): a is NonNullable<typeof a> => a !== undefined);
  const running = members.filter((a) => byAccount[a.id]?.status === "running").length;
  const active = members.filter((a) => byAccount[a.id] !== undefined).length;

  const launch = async () => {
    setBusy(true);
    try {
      const n = await api.launchGroup(group.id);
      if (n === 0) toast.info(t("groups.allRunning"));
      else toast.info(t("groups.launching", { name: group.name, n }));
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const kill = async () => {
    const ok = await confirm({
      title: t("groups.killTitle", { name: group.name }),
      body: t("groups.killBody", { n: active }),
      confirmLabel: t("groups.kill"),
      danger: true,
    });
    if (!ok) return;
    try {
      await api.killGroup(group.id);
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };

  const remove = async () => {
    const ok = await confirm({
      title: t("groups.deleteTitle", { name: group.name }),
      body: t("groups.deleteBody"),
      confirmLabel: t("action.delete"),
      danger: true,
    });
    if (!ok) return;
    try {
      await useGroups.getState().remove(group.id);
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };

  return (
    <motion.div variants={fadeUp} layout>
      <GlassPanel interactive className="relative flex h-full flex-col overflow-hidden p-5">
        <span aria-hidden className="absolute inset-y-0 left-0 w-1" style={{ background: group.color }} />
        <div className="flex items-start gap-3">
          <span
            aria-hidden
            className="mt-1 h-3 w-3 shrink-0 rounded-pill shadow-[0_0_12px_currentColor]"
            style={{ background: group.color, color: group.color }}
          />
          <div className="min-w-0 flex-1">
            <h2 className="truncate text-base font-semibold text-fg">{group.name}</h2>
            <p className="mt-0.5 text-xs text-fg-3 tabular">
              {t("groups.runningOf", { running, total: members.length })}
            </p>
          </div>
          <GlassButton
            size="sm"
            variant="ghost"
            aria-label={t("action.editNamed", { name: group.name })}
            onClick={() => useGroups.getState().openEdit(group.id)}
          >
            <Pencil size={14} aria-hidden />
          </GlassButton>
          <GlassButton
            size="sm"
            variant="ghost"
            aria-label={t("action.deleteNamed", { name: group.name })}
            onClick={() => void remove()}
          >
            <Trash2 size={14} aria-hidden />
          </GlassButton>
        </div>

        <div className="mt-4 flex flex-wrap gap-1.5">
          <GlassChip tone="accent">{t(`groups.mode.${group.joinMode}` as TKey)}</GlassChip>
          <GlassChip icon={<Gamepad2 size={12} />}>
            {group.placeId ? `Place ${group.placeId}` : t("groups.savedTargets")}
          </GlassChip>
          <GlassChip icon={<Timer size={12} />}>
            {t("groups.seconds", { n: group.launchDelayMs / 1000 })}
          </GlassChip>
        </div>

        <div className="mt-4 flex min-h-8 items-center">
          {members.length === 0 ? (
            <p className="text-sm text-fg-3">{t("groups.noMembers")}</p>
          ) : (
            <div className="flex -space-x-2">
              {members.slice(0, MAX_FACES).map((a) => (
                <span key={a.id} title={accountName(a)} className="relative">
                  <AccountAvatar account={a} size={30} className="ring-2 ring-[var(--glass-fill-solid)]" />
                  {byAccount[a.id]?.status === "running" && (
                    <span
                      aria-hidden
                      className="absolute -right-0.5 -bottom-0.5 h-2.5 w-2.5 rounded-pill border-2 border-[var(--glass-fill-solid)] bg-success"
                    />
                  )}
                </span>
              ))}
              {members.length > MAX_FACES && (
                <span className="glass flex h-[30px] min-w-[30px] items-center justify-center rounded-pill px-1.5 text-xs text-fg-2">
                  +{members.length - MAX_FACES}
                </span>
              )}
            </div>
          )}
        </div>

        <div className="mt-auto flex gap-2 pt-5">
          <GlassButton
            variant="primary"
            className="flex-1"
            disabled={busy || launching || members.length === 0}
            onClick={() => void launch()}
          >
            {launching ? (
              <Loader2 size={15} className="animate-spin" aria-hidden />
            ) : (
              <Play size={15} aria-hidden />
            )}
            {launching ? t("groups.launchingShort") : t("groups.launch")}
          </GlassButton>
          <GlassButton variant="danger" disabled={active === 0 && !launching} onClick={() => void kill()}>
            <Square size={14} aria-hidden />
            {t("groups.kill")}
          </GlassButton>
        </div>
      </GlassPanel>
    </motion.div>
  );
}
