import { RefreshCw } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { BlockedNotice } from "@/components/roblox/MultiRobloxBlocked";
import { GlassButton, GlassChip, GlassPanel, GlassSelect, GlassSlider, GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/tauri";
import { fadeUp } from "@/lib/motion";
import { useRoblox } from "@/stores/roblox";
import { toast } from "@/stores/toast";

/** Settings → Roblox: pilih install, Multi Roblox, jeda antar launch (spec §7.1–7.2, §7.6). */
export function RobloxSection() {
  const t = useT();
  const installs = useRoblox((s) => s.installs);
  const scanning = useRoblox((s) => s.scanning);
  const scanError = useRoblox((s) => s.scanError);
  const settings = useRoblox((s) => s.settings);
  const status = useRoblox((s) => s.status);
  const [delay, setDelay] = useState<number | null>(null);

  useEffect(() => {
    const r = useRoblox.getState();
    if (!r.installs) void r.scan();
    void r.loadSettings().catch(() => undefined);
    void r.loadStatus();
  }, []);

  const fail = (err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err));
  const selected = settings?.installRoot ?? "auto";
  const chosen = installs?.find((i) => i.root === selected) ?? installs?.find((i) => i.upToDate) ?? installs?.[0];
  const delayMs = delay ?? settings?.launchDelayMs ?? 4000;

  return (
    <motion.div variants={fadeUp}>
      <GlassPanel className="p-6">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="max-w-xl">
            <h2 className="text-base font-semibold text-fg">{t("roblox.title")}</h2>
            <p className="mt-1 text-sm text-fg-2">{t("roblox.body")}</p>
          </div>
          {chosen && (
            <GlassChip tone={chosen.upToDate === false ? "warning" : "success"}>
              {chosen.upToDate === false ? t("roblox.outdated") : t("roblox.upToDate")}
            </GlassChip>
          )}
        </div>

        <div className="mt-6 flex max-w-xl flex-col gap-6">
          <div className="flex items-end gap-2">
            <GlassSelect
              className="min-w-0 flex-1"
              label={t("roblox.install")}
              value={selected}
              disabled={!installs || installs.length === 0}
              onChange={(e) => void useRoblox.getState().selectInstall(e.target.value).catch(fail)}
              hint={
                scanError ??
                (installs && installs.length === 0 ? t("roblox.noInstall") : chosen ? chosen.exePath : undefined)
              }
            >
              <option value="auto">{t("roblox.auto")}</option>
              {installs?.map((i) => (
                <option key={i.root} value={i.root}>
                  {`${i.name} · ${i.version}${i.upToDate === false ? ` (${t("roblox.outdated")})` : ""}`}
                </option>
              ))}
            </GlassSelect>
            <GlassButton
              size="icon"
              aria-label={t("roblox.rescan")}
              disabled={scanning}
              onClick={() => void useRoblox.getState().scan()}
              className="mb-[22px]"
            >
              <RefreshCw size={15} className={scanning ? "animate-spin" : undefined} aria-hidden />
            </GlassButton>
          </div>

          <div className="flex flex-col gap-3">
            <div className="flex items-center justify-between gap-3">
              <div>
                <span className="text-[13px] font-medium text-fg">
                  {t("roblox.multi")}
                </span>
                <p className="text-xs text-fg-3">
                  {!status?.enabled
                    ? t("roblox.multiOff")
                    : status.holding
                      ? t("roblox.multiActive")
                      : t("roblox.multiBlocked")}
                </p>
              </div>
              <GlassToggle
                label={t("roblox.multi")}
                hideLabel
                checked={status?.enabled ?? settings?.multiRoblox ?? true}
                onChange={(on) => void useRoblox.getState().setMulti(on).catch(fail)}
              />
            </div>
            {status?.enabled && !status.holding && <BlockedNotice status={status} />}
          </div>

          <GlassSlider
            label={t("roblox.delay")}
            value={delayMs}
            min={0}
            max={15000}
            step={500}
            display={t("roblox.seconds", { n: (delayMs / 1000).toFixed(1) })}
            onChange={(v) => {
              setDelay(v);
              void useRoblox
                .getState()
                .setDelay(v)
                .then(() => setDelay(null))
                .catch(fail);
            }}
          />
        </div>
      </GlassPanel>
    </motion.div>
  );
}
