import { useState } from "react";
import { GlassButton, GlassModal, GlassSelect, GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/tauri";
import { useAccounts } from "@/stores/accounts";
import { toast } from "@/stores/toast";
import type { Account, AccountPatch, CpuProfile } from "@/types/models";
import { TargetField, type TargetState } from "./TargetField";

export type BulkKind = "game" | "group" | "profile";

const CPU_PROFILES: CpuProfile[] = ["performance", "balanced", "eco", "farm"];

/** Set game / group / profil CPU untuk banyak akun sekaligus. */
export function BulkModal({
  kind,
  accounts,
  onClose,
}: {
  kind: BulkKind | null;
  accounts: Account[];
  onClose: () => void;
}) {
  const t = useT();
  const groups = useAccounts((s) => s.groups);
  const [target, setTarget] = useState<TargetState>({ input: "", parsed: null, error: null });
  const [groupIds, setGroupIds] = useState<string[]>([]);
  const [cpu, setCpu] = useState<CpuProfile>("balanced");
  const [busy, setBusy] = useState(false);
  const [openedKind, setOpenedKind] = useState<BulkKind | null>(null);

  // Reset form setiap kali modal dibuka (pola "adjust state saat render", tanpa effect).
  if (kind !== openedKind) {
    setOpenedKind(kind);
    if (kind) {
      setTarget({ input: "", parsed: null, error: null });
      setGroupIds([]);
      setCpu("balanced");
    }
  }

  const patchFor = (a: Account): AccountPatch => {
    if (kind === "game") return { target: target.parsed };
    if (kind === "group") return { groupIds };
    return { profile: { ...a.profile, cpuProfile: cpu } };
  };

  const apply = async () => {
    setBusy(true);
    const results = await Promise.allSettled(
      accounts.map((a) => useAccounts.getState().update(a.id, patchFor(a))),
    );
    setBusy(false);
    const failed = results.filter((r) => r.status === "rejected");
    if (failed.length) {
      const first = failed[0] as PromiseRejectedResult;
      toast.error(t("bulk.partialFail", { n: failed.length }), errorMessage(first.reason));
    } else {
      toast.success(t("bulk.applied", { n: accounts.length }));
      onClose();
    }
  };

  const titles: Record<BulkKind, string> = {
    game: t("bulk.setGame"),
    group: t("bulk.setGroup"),
    profile: t("bulk.setProfile"),
  };
  const invalid =
    kind === "game" && (target.error !== null || (target.input.trim() !== "" && !target.parsed));

  return (
    <GlassModal
      open={kind !== null}
      onClose={onClose}
      size="sm"
      title={kind ? titles[kind] : ""}
      description={t("bulk.appliesTo", { n: accounts.length })}
      footer={
        <>
          <GlassButton variant="ghost" onClick={onClose}>
            {t("action.cancel")}
          </GlassButton>
          <GlassButton variant="primary" disabled={busy || invalid} onClick={() => void apply()}>
            {busy ? t("action.saving") : t("action.apply")}
          </GlassButton>
        </>
      }
    >
      {kind === "game" && <TargetField value={target} onChange={setTarget} />}
      {kind === "group" && (
        <fieldset className="flex flex-col gap-3">
          <legend className="mb-2 text-[13px] text-fg-2">{t("bulk.groupHint")}</legend>
          {groups.map((g) => (
            <GlassToggle
              key={g.id}
              label={g.name}
              checked={groupIds.includes(g.id)}
              onChange={(on) => setGroupIds((ids) => (on ? [...ids, g.id] : ids.filter((x) => x !== g.id)))}
              className="justify-between"
            />
          ))}
        </fieldset>
      )}
      {kind === "profile" && (
        <GlassSelect
          label={t("perf.cpuProfile")}
          value={cpu}
          onChange={(e) => setCpu(e.target.value as CpuProfile)}
        >
          {CPU_PROFILES.map((p) => (
            <option key={p} value={p}>
              {t(`cpu.${p}`)}
            </option>
          ))}
        </GlassSelect>
      )}
    </GlassModal>
  );
}
