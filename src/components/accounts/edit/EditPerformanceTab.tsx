import { GlassInput, GlassSelect, GlassSlider, GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import type { CpuProfile, WindowMode } from "@/types/models";
import { CropEditor } from "./CropEditor";
import type { DraftProps } from "./draft";

const FPS_PRESETS = [30, 60, 120, 144, 240];
const WINDOW_MODES: WindowMode[] = ["default", "normal", "small", "minimized", "headless"];
const CPU_PROFILES: CpuProfile[] = ["performance", "balanced", "eco", "farm", "custom"];

/** Angka dari input; kosong → null. */
const num = (v: string): number | null => (v.trim() === "" ? null : Math.max(0, Math.floor(Number(v)) || 0));

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-4">
      <h3 className="text-[13px] font-semibold text-fg">{title}</h3>
      {children}
    </section>
  );
}

export function EditPerformanceTab({ draft, set, setProfile }: DraftProps) {
  const t = useT();
  const p = draft.profile;
  const fpsKind =
    p.fpsCap === null
      ? "global"
      : p.fpsCap === 0
        ? "0"
        : FPS_PRESETS.includes(p.fpsCap)
          ? String(p.fpsCap)
          : "custom";
  const adv = p.advanced;

  return (
    <div className="flex flex-col gap-7">
      <Section title={t("edit.sectionDisplay")}>
        <div className="grid grid-cols-2 gap-4">
          <GlassSelect
            label={t("perf.fps")}
            value={fpsKind}
            onChange={(e) => {
              const v = e.target.value;
              setProfile({ fpsCap: v === "global" ? null : v === "custom" ? 75 : Number(v) });
            }}
          >
            <option value="global">{t("common.followGlobal")}</option>
            {FPS_PRESETS.map((f) => (
              <option key={f} value={f}>
                {f} FPS
              </option>
            ))}
            <option value="0">{t("perf.unlimited")}</option>
            <option value="custom">{t("perf.custom")}</option>
          </GlassSelect>
          {fpsKind === "custom" ? (
            <GlassInput
              label={t("perf.fpsCustom")}
              type="number"
              min={10}
              max={1000}
              value={p.fpsCap ?? ""}
              hint="10–1000"
              onChange={(e) => setProfile({ fpsCap: num(e.target.value) })}
            />
          ) : (
            <GlassSelect
              label={t("perf.windowMode")}
              value={p.windowMode}
              onChange={(e) => setProfile({ windowMode: e.target.value as WindowMode })}
            >
              {WINDOW_MODES.map((m) => (
                <option key={m} value={m}>
                  {t(`window.${m}`)}
                </option>
              ))}
            </GlassSelect>
          )}
        </div>
        {fpsKind === "custom" && (
          <GlassSelect
            label={t("perf.windowMode")}
            value={p.windowMode}
            onChange={(e) => setProfile({ windowMode: e.target.value as WindowMode })}
          >
            {WINDOW_MODES.map((m) => (
              <option key={m} value={m}>
                {t(`window.${m}`)}
              </option>
            ))}
          </GlassSelect>
        )}
        {p.windowMode === "headless" && <p className="-mt-2 text-xs text-fg-3">{t("perf.headlessHint")}</p>}
        <GlassToggle
          label={t("perf.graphicsAuto")}
          checked={p.graphicsLevel === null}
          onChange={(auto) => setProfile({ graphicsLevel: auto ? null : 5 })}
          className="justify-between"
        />
        {p.graphicsLevel !== null && (
          <GlassSlider
            label={t("perf.graphics")}
            min={1}
            max={10}
            value={p.graphicsLevel}
            onChange={(graphicsLevel) => setProfile({ graphicsLevel })}
          />
        )}
      </Section>

      <Section title={t("edit.sectionResources")}>
        <GlassToggle
          label={t("perf.ramLimitOn")}
          checked={p.ramLimitMb !== null}
          onChange={(on) => setProfile({ ramLimitMb: on ? 1200 : null })}
          className="justify-between"
        />
        {p.ramLimitMb !== null && (
          <GlassInput
            label={t("perf.ramLimit")}
            type="number"
            min={300}
            value={p.ramLimitMb}
            hint={t("perf.ramLimitHint")}
            onChange={(e) => setProfile({ ramLimitMb: num(e.target.value) })}
          />
        )}
        <GlassSelect
          label={t("perf.cpuProfile")}
          value={p.cpuProfile}
          onChange={(e) => setProfile({ cpuProfile: e.target.value as CpuProfile })}
        >
          {CPU_PROFILES.map((c) => (
            <option key={c} value={c}>
              {t(`cpu.${c}`)}
            </option>
          ))}
        </GlassSelect>
        {p.cpuProfile === "custom" && (
          <div className="grid grid-cols-2 gap-4">
            <GlassSlider
              label={t("perf.cpuCap")}
              min={1}
              max={100}
              value={p.customCpuCap ?? 25}
              display={`${p.customCpuCap ?? 25}%`}
              onChange={(customCpuCap) => setProfile({ customCpuCap })}
            />
            <GlassInput
              label={t("perf.affinity")}
              type="number"
              min={0}
              value={p.customAffinity ?? ""}
              hint={t("perf.affinityHint")}
              onChange={(e) => setProfile({ customAffinity: num(e.target.value) })}
            />
          </div>
        )}
      </Section>

      <Section title={t("edit.sectionAdvanced")}>
        <GlassToggle
          label={t("perf.advancedFollow")}
          checked={adv === null}
          onChange={(follow) =>
            setProfile({
              advanced: follow ? null : { antiAliasing: null, textureQuality: null, grass: null },
            })
          }
          className="justify-between"
        />
        {adv && (
          <div className="grid grid-cols-3 gap-3">
            <GlassSelect
              label={t("perf.aa")}
              value={adv.antiAliasing ?? ""}
              onChange={(e) => setProfile({ advanced: { ...adv, antiAliasing: num(e.target.value) } })}
            >
              <option value="">{t("perf.followRoblox")}</option>
              {[1, 2, 4, 8].map((x) => (
                <option key={x} value={x}>
                  x{x}
                </option>
              ))}
            </GlassSelect>
            <GlassSelect
              label={t("perf.texture")}
              value={adv.textureQuality ?? ""}
              onChange={(e) => setProfile({ advanced: { ...adv, textureQuality: num(e.target.value) } })}
            >
              <option value="">{t("perf.followRoblox")}</option>
              <option value={0}>{t("perf.texLow")}</option>
              <option value={1}>{t("perf.texMed")}</option>
              <option value={2}>{t("perf.texHigh")}</option>
              <option value={3}>{t("perf.texMax")}</option>
            </GlassSelect>
            <GlassSelect
              label={t("perf.grass")}
              value={adv.grass === null ? "" : String(adv.grass)}
              onChange={(e) =>
                setProfile({
                  advanced: { ...adv, grass: e.target.value === "" ? null : e.target.value === "true" },
                })
              }
            >
              <option value="">{t("perf.followRoblox")}</option>
              <option value="true">{t("common.on")}</option>
              <option value="false">{t("common.off")}</option>
            </GlassSelect>
          </div>
        )}
        <p className="text-xs text-fg-3">{t("perf.allowlistHint")}</p>
      </Section>

      <Section title={t("edit.sectionTracking")}>
        <GlassToggle
          label={t("edit.tracking")}
          checked={draft.trackingEnabled}
          onChange={(trackingEnabled) =>
            set({ trackingEnabled, trackingCrop: draft.trackingCrop ?? { x: 0, y: 0, w: 1, h: 1 } })
          }
          className="justify-between"
        />
        {draft.trackingEnabled && draft.trackingCrop && (
          <CropEditor crop={draft.trackingCrop} onChange={(trackingCrop) => set({ trackingCrop })} />
        )}
        {draft.trackingEnabled && draft.trackingCrop && (
          <fieldset className="grid grid-cols-4 gap-3">
            <legend className="mb-2 text-xs text-fg-3">{t("edit.cropHint")}</legend>
            {(["x", "y", "w", "h"] as const).map((k) => (
              <GlassInput
                key={k}
                label={`${k.toUpperCase()} (%)`}
                type="number"
                min={0}
                max={100}
                value={Math.round((draft.trackingCrop?.[k] ?? 0) * 100)}
                onChange={(e) => {
                  const crop = draft.trackingCrop ?? { x: 0, y: 0, w: 1, h: 1 };
                  set({ trackingCrop: { ...crop, [k]: Math.min(100, num(e.target.value) ?? 0) / 100 } });
                }}
              />
            ))}
          </fieldset>
        )}
      </Section>
    </div>
  );
}
