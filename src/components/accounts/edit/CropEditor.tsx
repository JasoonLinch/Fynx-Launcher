import { Camera } from "lucide-react";
import { useRef, useState, type PointerEvent } from "react";
import { GlassButton } from "@/components/glass";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { useAccounts } from "@/stores/accounts";
import { useInstances } from "@/stores/instances";
import type { Crop } from "@/types/models";

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

/**
 * Pilih area crop tracking dengan menyeret di atas screenshot jendela akun.
 * Screenshot hanya di memori (data URL) — tidak disimpan.
 */
export function CropEditor({ crop, onChange }: { crop: Crop; onChange: (c: Crop) => void }) {
  const t = useT();
  const accountId = useAccounts((s) => s.edit?.id ?? null);
  const running = useInstances((s) => (accountId ? s.byAccount[accountId]?.status === "running" : false));
  const [shot, setShot] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const start = useRef<{ x: number; y: number } | null>(null);

  const capture = async () => {
    if (!accountId) return;
    setBusy(true);
    setError(null);
    try {
      setShot(await api.capturePreview(accountId));
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const point = (e: PointerEvent) => {
    const r = box.current?.getBoundingClientRect();
    if (!r || r.width === 0 || r.height === 0) return { x: 0, y: 0 };
    return { x: clamp01((e.clientX - r.left) / r.width), y: clamp01((e.clientY - r.top) / r.height) };
  };

  const drag = (e: PointerEvent) => {
    const s = start.current;
    if (!s) return;
    const p = point(e);
    onChange({
      x: Math.min(s.x, p.x),
      y: Math.min(s.y, p.y),
      w: Math.max(0.02, Math.abs(p.x - s.x)),
      h: Math.max(0.02, Math.abs(p.y - s.y)),
    });
  };

  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <GlassButton size="sm" disabled={!running || busy} onClick={() => void capture()}>
          <Camera size={13} aria-hidden />
          {shot ? t("crop.refresh") : t("crop.capture")}
        </GlassButton>
        <GlassButton size="sm" variant="ghost" onClick={() => onChange({ x: 0, y: 0, w: 1, h: 1 })}>
          {t("crop.full")}
        </GlassButton>
        {!running && <span className="text-xs text-fg-3">{t("crop.needRunning")}</span>}
      </div>
      {error && (
        <p role="alert" className="text-xs text-danger">
          {error}
        </p>
      )}
      {shot && (
        <div
          ref={box}
          role="application"
          aria-label={t("crop.area")}
          className="relative cursor-crosshair touch-none overflow-hidden rounded-md border border-glass-border select-none"
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            start.current = point(e);
          }}
          onPointerMove={drag}
          onPointerUp={() => {
            start.current = null;
          }}
        >
          <img src={shot} alt="" draggable={false} className="block w-full" />
          {/* Area di luar crop digelapkan */}
          <div
            className="pointer-events-none absolute border-2 border-accent"
            style={{
              left: `${crop.x * 100}%`,
              top: `${crop.y * 100}%`,
              width: `${crop.w * 100}%`,
              height: `${crop.h * 100}%`,
              boxShadow: "0 0 0 9999px rgb(0 0 0 / 0.55)",
            }}
          />
        </div>
      )}
    </div>
  );
}
