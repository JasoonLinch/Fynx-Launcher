import { useEffect, useState } from "react";
import { GlassSlider, GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { toast } from "@/stores/toast";
import { Panel } from "./Panel";

/** Jeda launch global + auto-relaunch per akun (spec §7.8). */
export function LaunchPanel() {
  const t = useT();
  const accounts = useAccounts((s) => s.accounts);
  const [delay, setDelay] = useState<number | null>(null);

  useEffect(() => {
    let alive = true;
    api
      .getLaunchSettings()
      .then((s) => alive && setDelay(s.launchDelayMs))
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, []);

  const saveDelay = (sec: number) => {
    setDelay(sec * 1000);
    api
      .updateLaunchSettings({ launchDelayMs: sec * 1000 })
      .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)));
  };

  const setRelaunch = (id: string, on: boolean) => {
    useAccounts
      .getState()
      .update(id, { autoRelaunch: on })
      .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)));
  };

  return (
    <Panel id="auto-launch" title={t("launchAuto.title")} body={t("launchAuto.body")}>
      <div className="flex flex-col gap-5">
        {delay !== null && (
          <GlassSlider
            label={t("launchAuto.delay")}
            min={1}
            max={30}
            value={Math.round(delay / 1000)}
            display={t("groups.seconds", { n: Math.round(delay / 1000) })}
            onChange={saveDelay}
          />
        )}
        <div>
          <p className="mb-2 text-[13px] font-medium text-fg-2">{t("launchAuto.relaunch")}</p>
          {accounts.length === 0 ? (
            <p className="text-sm text-fg-3">{t("games.noAccounts")}</p>
          ) : (
            <div className="grid gap-x-6 gap-y-2 sm:grid-cols-2">
              {accounts.map((a) => (
                <GlassToggle
                  key={a.id}
                  label={accountName(a)}
                  checked={a.autoRelaunch}
                  onChange={(on) => setRelaunch(a.id, on)}
                  className="justify-between"
                />
              ))}
            </div>
          )}
        </div>
      </div>
    </Panel>
  );
}
