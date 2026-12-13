import { KeyRound, TriangleAlert } from "lucide-react";
import { useState, type FormEvent } from "react";
import { GlassButton, GlassInput } from "@/components/glass";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { toast } from "@/stores/toast";

/** Tempel cookie `.ROBLOSECURITY` — input password, nilai dibuang setelah dikirim. */
export function CookieTab({ onDone }: { onDone: () => void }) {
  const t = useT();
  const [cookie, setCookie] = useState("");
  const [alias, setAlias] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!cookie.trim()) {
      setError(t("add.cookieEmpty"));
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const acc = await api.addAccountByCookie(cookie, alias.trim() || null);
      useAccounts.getState().upsert(acc);
      setCookie("");
      toast.success(t("toast.accountAdded", { name: accountName(acc) }));
      onDone();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form onSubmit={(e) => void submit(e)} className="flex flex-col gap-4" autoComplete="off">
      <div className="flex gap-3 rounded-md bg-[color-mix(in_srgb,var(--warning)_12%,transparent)] p-3 text-[13px] text-fg-2">
        <TriangleAlert size={18} className="mt-0.5 shrink-0 text-warning" aria-hidden />
        <p>{t("add.cookieWarning")}</p>
      </div>
      <GlassInput
        label={t("add.cookieLabel")}
        type="password"
        icon={<KeyRound size={15} />}
        value={cookie}
        onChange={(e) => {
          setCookie(e.target.value);
          setError(null);
        }}
        spellCheck={false}
        autoCorrect="off"
        autoCapitalize="off"
        autoComplete="off"
        hint={error ? undefined : t("add.cookieHint")}
        error={error ?? undefined}
        autoFocus
      />
      <GlassInput
        label={t("add.aliasLabel")}
        value={alias}
        maxLength={40}
        onChange={(e) => setAlias(e.target.value)}
        hint={t("add.aliasHint")}
      />
      <div className="flex justify-end">
        <GlassButton type="submit" variant="primary" disabled={busy}>
          {busy ? t("add.validating") : t("add.cookieSubmit")}
        </GlassButton>
      </div>
    </form>
  );
}
