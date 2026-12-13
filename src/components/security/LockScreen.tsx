import { LockKeyhole } from "lucide-react";
import { motion } from "motion/react";
import { useState, type FormEvent } from "react";
import { GlassButton, GlassInput, GlassPanel } from "@/components/glass";
import { APP_CONFIG } from "@/config/app";
import { useT } from "@/i18n";
import { errorMessage, isAppError } from "@/lib/tauri";
import { useVault } from "@/stores/vault";

/** Layar kunci glass saat mode passphrase aktif (spec §6.2). */
export function LockScreen() {
  const t = useT();
  const [pass, setPass] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!pass) return;
    setBusy(true);
    setError(null);
    try {
      await useVault.getState().unlock(pass);
      setPass("");
    } catch (err) {
      setError(isAppError(err) && err.code === "wrong_passphrase" ? t("lock.wrong") : errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="flex min-h-0 flex-1 items-center justify-center p-7">
      <motion.div
        initial={{ opacity: 0, scale: 0.96, y: 8 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={{ type: "spring", stiffness: 260, damping: 26 }}
        className="w-full max-w-sm"
      >
        <GlassPanel className="flex flex-col items-center gap-5 p-8 text-center">
          <span className="glass flex h-16 w-16 items-center justify-center rounded-pill text-accent-text" aria-hidden>
            <LockKeyhole size={28} />
          </span>
          <div>
            <h1 className="text-lg font-semibold text-fg">{t("lock.title", { app: APP_CONFIG.name })}</h1>
            <p className="mt-1 text-[13px] text-fg-2">{t("lock.body")}</p>
          </div>
          <form onSubmit={(e) => void submit(e)} className="flex w-full flex-col gap-3 text-left">
            <GlassInput
              label={t("lock.label")}
              type="password"
              value={pass}
              autoComplete="current-password"
              onChange={(e) => {
                setPass(e.target.value);
                setError(null);
              }}
              error={error ?? undefined}
              autoFocus
            />
            <GlassButton type="submit" variant="primary" disabled={busy || !pass}>
              {busy ? t("lock.unlocking") : t("lock.unlock")}
            </GlassButton>
          </form>
          <p className="text-xs text-fg-3">{t("lock.forgot")}</p>
        </GlassPanel>
      </motion.div>
    </main>
  );
}
