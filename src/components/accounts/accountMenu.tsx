import {
  Copy,
  Crown,
  Eye,
  EyeOff,
  Focus,
  Gamepad2,
  Gauge,
  MemoryStick,
  Pencil,
  Play,
  RefreshCw,
  Square,
  Trash2,
} from "lucide-react";
import type { MenuEntry } from "@/components/glass";
import type { TKey } from "@/i18n";
import { useAccounts } from "@/stores/accounts";
import type { InstanceStatus } from "@/stores/instances";
import type { Account, PriorityLevel } from "@/types/models";
import type { AccountActions } from "./useAccountActions";

const PRIORITIES: { level: PriorityLevel; key: TKey }[] = [
  { level: "high", key: "priority.high" },
  { level: "above_normal", key: "priority.above_normal" },
  { level: "normal", key: "priority.normal" },
  { level: "below_normal", key: "priority.below_normal" },
  { level: "idle", key: "priority.idle" },
];

/** Isi klik kanan akun (spec §12.6). */
export function accountMenuEntries(
  a: Account,
  inst: InstanceStatus | undefined,
  actions: AccountActions,
  t: (k: TKey, v?: Record<string, string | number>) => string,
): MenuEntry[] {
  const running = inst?.status === "running";
  const active = inst !== undefined;
  const headless = running ? inst.headless : a.profile.windowMode === "headless";
  const jobId = a.target?.kind === "job" ? a.target.code : null;

  return [
    {
      id: "start",
      label: t("action.start"),
      icon: <Play size={14} />,
      disabled: active,
      onSelect: () => actions.start(a),
    },
    {
      id: "stop",
      label: inst?.status === "launching" ? t("action.cancelLaunch") : t("action.stopKill"),
      icon: <Square size={14} />,
      disabled: !active,
      onSelect: () => actions.stop(a),
    },
    {
      id: "focus",
      label: t("action.focus"),
      icon: <Focus size={14} />,
      disabled: !running,
      onSelect: () => void actions.focus(a),
    },
    {
      id: "headless",
      label: headless ? t("action.showWindow") : t("action.goHeadless"),
      icon: headless ? <Eye size={14} /> : <EyeOff size={14} />,
      onSelect: () => actions.setHeadless(a, !headless),
    },
    {
      id: "trim",
      label: t("action.trim"),
      icon: <MemoryStick size={14} />,
      disabled: !running,
      onSelect: () => void actions.trim(a),
    },
    {
      id: "priority",
      label: t("action.setPriority"),
      icon: <Gauge size={14} />,
      disabled: !running,
      submenu: PRIORITIES.map((p) => ({
        id: `prio-${p.level}`,
        label: t(p.key),
        onSelect: () => void actions.setPriority(a, p.level),
      })),
    },
    { type: "separator", id: "sep1" },
    {
      id: "main",
      label: t("action.setMain"),
      icon: <Crown size={14} />,
      disabled: a.isMain,
      onSelect: () => void actions.setMain(a),
    },
    {
      id: "game",
      label: t("action.changeGame"),
      icon: <Gamepad2 size={14} />,
      onSelect: () => useAccounts.getState().openEdit(a.id, "game"),
    },
    {
      id: "edit",
      label: t("action.edit"),
      icon: <Pencil size={14} />,
      onSelect: () => useAccounts.getState().openEdit(a.id),
    },
    {
      id: "refresh",
      label: t("action.refresh"),
      icon: <RefreshCw size={14} />,
      onSelect: () => void actions.refresh(a),
    },
    {
      id: "copy",
      label: t("action.copy"),
      icon: <Copy size={14} />,
      submenu: [
        {
          id: "copy-user",
          label: t("action.copyUsername"),
          onSelect: () => void actions.copy(a.username, t("field.username")),
        },
        {
          id: "copy-id",
          label: t("action.copyUserId"),
          onSelect: () => void actions.copy(String(a.robloxUserId), t("field.userId")),
        },
        {
          id: "copy-job",
          label: t("action.copyJobId"),
          disabled: !jobId,
          onSelect: () => jobId && void actions.copy(jobId, "Job ID"),
        },
      ],
    },
    { type: "separator", id: "sep2" },
    {
      id: "delete",
      label: t("action.delete"),
      icon: <Trash2 size={14} />,
      danger: true,
      onSelect: () => void actions.remove(a),
    },
  ];
}
