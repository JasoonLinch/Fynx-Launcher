import { useT } from "@/i18n";
import { errorMessage } from "@/lib/tauri";
import { useAutomation } from "@/stores/automation";
import { toast } from "@/stores/toast";
import type { AutomationSettings } from "@/types/models";

/** Simpan sebagian pengaturan Automation; error → toast. Mengembalikan true bila berhasil. */
export function useSaveAutomation() {
  const t = useT();
  return async (patch: Partial<AutomationSettings>): Promise<boolean> => {
    try {
      await useAutomation.getState().update(patch);
      return true;
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
      return false;
    }
  };
}
