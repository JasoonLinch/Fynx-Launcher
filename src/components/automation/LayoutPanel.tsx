import { LayoutPanelTop, Minimize2, Undo2 } from "lucide-react";
import { useEffect, useState } from "react";
import { GlassButton, GlassSegmented, GlassSelect, GlassSlider, GlassToggle } from "@/components/glass";
import { useT, type TKey } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { useAutomation } from "@/stores/automation";
import { toast } from "@/stores/toast";
import type { AutomationSettings, Corner } from "@/types/models";
import { Panel } from "./Panel";
import { useSaveAutomation } from "./useSave";

const SIZES: [number, number][] = [
  [320, 180],
  [480, 270],
  [640, 360],
  [800, 450],
  [960, 540],
];
const CORNERS: Corner[] = ["top_left", "top_right", "bottom_left", "bottom_right"];

/** Auto layout grid + kembalikan posisi + minimize kecuali MAIN + thumbnail & judul jendela. */
export function LayoutPanel({ s }: { s: AutomationSettings }) {
  const t = useT();
  const save = useSaveAutomation();
  const monitors = useAutomation((st) => st.monitors);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void useAutomation
      .getState()
      .loadMonitors()
      .catch(() => undefined);
  }, []);

  const sizeKey = `${s.layoutWidth}x${s.layoutHeight}`;
  const preset = SIZES.some(([w, h]) => `${w}x${h}` === sizeKey) ? sizeKey : "custom";

  const run = async (fn: () => Promise<number>, done: (n: number) => string) => {
    setBusy(true);
    try {
      toast.info(done(await fn()));
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Panel id="auto-layout" title={t("layout.title")} body={t("layout.body")}>
      <div className="flex flex-col gap-5">
        <div className="grid gap-4 sm:grid-cols-3">
          <GlassSelect
            label={t("layout.size")}
            value={preset}
            onChange={(e) => {
              const [w, h] = e.target.value.split("x").map(Number);
              if (w && h) void save({ layoutWidth: w, layoutHeight: h });
            }}
          >
            {SIZES.map(([w, h]) => (
              <option key={w} value={`${w}x${h}`}>
                {w} × {h}
              </option>
            ))}
            <option value="custom" disabled>
              {t("layout.custom", { w: s.layoutWidth, h: s.layoutHeight })}
            </option>
          </GlassSelect>
          <GlassSelect
            label={t("layout.monitor")}
            value={String(s.layoutMonitor)}
            onChange={(e) => void save({ layoutMonitor: Number(e.target.value) })}
          >
            {monitors.length === 0 && <option value="0">{t("layout.primary")}</option>}
            {monitors.map((m) => (
              <option key={m.index} value={m.index}>
                {m.primary ? t("layout.primary") : t("layout.monitorN", { n: m.index + 1 })} · {m.work.w}×
                {m.work.h}
              </option>
            ))}
          </GlassSelect>
          <GlassSlider
            label={t("layout.gap")}
            min={0}
            max={32}
            value={s.layoutGap}
            display={`${s.layoutGap} px`}
            onChange={(v) => void save({ layoutGap: v })}
          />
        </div>
        <div className="grid gap-4 sm:grid-cols-2">
          <label className="flex flex-col gap-1.5">
            <span className="text-[13px] font-medium text-fg-2">{t("layout.customSize")}</span>
            <span className="flex items-center gap-2">
              <input
                type="number"
                min={160}
                max={3840}
                aria-label={t("layout.width")}
                defaultValue={s.layoutWidth}
                key={`w${s.layoutWidth}`}
                onBlur={(e) => {
                  const v = Math.round(Number(e.target.value));
                  if (v && v !== s.layoutWidth) void save({ layoutWidth: v });
                }}
                className="glass h-10 w-24 rounded-md bg-glass px-3 text-sm text-fg tabular outline-none focus-visible:outline-2 focus-visible:outline-accent"
              />
              <span className="text-fg-3">×</span>
              <input
                type="number"
                min={90}
                max={2160}
                aria-label={t("layout.height")}
                defaultValue={s.layoutHeight}
                key={`h${s.layoutHeight}`}
                onBlur={(e) => {
                  const v = Math.round(Number(e.target.value));
                  if (v && v !== s.layoutHeight) void save({ layoutHeight: v });
                }}
                className="glass h-10 w-24 rounded-md bg-glass px-3 text-sm text-fg tabular outline-none focus-visible:outline-2 focus-visible:outline-accent"
              />
            </span>
          </label>
          <div className="flex flex-col gap-1.5">
            <span className="text-[13px] font-medium text-fg-2">{t("layout.corner")}</span>
            <GlassSegmented<Corner>
              label={t("layout.corner")}
              value={s.layoutCorner}
              onChange={(v) => void save({ layoutCorner: v })}
              options={CORNERS.map((c) => ({ value: c, label: t(`layout.corner.${c}` as TKey) }))}
            />
          </div>
        </div>
        <GlassToggle
          label={t("layout.auto")}
          checked={s.layoutAuto}
          onChange={(on) => void save({ layoutAuto: on })}
          className="justify-between"
        />
        <div className="flex flex-wrap gap-2">
          <GlassButton
            variant="primary"
            disabled={busy}
            onClick={() =>
              void run(api.autoLayout, (n) => (n > 0 ? t("layout.applied", { n }) : t("layout.nothing")))
            }
          >
            <LayoutPanelTop size={15} aria-hidden />
            {t("toolbar.autoLayout")}
          </GlassButton>
          <GlassButton
            disabled={busy}
            onClick={() => void run(api.restoreLayout, (n) => t("layout.restored", { n }))}
          >
            <Undo2 size={15} aria-hidden />
            {t("layout.restore")}
          </GlassButton>
          <GlassButton
            variant="ghost"
            disabled={busy}
            onClick={() => void run(api.minimizeAllExceptMain, (n) => t("layout.minimized", { n }))}
          >
            <Minimize2 size={15} aria-hidden />
            {t("layout.minimizeExceptMain")}
          </GlassButton>
        </div>
      </div>
    </Panel>
  );
}

/** Thumbnail live & judul jendela = alias. */
export function WindowExtrasPanel({ s }: { s: AutomationSettings }) {
  const t = useT();
  const save = useSaveAutomation();
  return (
    <Panel id="auto-windows" title={t("windows.title")}>
      <div className="flex flex-col gap-4">
        <div>
          <GlassToggle
            label={t("windows.thumbnails")}
            checked={s.thumbnails}
            onChange={(on) => void save({ thumbnails: on })}
            className="w-full justify-between"
          />
          <p className="mt-1 text-xs text-fg-3">{t("windows.thumbnailsHint")}</p>
        </div>
        <div>
          <GlassToggle
            label={t("windows.rename")}
            checked={s.renameWindows}
            onChange={(on) => void save({ renameWindows: on })}
            className="w-full justify-between"
          />
          <p className="mt-1 text-xs text-fg-3">{t("windows.renameHint")}</p>
        </div>
      </div>
    </Panel>
  );
}
