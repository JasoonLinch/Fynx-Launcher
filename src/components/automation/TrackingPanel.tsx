import { Send } from "lucide-react";
import { useState } from "react";
import { GlassButton, GlassChip, GlassInput, GlassSlider, GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { toast } from "@/stores/toast";
import { useUi } from "@/stores/ui";
import type { AutomationSettings } from "@/types/models";
import { Panel } from "./Panel";
import { useSaveAutomation } from "./useSave";

/** Pola cepat di UI; validasi sebenarnya (ketat) ada di Rust. */
const WEBHOOK_RE =
  /^https:\/\/(discord\.com|discordapp\.com|canary\.discord\.com|ptb\.discord\.com)\/api\/webhooks\/\d+\/[\w-]+\/?$/i;

export function TrackingPanel({ s }: { s: AutomationSettings }) {
  const t = useT();
  const save = useSaveAutomation();
  const accounts = useAccounts((st) => st.accounts);
  const [url, setUrl] = useState(s.webhookUrl ?? "");
  const [testing, setTesting] = useState(false);
  const tracked = accounts.filter((a) => a.trackingEnabled);
  const valid = WEBHOOK_RE.test(url.trim());
  const dirty = url.trim() !== (s.webhookUrl ?? "");

  const saveUrl = async () => {
    if (await save({ webhookUrl: url.trim() === "" ? null : url.trim() })) toast.success(t("tracking.saved"));
  };

  const test = async () => {
    setTesting(true);
    try {
      await api.testWebhook(url.trim());
      toast.success(t("tracking.testOk"));
    } catch (err) {
      toast.error(t("tracking.testFailed"), errorMessage(err));
    } finally {
      setTesting(false);
    }
  };

  return (
    <Panel id="auto-tracking"
      title={t("tracking.title")}
      body={t("tracking.body")}
      aside={
        <GlassToggle
          label={t("tracking.title")}
          hideLabel
          checked={s.tracking}
          disabled={!s.webhookUrl}
          onChange={(on) => void save({ tracking: on })}
        />
      }
    >
      <div className="flex flex-col gap-5">
        <div className="flex flex-wrap items-end gap-2">
          <GlassInput
            label={t("tracking.webhook")}
            type="password"
            autoComplete="off"
            spellCheck={false}
            className="min-w-[280px] flex-1"
            placeholder="https://discord.com/api/webhooks/…"
            value={url}
            error={url.trim() !== "" && !valid ? t("tracking.invalid") : undefined}
            hint={t("tracking.webhookHint")}
            onChange={(e) => setUrl(e.target.value)}
          />
          <GlassButton disabled={!valid || testing} onClick={() => void test()}>
            <Send size={14} aria-hidden />
            {t("tracking.test")}
          </GlassButton>
          <GlassButton
            variant="primary"
            disabled={!dirty || (url.trim() !== "" && !valid)}
            onClick={() => void saveUrl()}
          >
            {t("action.save")}
          </GlassButton>
        </div>
        <GlassSlider
          label={t("tracking.interval")}
          min={5}
          max={240}
          step={5}
          value={Math.min(240, s.trackingIntervalMin)}
          display={t("antiAfk.minutes", { n: s.trackingIntervalMin })}
          onChange={(v) => void save({ trackingIntervalMin: v })}
        />
        <div>
          <p className="mb-2 text-[13px] font-medium text-fg-2">
            {t("tracking.accounts", { n: tracked.length })}
          </p>
          {tracked.length === 0 ? (
            <p className="text-sm text-fg-3">{t("tracking.noAccounts")}</p>
          ) : (
            <div className="flex flex-wrap gap-1.5">
              {tracked.map((a) => (
                <button
                  key={a.id}
                  type="button"
                  className="cursor-pointer"
                  onClick={() => {
                    useUi.getState().setPage("accounts");
                    useAccounts.getState().openEdit(a.id, "performance");
                  }}
                >
                  <GlassChip tone="accent">{accountName(a)}</GlassChip>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
    </Panel>
  );
}
