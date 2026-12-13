import { ShieldAlert } from "lucide-react";
import { motion } from "motion/react";
import { useState } from "react";
import { GlassButton, GlassChip, GlassInput, GlassPanel } from "@/components/glass";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/tauri";
import { fadeUp } from "@/lib/motion";
import { confirm } from "@/stores/confirm";
import { useGovernor } from "@/stores/governor";
import { toast } from "@/stores/toast";

/** Batas upload semua client lewat Windows QoS (butuh izin admin / UAC). */
export function BandwidthPanel() {
  const t = useT();
  const bw = useGovernor((s) => s.bandwidth);
  const [kbps, setKbps] = useState("");
  const [busy, setBusy] = useState(false);

  const run = async (value: number | null) => {
    const ok = await confirm({
      title: value === null ? t("bandwidth.removeTitle") : t("bandwidth.confirmTitle"),
      body: value === null ? t("bandwidth.removeBody") : t("bandwidth.confirmBody", { kbps: value }),
      confirmLabel: t("bandwidth.continue"),
    });
    if (!ok) return;
    setBusy(true);
    try {
      await useGovernor.getState().setBandwidth(value);
      setKbps("");
      toast.success(value === null ? t("bandwidth.removed") : t("bandwidth.applied"));
    } catch (err) {
      toast.error(t("bandwidth.failed"), errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const n = Math.round(Number(kbps));
  const valid = kbps.trim() !== "" && Number.isFinite(n) && n > 0;

  return (
    <motion.div variants={fadeUp}>
      <GlassPanel className="p-6">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold text-fg">{t("bandwidth.title")}</h2>
            <p className="mt-1 max-w-xl text-sm text-fg-2">{t("bandwidth.body")}</p>
          </div>
          {bw?.active && <GlassChip tone="accent">{t("bandwidth.active", { kbps: bw.kbps ?? 0 })}</GlassChip>}
          {bw?.stale && <GlassChip tone="warning">{t("bandwidth.stale")}</GlassChip>}
          {bw && !bw.active && !bw.stale && <GlassChip>{t("common.off")}</GlassChip>}
        </div>
        <div className="mt-5 flex flex-wrap items-end gap-2">
          <GlassInput
            label={t("bandwidth.kbps")}
            className="w-40"
            inputMode="numeric"
            value={kbps}
            hint={t("bandwidth.kbpsHint")}
            onChange={(e) => setKbps(e.target.value)}
          />
          <GlassButton variant="primary" disabled={!valid || busy} onClick={() => void run(n)}>
            <ShieldAlert size={15} aria-hidden />
            {t("bandwidth.apply")}
          </GlassButton>
          {(bw?.active || bw?.stale) && (
            <GlassButton variant="ghost" disabled={busy} onClick={() => void run(null)}>
              {t("bandwidth.remove")}
            </GlassButton>
          )}
        </div>
      </GlassPanel>
    </motion.div>
  );
}
