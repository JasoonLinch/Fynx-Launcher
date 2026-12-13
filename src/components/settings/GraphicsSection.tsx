import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { GlassInput, GlassPanel, GlassSelect, GlassSlider, GlassToggle } from "@/components/glass";
import { useT } from "@/i18n";
import { errorMessage } from "@/lib/tauri";
import { fadeUp } from "@/lib/motion";
import { useGraphics } from "@/stores/graphics";
import { toast } from "@/stores/toast";
import type { GraphicsApi } from "@/types/models";
import { FFlagEditor } from "./FFlagEditor";

const FPS_PRESETS = [30, 60, 120, 144, 240];
const APIS: GraphicsApi[] = ["auto", "d3d11", "vulkan", "opengl"];

/** Settings → Grafik: nilai global yang dipakai akun yang "ikut global" (spec §9.1–9.3). */
export function GraphicsSection() {
  const t = useT();
  const g = useGraphics((s) => s.settings);
  const [settle, setSettle] = useState<number | null>(null);
  const [customFps, setCustomFps] = useState("");

  useEffect(() => {
    useGraphics
      .getState()
      .load()
      .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)));
  }, [t]);

  if (!g) return null;
  const fail = (err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err));
  const fpsKind =
    g.fpsCap === null ? "roblox" : g.fpsCap === 0 ? "0" : FPS_PRESETS.includes(g.fpsCap) ? String(g.fpsCap) : "custom";
  const settleMs = settle ?? g.settleMs;

  const setFps = (fps: number | null) => void useGraphics.getState().setFps(fps, g.fpsGuard).catch(fail);
  const commitCustom = () => {
    const n = Number(customFps);
    if (Number.isFinite(n) && n > 0) setFps(Math.round(n));
  };

  return (
    <motion.div variants={fadeUp}>
      <GlassPanel className="p-6">
        <h2 className="text-base font-semibold text-fg">{t("graphics.title")}</h2>
        <p className="mt-1 max-w-xl text-sm text-fg-2">{t("graphics.body")}</p>

        <div className="mt-6 grid max-w-3xl gap-x-8 gap-y-6 md:grid-cols-2">
          <div className="flex flex-col gap-3">
            <GlassSelect
              label={t("graphics.fps")}
              value={fpsKind}
              onChange={(e) => {
                const v = e.target.value;
                if (v === "custom") setCustomFps(String(g.fpsCap ?? 75));
                else {
                  setCustomFps("");
                  setFps(v === "roblox" ? null : Number(v));
                }
              }}
            >
              <option value="roblox">{t("graphics.fpsRoblox")}</option>
              {FPS_PRESETS.map((f) => (
                <option key={f} value={f}>
                  {f} FPS
                </option>
              ))}
              <option value="0">{t("perf.unlimited")}</option>
              <option value="custom">{t("perf.custom")}</option>
            </GlassSelect>
            {(fpsKind === "custom" || customFps !== "") && fpsKind !== "roblox" && (
              <GlassInput
                label={t("perf.fpsCustom")}
                inputMode="numeric"
                value={customFps || String(g.fpsCap ?? "")}
                onChange={(e) => setCustomFps(e.target.value)}
                onBlur={commitCustom}
                onKeyDown={(e) => e.key === "Enter" && commitCustom()}
                hint={t("graphics.fpsRange")}
              />
            )}
            <div className="flex items-center justify-between gap-3">
              <div>
                <span className="text-[13px] font-medium text-fg">{t("graphics.guard")}</span>
                <p className="text-xs text-fg-3">{t("graphics.guardHint")}</p>
              </div>
              <GlassToggle
                label={t("graphics.guard")}
                hideLabel
                checked={g.fpsGuard}
                disabled={g.fpsCap === null}
                onChange={(on) => void useGraphics.getState().setFps(g.fpsCap, on).catch(fail)}
              />
            </div>
          </div>

          <div className="flex flex-col gap-6">
            <GlassSelect
              label={t("graphics.api")}
              value={g.graphicsApi}
              hint={t("graphics.apiHint")}
              onChange={(e) =>
                void useGraphics
                  .getState()
                  .update({ graphicsApi: e.target.value as GraphicsApi })
                  .catch(fail)
              }
            >
              {APIS.map((a) => (
                <option key={a} value={a}>
                  {t(`graphics.api.${a}`)}
                </option>
              ))}
            </GlassSelect>
            <GlassSlider
              label={t("graphics.settle")}
              value={settleMs}
              min={3000}
              max={30000}
              step={1000}
              display={t("roblox.seconds", { n: settleMs / 1000 })}
              onChange={(v) => {
                setSettle(v);
                void useGraphics
                  .getState()
                  .update({ settleMs: v })
                  .then(() => setSettle(null))
                  .catch(fail);
              }}
            />
          </div>

          <div className="flex flex-col gap-2">
            <span className="text-[13px] font-medium text-fg-2">{t("graphics.smallSize")}</span>
            <div className="flex items-end gap-2">
              <SizeInput
                label={t("graphics.width")}
                value={g.smallWidth}
                onCommit={(v) => void useGraphics.getState().update({ smallWidth: v }).catch(fail)}
              />
              <span className="pb-2.5 text-fg-3">×</span>
              <SizeInput
                label={t("graphics.height")}
                value={g.smallHeight}
                onCommit={(v) => void useGraphics.getState().update({ smallHeight: v }).catch(fail)}
              />
            </div>
            <p className="text-xs text-fg-3">{t("graphics.smallHint")}</p>
          </div>

          <div className="md:col-span-2">
            <FFlagEditor />
          </div>
        </div>
      </GlassPanel>
    </motion.div>
  );
}

function SizeInput(props: { label: string; value: number; onCommit: (v: number) => void }) {
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    const n = Number(draft);
    if (draft !== null && Number.isFinite(n) && n > 0 && n !== props.value) props.onCommit(Math.round(n));
    setDraft(null);
  };
  return (
    <GlassInput
      label={props.label}
      className="w-28"
      inputMode="numeric"
      value={draft ?? String(props.value)}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => e.key === "Enter" && commit()}
    />
  );
}
