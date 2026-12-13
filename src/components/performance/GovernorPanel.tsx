import { motion } from "motion/react";
import { useState, type ReactNode } from "react";
import { GlassInput, GlassPanel, GlassSegmented, GlassSelect, GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/tauri";
import { fadeUp } from "@/lib/motion";
import { matchPreset, useGovernor } from "@/stores/governor";
import { toast } from "@/stores/toast";
import type { GovernorPreset, GovernorSettings } from "@/types/models";

const BG_CAPS = [0, 50, 25, 10, 5];
const TRIMS = [0, 5, 15, 30, 60];
const THROTTLE_CAPS = [25, 10, 5, 2];
const PRESETS: GovernorPreset[] = ["performance", "balanced", "eco", "farm"];

/** Resource Governor (spec §8): preset + semua opsi. Perubahan berlaku ≤ 2 dtk. */
export function GovernorPanel() {
  const t = useT();
  const g = useGovernor((s) => s.settings);
  if (!g) return null;

  const fail = (err: unknown) => toast.error(t("toast.saveFailed"), errorMessage(err));
  const update = (patch: Partial<GovernorSettings>) => void useGovernor.getState().update(patch).catch(fail);
  const preset = matchPreset(g);
  const off = !g.enabled;

  return (
    <motion.div variants={fadeUp}>
      <GlassPanel className="p-6">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <h2 className="text-base font-semibold text-fg">{t("governor.title")}</h2>
            <p className="mt-1 max-w-xl text-sm text-fg-2">{t("governor.body")}</p>
          </div>
          <GlassToggle
            label={t("governor.enabled")}
            checked={g.enabled}
            onChange={(on) => update({ enabled: on })}
          />
        </div>

        <div className="mt-5 flex flex-wrap items-center gap-3">
          <GlassSegmented<GovernorPreset | "custom">
            label={t("governor.preset")}
            value={preset ?? "custom"}
            options={[
              ...PRESETS.map((p) => ({ value: p, label: t(`governor.preset.${p}`) })),
              ...(preset ? [] : [{ value: "custom" as const, label: t("governor.preset.custom") }]),
            ]}
            onChange={(v) => {
              if (v !== "custom") void useGovernor.getState().preset(v).catch(fail);
            }}
          />
          <span className="text-xs text-fg-3">{t("governor.presetHint")}</span>
        </div>

        <fieldset
          disabled={off}
          className="mt-6 grid max-w-4xl gap-x-8 gap-y-5 disabled:opacity-55 md:grid-cols-2"
        >
          <legend className="sr-only">{t("governor.options")}</legend>
          <GlassSelect
            label={t("governor.bgCap")}
            hint={t("governor.bgCapHint")}
            value={g.bgCap}
            onChange={(e) => update({ bgCap: Number(e.target.value) })}
          >
            {BG_CAPS.map((c) => (
              <option key={c} value={c}>
                {c === 0 ? t("common.off") : `${c}%`}
              </option>
            ))}
          </GlassSelect>
          <GlassSelect
            label={t("governor.trim")}
            hint={t("governor.trimHint")}
            value={g.trimMinutes}
            onChange={(e) => update({ trimMinutes: Number(e.target.value) })}
          >
            {TRIMS.map((m) => (
              <option key={m} value={m}>
                {m === 0 ? t("common.off") : t("governor.everyMin", { n: m })}
              </option>
            ))}
          </GlassSelect>

          <Switch
            label={t("governor.eco")}
            hint={t("governor.ecoHint")}
            checked={g.ecoQos}
            onChange={(v) => update({ ecoQos: v })}
          />
          <Switch
            label={t("governor.fair")}
            hint={t("governor.fairHint")}
            checked={g.fairCap}
            onChange={(v) => update({ fairCap: v })}
          />
          <Switch
            label={t("governor.spread")}
            hint={t("governor.spreadHint")}
            checked={g.spreadCores}
            onChange={(v) => update({ spreadCores: v })}
          />
          <Switch
            label={t("governor.exemptMain")}
            hint={t("governor.exemptMainHint")}
            checked={g.exemptMain}
            onChange={(v) => update({ exemptMain: v })}
          />

          <Switch
            label={t("governor.lowPriority")}
            hint={t("governor.lowPriorityHint", { n: g.lowPriorityMin })}
            checked={g.lowPriority}
            onChange={(v) => update({ lowPriority: v })}
          >
            <NumberField
              label={t("governor.lowPriorityMin")}
              value={g.lowPriorityMin}
              disabled={off || !g.lowPriority}
              onCommit={(v) => update({ lowPriorityMin: v ?? 4 })}
            />
          </Switch>

          <div className="flex flex-col gap-2">
            <span className="text-[13px] font-medium text-fg">{t("governor.throttle")}</span>
            <div className="flex items-end gap-2">
              <NumberField
                label={t("governor.thresholdMb")}
                value={g.throttleMemMb}
                nullable
                disabled={off}
                onCommit={(v) => update({ throttleMemMb: v })}
              />
              <GlassSelect
                label={t("governor.throttleCap")}
                className="w-28"
                value={g.throttleCap}
                onChange={(e) => update({ throttleCap: Number(e.target.value) })}
              >
                {THROTTLE_CAPS.map((c) => (
                  <option key={c} value={c}>
                    {c}%
                  </option>
                ))}
              </GlassSelect>
            </div>
            <p className="text-xs text-fg-3">{t("governor.throttleHint")}</p>
          </div>

          <div className="flex flex-col gap-2">
            <span className="text-[13px] font-medium text-fg">{t("governor.restart")}</span>
            <NumberField
              label={t("governor.thresholdMb")}
              value={g.restartMemMb}
              nullable
              disabled={off}
              onCommit={(v) => update({ restartMemMb: v })}
            />
            <p className="text-xs text-fg-3">{t("governor.restartHint")}</p>
          </div>

          <div className="flex flex-col gap-2">
            <span className="text-[13px] font-medium text-fg">{t("governor.ramLimit")}</span>
            <NumberField
              label={t("perf.ramLimit")}
              value={g.ramLimitMb}
              nullable
              disabled={off}
              onCommit={(v) => update({ ramLimitMb: v })}
            />
            <p className="text-xs text-fg-3">{t("governor.ramLimitHint")}</p>
          </div>
        </fieldset>
      </GlassPanel>
    </motion.div>
  );
}

function Switch(props: {
  label: string;
  hint: string;
  checked: boolean;
  onChange: (v: boolean) => void;
  children?: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-3">
        <div>
          <span className="text-[13px] font-medium text-fg">{props.label}</span>
          <p className="text-xs text-fg-3">{props.hint}</p>
        </div>
        <GlassToggle label={props.label} hideLabel checked={props.checked} onChange={props.onChange} />
      </div>
      {props.children}
    </div>
  );
}

/** Input angka yang disimpan saat blur/Enter. `nullable`: kosong = mati. */
function NumberField(props: {
  label: string;
  value: number | null;
  nullable?: boolean;
  disabled?: boolean;
  onCommit: (v: number | null) => void;
}) {
  const t = useT();
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    if (draft === null) return;
    const trimmed = draft.trim();
    setDraft(null);
    if (trimmed === "") {
      if (props.nullable && props.value !== null) props.onCommit(null);
      return;
    }
    const n = Math.round(Number(trimmed));
    if (Number.isFinite(n) && n > 0 && n !== props.value) props.onCommit(n);
  };
  return (
    <GlassInput
      label={props.label}
      className="w-36"
      inputMode="numeric"
      disabled={props.disabled}
      placeholder={props.nullable ? t("common.off") : undefined}
      value={draft ?? (props.value === null ? "" : String(props.value))}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}
