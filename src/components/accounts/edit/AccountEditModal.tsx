import { useState } from "react";
import { GlassButton, GlassModal, GlassTabs } from "@/components/glass";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/tauri";
import { accountName, useAccounts, type EditTab } from "@/stores/accounts";
import { toast } from "@/stores/toast";
import { draftFrom, patchFrom, type Draft } from "./draft";
import { EditGameTab } from "./EditGameTab";
import { EditGeneralTab } from "./EditGeneralTab";
import { EditPerformanceTab } from "./EditPerformanceTab";

/** Modal edit akun, 3 tab: Umum · Game · Performance (spec §12.6). */
export function AccountEditModal() {
  const t = useT();
  const edit = useAccounts((s) => s.edit);
  const account = useAccounts((s) => s.accounts.find((a) => a.id === s.edit?.id));
  const [tab, setTab] = useState<EditTab>("general");
  const [draft, setDraft] = useState<Draft | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Draft dibuat ulang hanya saat modal dibuka (bukan saat data akun ter-refresh),
  // dengan pola "adjust state saat render" agar tidak perlu effect.
  const openKey = edit && account ? `${edit.id}|${edit.tab}` : null;
  const [loadedKey, setLoadedKey] = useState<string | null>(null);
  if (openKey !== loadedKey) {
    setLoadedKey(openKey);
    if (edit && account) {
      setDraft(draftFrom(account));
      setTab(edit.tab);
      setError(null);
    }
  }

  const close = () => useAccounts.getState().closeEdit();
  // Setiap perubahan form menghapus pesan error simpan sebelumnya.
  const set = (patch: Partial<Draft>) => {
    setError(null);
    setDraft((d) => (d ? { ...d, ...patch } : d));
  };
  const setProfile = (patch: Partial<Draft["profile"]>) => {
    setError(null);
    setDraft((d) => (d ? { ...d, profile: { ...d.profile, ...patch } } : d));
  };

  const targetInvalid =
    !!draft && (draft.target.error !== null || (draft.target.input.trim() !== "" && !draft.target.parsed));

  const save = async () => {
    if (!draft || !account) return;
    if (targetInvalid) {
      setTab("game");
      setError(t("edit.fixTarget"));
      return;
    }
    setSaving(true);
    setError(null);
    try {
      await useAccounts.getState().update(account.id, patchFrom(draft));
      toast.success(t("toast.saved", { name: draft.alias.trim() || account.username }));
      close();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const props = draft ? { draft, set, setProfile } : null;

  return (
    <GlassModal
      open={!!edit && !!account}
      onClose={close}
      size="lg"
      title={account ? t("edit.title", { name: accountName(account) }) : ""}
      description={account ? `@${account.username} · ID ${account.robloxUserId}` : undefined}
      closeLabel={t("action.close")}
      footer={
        <>
          {error && (
            <p role="alert" className="mr-auto max-w-[60%] text-xs text-danger">
              {error}
            </p>
          )}
          <GlassButton variant="ghost" onClick={close}>
            {t("action.cancel")}
          </GlassButton>
          <GlassButton variant="primary" disabled={saving} onClick={() => void save()}>
            {saving ? t("action.saving") : t("action.save")}
          </GlassButton>
        </>
      }
    >
      {props && (
        <div className="flex flex-col gap-5">
          <GlassTabs<EditTab>
            idPrefix="edit"
            label={t("edit.tabs")}
            value={tab}
            onChange={setTab}
            tabs={[
              { value: "general", label: t("edit.tabGeneral") },
              { value: "game", label: t("edit.tabGame") },
              { value: "performance", label: t("edit.tabPerformance") },
            ]}
          />
          <div
            role="tabpanel"
            id={`edit-panel-${tab}`}
            aria-labelledby={`edit-tab-${tab}`}
            className="min-h-[360px]"
          >
            {tab === "general" && <EditGeneralTab {...props} />}
            {tab === "game" && <EditGameTab {...props} />}
            {tab === "performance" && <EditPerformanceTab {...props} />}
          </div>
        </div>
      )}
    </GlassModal>
  );
}
