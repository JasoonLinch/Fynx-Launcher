import { CalendarClock, Pencil, Plus, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import {
  GlassButton,
  GlassChip,
  GlassInput,
  GlassModal,
  GlassSegmented,
  GlassSelect,
  GlassToggle,
} from "@/components/glass";
import { useT, type TKey } from "@/i18n";
import { cn } from "@/lib/cn";
import { errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { useAutomation } from "@/stores/automation";
import { confirm } from "@/stores/confirm";
import { toast } from "@/stores/toast";
import type { Schedule, ScheduleAction, ScheduleInput, ScheduleTarget } from "@/types/models";
import { Panel } from "./Panel";

const DAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] as const;

function daysLabel(days: number, t: (k: TKey) => string): string {
  if ((days & 0x7f) === 0x7f) return t("schedule.everyDay");
  if (days === 0b0011111) return t("schedule.weekdays");
  if (days === 0b1100000) return t("schedule.weekend");
  return DAYS.filter((_, i) => days & (1 << i))
    .map((d) => t(`schedule.day.${d}` as TKey))
    .join(", ");
}

function Editor({ initial, onClose }: { initial: ScheduleInput; onClose: () => void }) {
  const t = useT();
  const accounts = useAccounts((s) => s.accounts);
  const groups = useAccounts((s) => s.groups);
  const [d, setD] = useState<ScheduleInput>(initial);
  const [saving, setSaving] = useState(false);
  const set = (p: Partial<ScheduleInput>) => setD((x) => ({ ...x, ...p }));
  const targets =
    d.targetKind === "group"
      ? groups.map((g) => ({ id: g.id, name: g.name }))
      : accounts.map((a) => ({ id: a.id, name: accountName(a) }));
  const valid =
    d.name.trim() !== "" &&
    /^\d{2}:\d{2}$/.test(d.time) &&
    d.days > 0 &&
    targets.some((x) => x.id === d.targetId);

  const save = async () => {
    setSaving(true);
    try {
      await useAutomation.getState().saveSchedule({ ...d, name: d.name.trim() });
      toast.success(t("schedule.saved"));
      onClose();
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <GlassModal
      open
      onClose={onClose}
      title={d.id ? t("schedule.editTitle") : t("schedule.newTitle")}
      closeLabel={t("action.close")}
      footer={
        <>
          <GlassButton variant="ghost" onClick={onClose}>
            {t("action.cancel")}
          </GlassButton>
          <GlassButton variant="primary" disabled={!valid || saving} onClick={() => void save()}>
            {saving ? t("action.saving") : t("action.save")}
          </GlassButton>
        </>
      }
    >
      <div className="flex flex-col gap-5">
        <GlassInput
          label={t("schedule.name")}
          value={d.name}
          maxLength={40}
          onChange={(e) => set({ name: e.target.value })}
          data-autofocus
        />
        <div className="grid gap-4 sm:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <span className="text-[13px] font-medium text-fg-2">{t("schedule.action")}</span>
            <GlassSegmented<ScheduleAction>
              label={t("schedule.action")}
              value={d.action}
              onChange={(action) => set({ action })}
              options={[
                { value: "start", label: t("action.start") },
                { value: "stop", label: t("action.stop") },
              ]}
            />
          </div>
          <GlassInput
            label={t("schedule.time")}
            type="time"
            value={d.time}
            onChange={(e) => set({ time: e.target.value })}
          />
        </div>
        <div className="grid gap-4 sm:grid-cols-2">
          <GlassSelect
            label={t("schedule.targetKind")}
            value={d.targetKind}
            onChange={(e) => set({ targetKind: e.target.value as ScheduleTarget, targetId: "" })}
          >
            <option value="group">{t("schedule.group")}</option>
            <option value="account">{t("schedule.account")}</option>
          </GlassSelect>
          <GlassSelect
            label={t("schedule.target")}
            value={d.targetId}
            onChange={(e) => set({ targetId: e.target.value })}
          >
            <option value="" disabled>
              {t("schedule.pickTarget")}
            </option>
            {targets.map((x) => (
              <option key={x.id} value={x.id}>
                {x.name}
              </option>
            ))}
          </GlassSelect>
        </div>
        <fieldset>
          <legend className="mb-2 text-[13px] font-medium text-fg-2">{t("schedule.days")}</legend>
          <div className="flex flex-wrap gap-1.5">
            {DAYS.map((day, i) => {
              const on = (d.days & (1 << i)) !== 0;
              return (
                <button
                  key={day}
                  type="button"
                  aria-pressed={on}
                  onClick={() => set({ days: d.days ^ (1 << i) })}
                  className={cn(
                    "h-9 min-w-11 cursor-pointer rounded-pill border px-3 text-[13px] font-medium transition-colors",
                    on
                      ? "border-accent bg-glass-strong text-fg"
                      : "border-glass-border bg-glass text-fg-2 hover:text-fg",
                  )}
                >
                  {t(`schedule.day.${day}` as TKey)}
                </button>
              );
            })}
          </div>
        </fieldset>
        <GlassToggle
          label={t("schedule.enabled")}
          checked={d.enabled}
          onChange={(enabled) => set({ enabled })}
          className="justify-between"
        />
      </div>
    </GlassModal>
  );
}

const EMPTY: ScheduleInput = {
  id: null,
  name: "",
  action: "start",
  targetKind: "group",
  targetId: "",
  time: "22:00",
  days: 0x7f,
  enabled: true,
};

/** Jadwal start/stop akun atau group (jam lokal). */
export function SchedulePanel() {
  const t = useT();
  const schedules = useAutomation((s) => s.schedules);
  const accounts = useAccounts((s) => s.accounts);
  const groups = useAccounts((s) => s.groups);
  const [editing, setEditing] = useState<ScheduleInput | null>(null);

  useEffect(() => {
    void useAutomation
      .getState()
      .loadSchedules()
      .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)));
  }, [t]);

  const targetName = (s: Schedule) =>
    s.targetKind === "group"
      ? (groups.find((g) => g.id === s.targetId)?.name ?? "—")
      : (() => {
          const a = accounts.find((x) => x.id === s.targetId);
          return a ? accountName(a) : "—";
        })();

  const remove = async (s: Schedule) => {
    const ok = await confirm({
      title: t("schedule.deleteTitle", { name: s.name }),
      body: t("schedule.deleteBody"),
      confirmLabel: t("action.delete"),
      danger: true,
    });
    if (!ok) return;
    try {
      await useAutomation.getState().deleteSchedule(s.id);
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };

  const toggle = async (s: Schedule, enabled: boolean) => {
    try {
      await useAutomation.getState().saveSchedule({ ...s, enabled });
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };

  return (
    <Panel id="auto-schedule"
      title={t("schedule.title")}
      body={t("schedule.body")}
      aside={
        <GlassButton onClick={() => setEditing(EMPTY)}>
          <Plus size={14} aria-hidden />
          {t("schedule.new")}
        </GlassButton>
      }
    >
      {schedules.length === 0 ? (
        <p className="flex items-center gap-2 text-sm text-fg-3">
          <CalendarClock size={15} aria-hidden />
          {t("schedule.empty")}
        </p>
      ) : (
        <ul className="flex flex-col gap-2">
          {schedules.map((s) => (
            <li
              key={s.id}
              className="flex flex-wrap items-center gap-3 rounded-md border border-glass-border bg-glass px-3 py-2.5"
            >
              <span className="w-14 text-base font-semibold text-fg tabular">{s.time}</span>
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium text-fg">{s.name}</p>
                <p className="truncate text-xs text-fg-3">
                  {daysLabel(s.days, t)} · {targetName(s)}
                </p>
              </div>
              <GlassChip tone={s.action === "start" ? "success" : "danger"}>
                {s.action === "start" ? t("action.start") : t("action.stop")}
              </GlassChip>
              <GlassToggle
                label={t("schedule.enabled")}
                hideLabel
                checked={s.enabled}
                onChange={(on) => void toggle(s, on)}
              />
              <GlassButton
                size="sm"
                variant="ghost"
                aria-label={t("action.editNamed", { name: s.name })}
                onClick={() => setEditing({ ...s })}
              >
                <Pencil size={13} aria-hidden />
              </GlassButton>
              <GlassButton
                size="sm"
                variant="ghost"
                aria-label={t("action.deleteNamed", { name: s.name })}
                onClick={() => void remove(s)}
              >
                <Trash2 size={13} aria-hidden />
              </GlassButton>
            </li>
          ))}
        </ul>
      )}
      {editing && <Editor key={editing.id ?? "new"} initial={editing} onClose={() => setEditing(null)} />}
    </Panel>
  );
}
