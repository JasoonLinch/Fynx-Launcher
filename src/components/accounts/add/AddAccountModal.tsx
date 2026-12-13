import { useState } from "react";
import { GlassModal, GlassTabs } from "@/components/glass";
import { useT } from "@/i18n";
import { useAccounts } from "@/stores/accounts";
import { CookieTab } from "./CookieTab";
import { ImportTab } from "./ImportTab";
import { LoginTab } from "./LoginTab";

type AddTab = "login" | "cookie" | "import";

/** Tambah akun: login WebView · tempel cookie · import Vanta (spec §7.3, §7.11). */
export function AddAccountModal() {
  const t = useT();
  const open = useAccounts((s) => s.addOpen);
  const [tab, setTab] = useState<AddTab>("login");
  // Tab dikembalikan ke "Login" setiap kali modal dibuka (tanpa effect).
  const [wasOpen, setWasOpen] = useState(open);
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) setTab("login");
  }

  const close = () => useAccounts.getState().closeAdd();

  return (
    <GlassModal
      open={open}
      onClose={close}
      size="md"
      title={t("add.title")}
      description={t("add.subtitle")}
      closeLabel={t("action.close")}
    >
      <div className="flex flex-col gap-5">
        <GlassTabs<AddTab>
          idPrefix="add"
          label={t("add.tabs")}
          value={tab}
          onChange={setTab}
          tabs={[
            { value: "login", label: t("add.tabLogin") },
            { value: "cookie", label: t("add.tabCookie") },
            { value: "import", label: t("add.tabImport") },
          ]}
        />
        <div role="tabpanel" id={`add-panel-${tab}`} aria-labelledby={`add-tab-${tab}`}>
          {tab === "login" && <LoginTab />}
          {tab === "cookie" && <CookieTab onDone={close} />}
          {tab === "import" && <ImportTab onDone={close} />}
        </div>
      </div>
    </GlassModal>
  );
}
