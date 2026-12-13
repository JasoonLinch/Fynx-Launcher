import { Lock, ShieldCheck, TriangleAlert } from "lucide-react";
import { motion } from "motion/react";
import { useState, type FormEvent } from "react";
import { GlassButton, GlassChip, GlassInput, GlassPanel, GlassSegmented } from "@/components/glass";
import { useT } from "@/i18n";
import { errorMessage, isAppError } from "@/lib/tauri";
import { fadeUp } from "@/lib/motion";
import { confirm } from "@/stores/confirm";
import { toast } from "@/stores/toast";
import { useVault } from "@/stores/vault";

const MIN = 8;
type Action = "change" | "remove";

/** Settings → Keamanan: DPAPI (default) atau passphrase AES-256-GCM + Argon2id. */
export function SecuritySection() {
  const t = useT();
  const status = useVault((s) => s.status);
  const on = status?.passphrase ?? false;
  const [action, setAction] = useState<Action>("change");
  const [old, setOld] = useState("");
  const [next, setNext] = useState("");
  const [again, setAgain] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const reset = () => {
    setOld("");
    setNext("");
    setAgain("");
    setError(null);
  };
  const removing = on && action === "remove";

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (!removing) {
      if (next.length < MIN) return setError(t("security.tooShort", { n: MIN }));
      if (next !== again) return setError(t("security.mismatch"));
    }
    if (removing) {
      const ok = await confirm({
        title: t("security.removeTitle"),
        body: t("security.removeBody"),
        confirmLabel: t("security.remove"),
        danger: true,
      });
      if (!ok) return;
    }
    setBusy(true);
    setError(null);
    try {
      await useVault.getState().setPassphrase(on ? old : null, removing ? null : next);
      toast.success(t(removing ? "security.removed" : on ? "security.changed" : "security.enabled"));
      reset();
    } catch (err) {
      setError(isAppError(err) && err.code === "wrong_passphrase" ? t("lock.wrong") : errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const lockNow = () =>
    useVault
      .getState()
      .lock()
      .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)));

  const field = (label: string, value: string, set: (v: string) => void, auto: string) => (
    <GlassInput
      label={label}
      type="password"
      value={value}
      autoComplete={auto}
      onChange={(e) => {
        set(e.target.value);
        setError(null);
      }}
    />
  );

  return (
    <motion.div variants={fadeUp}>
      <GlassPanel className="p-6">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="max-w-xl">
            <h2 className="text-base font-semibold text-fg">{t("security.title")}</h2>
            <p className="mt-1 text-sm text-fg-2">{on ? t("security.bodyPass") : t("security.bodyDpapi")}</p>
          </div>
          <GlassChip tone={on ? "purple" : "success"} icon={on ? <Lock size={12} /> : <ShieldCheck size={12} />}>
            {on ? t("security.modePass") : t("security.modeDpapi")}
          </GlassChip>
        </div>

        <form onSubmit={(e) => void submit(e)} className="mt-6 flex max-w-md flex-col gap-4">
          {on && (
            <GlassSegmented<Action>
              label={t("security.action")}
              value={action}
              onChange={(a) => {
                setAction(a);
                reset();
              }}
              options={[
                { value: "change", label: t("security.change") },
                { value: "remove", label: t("security.remove") },
              ]}
            />
          )}
          {on && field(t("security.current"), old, setOld, "current-password")}
          {!removing && field(t("security.new"), next, setNext, "new-password")}
          {!removing && field(t("security.confirm"), again, setAgain, "new-password")}

          {!on && (
            <div className="flex gap-3 rounded-md bg-[color-mix(in_srgb,var(--warning)_12%,transparent)] p-3 text-[13px] text-fg-2">
              <TriangleAlert size={18} className="mt-0.5 shrink-0 text-warning" aria-hidden />
              <p>{t("security.forgotWarning")}</p>
            </div>
          )}
          {error && (
            <p role="alert" className="text-[13px] text-danger">
              {error}
            </p>
          )}
          <div className="flex flex-wrap gap-2">
            <GlassButton type="submit" variant={removing ? "danger" : "primary"} disabled={busy || !status}>
              {busy
                ? t("action.saving")
                : removing
                  ? t("security.remove")
                  : on
                    ? t("security.change")
                    : t("security.enable")}
            </GlassButton>
            {on && (
              <GlassButton type="button" onClick={() => void lockNow()}>
                <Lock size={14} aria-hidden />
                {t("security.lockNow")}
              </GlassButton>
            )}
          </div>
        </form>
      </GlassPanel>
    </motion.div>
  );
}
