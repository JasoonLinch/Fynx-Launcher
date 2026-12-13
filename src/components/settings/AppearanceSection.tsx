import { Check, Monitor, Moon, Sun } from "lucide-react";
import { motion } from "motion/react";
import { GlassChip, GlassPanel, GlassSegmented, GlassSelect, GlassToggle } from "@/components/glass";
import { THEME_PRESETS, type ThemePresetId } from "@/config/themes";
import { useIsDark } from "@/hooks/useAppearance";
import { useT } from "@/i18n";
import { cn } from "@/lib/cn";
import { fadeUp } from "@/lib/motion";
import { useUi, type Lang, type ThemeMode } from "@/stores/ui";

/** Settings → Tampilan: mode, 12 preset tema (preview live), transparansi, bahasa. */
export function AppearanceSection() {
  const t = useT();
  const mode = useUi((s) => s.themeMode);
  const preset = useUi((s) => s.themePreset);
  const reduce = useUi((s) => s.reduceTransparency);
  const lang = useUi((s) => s.lang);
  const effect = useUi((s) => s.windowEffect);
  const dark = useIsDark();
  const ui = useUi.getState();

  return (
    <motion.div variants={fadeUp}>
      <GlassPanel className="p-6">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold text-fg">{t("settings.appearance")}</h2>
            <p className="mt-1 text-sm text-fg-2">{t("settings.appearanceBody")}</p>
          </div>
          <GlassChip tone="purple">{t("preview.windowEffect", { n: effect })}</GlassChip>
        </div>

        <div className="mt-6 flex flex-col gap-6">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span className="text-[13px] font-medium text-fg-2">{t("settings.mode")}</span>
            <GlassSegmented<ThemeMode>
              label={t("settings.mode")}
              value={mode}
              onChange={ui.setThemeMode}
              options={[
                { value: "dark", label: t("settings.dark"), icon: <Moon size={14} /> },
                { value: "light", label: t("settings.light"), icon: <Sun size={14} /> },
                { value: "auto", label: t("settings.auto"), icon: <Monitor size={14} /> },
              ]}
            />
          </div>

          <fieldset>
            <legend className="mb-3 text-[13px] font-medium text-fg-2">{t("settings.theme")}</legend>
            <div
              role="radiogroup"
              aria-label={t("settings.theme")}
              className="grid grid-cols-[repeat(auto-fill,minmax(112px,1fr))] gap-2.5"
            >
              {THEME_PRESETS.map((p) => {
                const active = p.id === preset;
                const pal = dark ? p.dark : p.light;
                return (
                  <button
                    key={p.id}
                    type="button"
                    role="radio"
                    aria-checked={active}
                    onClick={() => ui.setThemePreset(p.id as ThemePresetId)}
                    className={cn(
                      "group flex cursor-pointer flex-col gap-2 rounded-md p-1.5 text-left transition-colors",
                      active ? "bg-glass-strong outline-2 outline-accent" : "hover:bg-glass",
                    )}
                  >
                    <span
                      aria-hidden
                      className="relative flex h-14 items-end justify-end overflow-hidden rounded-sm border border-glass-border p-1.5"
                      style={{
                        background: `radial-gradient(120% 120% at 15% 0%, ${pal.a}, transparent 60%), radial-gradient(100% 100% at 100% 100%, ${pal.b}, transparent 60%), ${pal.base}`,
                      }}
                    >
                      <span
                        className="h-3.5 w-3.5 rounded-pill border border-white/40"
                        style={{ background: p.accent }}
                      />
                      {active && (
                        <span className="absolute top-1.5 left-1.5 flex h-4 w-4 items-center justify-center rounded-pill bg-white text-black">
                          <Check size={11} strokeWidth={3} />
                        </span>
                      )}
                    </span>
                    <span className="px-0.5 text-xs font-medium text-fg">{p.name}</span>
                  </button>
                );
              })}
            </div>
          </fieldset>

          <div className="grid gap-4 md:grid-cols-2">
            <div className="flex flex-col gap-1.5">
              <GlassToggle
                label={t("preview.reduceTransparency")}
                checked={reduce}
                onChange={ui.setReduceTransparency}
                className="justify-between"
              />
              <p className="text-xs text-fg-3">{t("settings.reduceHint")}</p>
            </div>
            <GlassSelect
              label={t("settings.language")}
              value={lang}
              onChange={(e) => ui.setLang(e.target.value as Lang)}
            >
              <option value="id">Bahasa Indonesia</option>
              <option value="en">English</option>
            </GlassSelect>
          </div>
        </div>
      </GlassPanel>
    </motion.div>
  );
}
