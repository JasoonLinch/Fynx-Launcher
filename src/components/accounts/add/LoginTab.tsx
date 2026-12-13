import { Globe, LoaderCircle, ShieldCheck } from "lucide-react";
import { GlassButton } from "@/components/glass";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { useAccounts } from "@/stores/accounts";
import { toast } from "@/stores/toast";

/** Login lewat jendela Roblox resmi; hasilnya datang via event `account:added`. */
export function LoginTab() {
  const t = useT();
  const pending = useAccounts((s) => s.loginPending);

  const openLogin = () => {
    useAccounts.getState().setLoginPending(true);
    api.openLoginWindow().catch((err: unknown) => {
      useAccounts.getState().setLoginPending(false);
      toast.error(t("toast.loginFailed"), errorMessage(err));
    });
  };

  return (
    <div className="flex flex-col items-center gap-4 py-4 text-center">
      <span className="glass flex h-14 w-14 items-center justify-center rounded-pill text-accent-text" aria-hidden>
        {pending ? <LoaderCircle size={24} className="animate-spin" /> : <Globe size={24} />}
      </span>
      <div className="max-w-sm">
        <h3 className="text-sm font-semibold text-fg">
          {pending ? t("add.loginWaiting") : t("add.loginTitle")}
        </h3>
        <p className="mt-1 text-[13px] text-fg-2" aria-live="polite">
          {pending ? t("add.loginWaitingBody") : t("add.loginBody")}
        </p>
      </div>
      <GlassButton variant="primary" onClick={openLogin} disabled={pending}>
        {pending ? t("add.loginOpen") : t("add.loginButton")}
      </GlassButton>
      <p className="flex items-center gap-1.5 text-xs text-fg-3">
        <ShieldCheck size={14} aria-hidden />
        {t("add.loginPrivacy")}
      </p>
    </div>
  );
}
