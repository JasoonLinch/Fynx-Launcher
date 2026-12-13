import { FolderOpen, LogOut, Monitor } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { GlassButton, GlassPanel, GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import { fadeUp } from "@/lib/motion";
import { api, errorMessage } from "@/lib/tauri";
import { toast } from "@/stores/toast";
import type { GeneralView } from "@/types/models";

function Row({
  id,
  label,
  hint,
  children,
}: {
  id: string;
  label: string;
  hint: string;
  children: React.ReactNode;
}) {
  return (
    <div id={id} className="flex items-start justify-between gap-6 rounded-md py-1 transition-colors">
      <div className="min-w-0">
        <p className="text-sm text-fg">{label}</p>
        <p className="mt-0.5 text-xs text-fg-3">{hint}</p>
      </div>
      {children}
    </div>
  );
}

/** Settings → Umum: tray, autostart, notifikasi, folder data, keluar. */
export function GeneralSection() {
  const t = useT();
  const [v, setV] = useState<GeneralView | null>(null);

  useEffect(() => {
    let alive = true;
    api
      .getGeneral()
      .then((g) => alive && setV(g))
      .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)));
    return () => {
      alive = false;
    };
  }, [t]);

  const save = async (patch: Partial<GeneralView>) => {
    if (!v) return;
    const next = { ...v, ...patch };
    setV(next);
    try {
      setV(await api.setGeneral(next, next.autostart));
    } catch (err) {
      setV(v);
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };

  return (
    <motion.div variants={fadeUp}>
      <GlassPanel className="p-6">
        <div className="flex items-center gap-3">
          <Monitor size={18} className="text-accent-text" aria-hidden />
          <h2 className="text-base font-semibold text-fg">{t("general.title")}</h2>
        </div>
        {!v ? (
          <div className="mt-5 h-32 animate-pulse rounded-md bg-glass" aria-hidden />
        ) : (
          <div className="mt-5 flex flex-col gap-4">
            <Row
              id="setting-closeToTray"
              label={t("general.closeToTray")}
              hint={t("general.closeToTrayHint")}
            >
              <GlassToggle
                label={t("general.closeToTray")}
                hideLabel
                checked={v.closeToTray}
                onChange={(on) => void save({ closeToTray: on })}
              />
            </Row>
            <Row id="setting-autostart" label={t("general.autostart")} hint={t("general.autostartHint")}>
              <GlassToggle
                label={t("general.autostart")}
                hideLabel
                checked={v.autostart}
                onChange={(on) => void save({ autostart: on })}
              />
            </Row>
            <Row
              id="setting-startMinimized"
              label={t("general.startMinimized")}
              hint={t("general.startMinimizedHint")}
            >
              <GlassToggle
                label={t("general.startMinimized")}
                hideLabel
                disabled={!v.autostart}
                checked={v.startMinimized}
                onChange={(on) => void save({ startMinimized: on })}
              />
            </Row>
            <Row
              id="setting-notifications"
              label={t("general.notifications")}
              hint={t("general.notificationsHint")}
            >
              <GlassToggle
                label={t("general.notifications")}
                hideLabel
                checked={v.notifications}
                onChange={(on) => void save({ notifications: on })}
              />
            </Row>
            <div className="flex flex-wrap gap-2 border-t border-white/5 pt-4">
              <GlassButton
                variant="ghost"
                onClick={() =>
                  void api
                    .openDataFolder("data")
                    .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)))
                }
              >
                <FolderOpen size={15} aria-hidden />
                {t("general.openData")}
              </GlassButton>
              <GlassButton variant="ghost" onClick={() => void api.requestQuit()}>
                <LogOut size={15} aria-hidden />
                {t("general.quit")}
              </GlassButton>
            </div>
          </div>
        )}
      </GlassPanel>
    </motion.div>
  );
}
