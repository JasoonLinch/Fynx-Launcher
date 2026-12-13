import { GlassChip, GlassSelect, GlassSlider, GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import { confirm } from "@/stores/confirm";
import { useUi } from "@/stores/ui";
import type { AfkKey, AutomationSettings } from "@/types/models";
import { Panel } from "./Panel";
import { useSaveAutomation } from "./useSave";

export function AntiAfkPanel({ s }: { s: AutomationSettings }) {
  const t = useT();
  const save = useSaveAutomation();

  const toggle = async (on: boolean) => {
    const ui = useUi.getState();
    if (on && !ui.antiAfkDisclaimerSeen) {
      const ok = await confirm({
        title: t("antiAfk.disclaimerTitle"),
        body: t("antiAfk.disclaimerBody"),
        confirmLabel: t("antiAfk.enable"),
        cancelLabel: t("action.cancel"),
      });
      if (!ok) return;
      ui.markAntiAfkDisclaimerSeen();
    }
    await save({ antiAfk: on });
  };

  return (
    <Panel id="auto-antiafk"
      title={t("antiAfk.title")}
      body={t("antiAfk.body")}
      aside={
        <div className="flex items-center gap-3">
          {s.antiAfk && (
            <GlassChip tone="success" dot="pulse">
              {t("common.on")}
            </GlassChip>
          )}
          <GlassToggle
            label={t("antiAfk.title")}
            hideLabel
            checked={s.antiAfk}
            onChange={(on) => void toggle(on)}
          />
        </div>
      }
    >
      <div className="grid gap-5 sm:grid-cols-2">
        <GlassSlider
          label={t("antiAfk.interval")}
          min={5}
          max={17}
          value={s.afkIntervalMin}
          display={t("antiAfk.minutes", { n: s.afkIntervalMin })}
          onChange={(v) => void save({ afkIntervalMin: v })}
        />
        <GlassSelect
          label={t("antiAfk.key")}
          value={s.afkKey}
          hint={t("antiAfk.keyHint")}
          onChange={(e) => void save({ afkKey: e.target.value as AfkKey })}
        >
          <option value="space">{t("antiAfk.key.space")}</option>
          <option value="right_arrow">{t("antiAfk.key.right_arrow")}</option>
        </GlassSelect>
      </div>
    </Panel>
  );
}
