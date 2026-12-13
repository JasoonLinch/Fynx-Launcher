import { Check } from "lucide-react";
import { useEffect, useState } from "react";
import { AccountAvatar } from "@/components/accounts/AccountAvatar";
import { GlassButton, GlassInput, GlassModal, GlassSelect, GlassSlider } from "@/components/glass";
import { useT, type TKey } from "@/i18n";
import { cn } from "@/lib/cn";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { useGroups } from "@/stores/groups";
import { toast } from "@/stores/toast";
import type { Group, GroupInput, JoinMode } from "@/types/models";

export const GROUP_COLORS = [
  "#0a84ff",
  "#30d158",
  "#ff9f0a",
  "#ff453a",
  "#bf5af2",
  "#64d2ff",
  "#ff375f",
  "#8e8e93",
];
export const JOIN_MODES: JoinMode[] = ["same", "random", "closest", "own_private"];

function initial(g: Group | undefined): GroupInput {
  return g
    ? {
        id: g.id,
        name: g.name,
        color: g.color,
        placeId: g.placeId,
        joinMode: g.joinMode,
        launchDelayMs: g.launchDelayMs,
        memberIds: g.memberIds,
      }
    : {
        id: null,
        name: "",
        color: "#0a84ff",
        placeId: null,
        joinMode: "same",
        launchDelayMs: 4000,
        memberIds: [],
      };
}

function Form({ group, onClose }: { group: Group | undefined; onClose: () => void }) {
  const t = useT();
  const accounts = useAccounts((s) => s.accounts);
  const [draft, setDraft] = useState<GroupInput>(() => initial(group));
  const [placeInput, setPlaceInput] = useState(group?.placeId ? String(group.placeId) : "");
  const [placeError, setPlaceError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const set = (p: Partial<GroupInput>) => setDraft((d) => ({ ...d, ...p }));

  // Place ID / URL game di-parse oleh Rust (debounce).
  useEffect(() => {
    const raw = placeInput.trim();
    const handle = window.setTimeout(() => {
      if (raw === "") {
        setPlaceError(null);
        setDraft((d) => ({ ...d, placeId: null }));
        return;
      }
      api
        .resolveTarget(raw)
        .then((tg) => {
          if (tg.kind !== "place" || !tg.placeId) throw new Error(t("groups.placeOnly"));
          setPlaceError(null);
          setDraft((d) => ({ ...d, placeId: tg.placeId }));
        })
        .catch((err: unknown) => {
          setPlaceError(err instanceof Error ? err.message : errorMessage(err));
          setDraft((d) => ({ ...d, placeId: null }));
        });
    }, 250);
    return () => window.clearTimeout(handle);
  }, [placeInput, t]);

  const needsPlace = draft.joinMode !== "same" && draft.placeId === null;
  const valid = draft.name.trim() !== "" && !placeError && !needsPlace;

  const save = async () => {
    setSaving(true);
    try {
      await useGroups.getState().save(draft);
      toast.success(t("groups.saved"));
      onClose();
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const toggle = (id: string) =>
    set({
      memberIds: draft.memberIds.includes(id)
        ? draft.memberIds.filter((m) => m !== id)
        : [...draft.memberIds, id],
    });

  return (
    <GlassModal
      open
      onClose={onClose}
      size="lg"
      title={group ? t("groups.editTitle") : t("groups.newTitle")}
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
        <div className="grid gap-4 sm:grid-cols-[1fr_auto]">
          <GlassInput
            label={t("groups.name")}
            value={draft.name}
            maxLength={40}
            onChange={(e) => set({ name: e.target.value })}
            data-autofocus
          />
          <fieldset>
            <legend className="mb-1.5 text-[13px] font-medium text-fg-2">{t("groups.color")}</legend>
            <div className="flex h-10 items-center gap-1.5">
              {GROUP_COLORS.map((c) => (
                <button
                  key={c}
                  type="button"
                  aria-label={c}
                  aria-pressed={draft.color === c}
                  onClick={() => set({ color: c })}
                  className={cn(
                    "flex h-7 w-7 cursor-pointer items-center justify-center rounded-pill border-2 transition-transform hover:scale-110",
                    draft.color === c ? "border-white" : "border-transparent",
                  )}
                  style={{ background: c }}
                >
                  {draft.color === c && <Check size={13} className="text-white" aria-hidden />}
                </button>
              ))}
            </div>
          </fieldset>
        </div>

        <GlassInput
          label={t("groups.place")}
          placeholder={t("target.placeholder")}
          value={placeInput}
          onChange={(e) => setPlaceInput(e.target.value)}
          error={placeError ?? (needsPlace ? t("groups.placeRequired") : undefined)}
          hint={t("groups.placeHint")}
          spellCheck={false}
        />

        <div className="grid gap-4 sm:grid-cols-2">
          <GlassSelect
            label={t("groups.joinMode")}
            value={draft.joinMode}
            hint={t(`groups.mode.${draft.joinMode}.hint` as TKey)}
            onChange={(e) => set({ joinMode: e.target.value as JoinMode })}
          >
            {JOIN_MODES.map((m) => (
              <option key={m} value={m}>
                {t(`groups.mode.${m}` as TKey)}
              </option>
            ))}
          </GlassSelect>
          <GlassSlider
            label={t("groups.delay")}
            min={1}
            max={30}
            value={Math.round(draft.launchDelayMs / 1000)}
            display={t("groups.seconds", { n: Math.round(draft.launchDelayMs / 1000) })}
            onChange={(v) => set({ launchDelayMs: v * 1000 })}
          />
        </div>

        <fieldset>
          <legend className="mb-2 text-[13px] font-medium text-fg-2">
            {t("groups.members")} · {draft.memberIds.length}
          </legend>
          {accounts.length === 0 ? (
            <p className="text-sm text-fg-3">{t("games.noAccounts")}</p>
          ) : (
            <div className="grid max-h-64 gap-1.5 overflow-y-auto pr-1 sm:grid-cols-2">
              {accounts.map((a) => {
                const on = draft.memberIds.includes(a.id);
                return (
                  <button
                    key={a.id}
                    type="button"
                    role="checkbox"
                    aria-checked={on}
                    onClick={() => toggle(a.id)}
                    className={cn(
                      "flex min-h-11 cursor-pointer items-center gap-2.5 rounded-md border px-2.5 py-1.5 text-left transition-colors",
                      on
                        ? "border-accent bg-glass-strong"
                        : "border-glass-border bg-glass hover:bg-glass-hover",
                    )}
                  >
                    <AccountAvatar account={a} size={28} />
                    <span className="min-w-0 flex-1 truncate text-sm text-fg">{accountName(a)}</span>
                    {on && <Check size={15} className="text-accent-text" aria-hidden />}
                  </button>
                );
              })}
            </div>
          )}
        </fieldset>
      </div>
    </GlassModal>
  );
}

/** Modal buat/edit group: nama, warna, game, join mode, jeda, anggota. */
export function GroupEditModal() {
  const editing = useGroups((s) => s.editing);
  const groups = useAccounts((s) => s.groups);
  const close = useGroups((s) => s.closeEdit);
  if (editing === null) return null;
  const group = editing === "new" ? undefined : groups.find((g) => g.id === editing);
  return <Form key={editing} group={group} onClose={close} />;
}
