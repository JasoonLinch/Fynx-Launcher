import { RotateCcw, Save, SlidersHorizontal, Volume2, VolumeX } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useMemo, useState } from "react";
import { AccountAvatar } from "@/components/accounts/AccountAvatar";
import { EmptyState } from "@/components/common/EmptyState";
import { GlassButton, GlassChip, GlassPanel, GlassSelect, GlassSlider } from "@/components/glass";
import { PageHeader } from "@/components/layout/PageHeader";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { fadeUp, staggerContainer } from "@/lib/motion";
import { accountName, useAccounts } from "@/stores/accounts";
import { useInstances } from "@/stores/instances";
import { toast } from "@/stores/toast";
import type { MixerDraftItem, MixerItem } from "@/types/models";

const FPS_OPTIONS = [30, 60, 120, 144, 240];

const toDraft = (items: MixerItem[]): MixerDraftItem[] =>
  items.map(({ accountId, volume, muted, fpsCap, graphicsLevel }) => ({
    accountId,
    volume,
    muted,
    fpsCap,
    graphicsLevel,
  }));

/** Mixer (spec §9.4): perubahan berupa draft, baru diterapkan & disimpan lewat "Apply & Save". */
export default function MixerPage() {
  const t = useT();
  const [items, setItems] = useState<MixerItem[] | null>(null);
  const [draft, setDraft] = useState<MixerDraftItem[]>([]);
  const [busy, setBusy] = useState(false);
  const accounts = useAccounts((s) => s.accounts);
  // Daftar instance berjalan (berubah saat ada yang start/stop).
  const runningKey = useInstances((s) =>
    Object.entries(s.byAccount)
      .filter(([, v]) => v.status === "running")
      .map(([k]) => k)
      .sort()
      .join(","),
  );

  useEffect(() => {
    let alive = true;
    api
      .getMixer()
      .then((next) => {
        if (!alive) return;
        setItems(next);
        setDraft(toDraft(next));
      })
      .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)));
    return () => {
      alive = false;
    };
  }, [t, runningKey]);

  const dirty = useMemo(() => items !== null && JSON.stringify(draft) !== JSON.stringify(toDraft(items)), [draft, items]);
  const patch = (id: string, p: Partial<MixerDraftItem>) =>
    setDraft((d) => d.map((x) => (x.accountId === id ? { ...x, ...p } : x)));

  const apply = async () => {
    setBusy(true);
    try {
      const next = await api.applyMixer(draft);
      setItems(next);
      setDraft(toDraft(next));
      await useAccounts.getState().load();
      toast.success(t("mixer.saved"));
    } catch (err) {
      toast.error(t("toast.saveFailed"), errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const actions = (
    <div className="flex gap-2">
      <GlassButton variant="ghost" disabled={!dirty || busy} onClick={() => items && setDraft(toDraft(items))}>
        <RotateCcw size={15} aria-hidden />
        {t("mixer.reset")}
      </GlassButton>
      <GlassButton variant="primary" disabled={!dirty || busy} onClick={() => void apply()}>
        <Save size={15} aria-hidden />
        {t("mixer.apply")}
      </GlassButton>
    </div>
  );

  return (
    <>
      <PageHeader title={t("page.mixer.title")} subtitle={t("page.mixer.subtitle")} actions={actions} />
      <motion.div variants={staggerContainer} initial="hidden" animate="show" className="flex flex-col gap-4">
        {items !== null && items.length === 0 && (
          <EmptyState icon={SlidersHorizontal} title={t("page.mixer.emptyTitle")} body={t("page.mixer.emptyBody")} />
        )}
        {items && items.length > 0 && (
          <motion.p variants={fadeUp} className="text-xs text-fg-3">
            {t("mixer.note")}
          </motion.p>
        )}
        <div className="grid gap-4 lg:grid-cols-2">
          {items?.map((item) => {
            const d = draft.find((x) => x.accountId === item.accountId);
            const acc = accounts.find((a) => a.id === item.accountId);
            if (!d) return null;
            const fpsValue = d.fpsCap === null ? "global" : String(d.fpsCap);
            return (
              <motion.div key={item.accountId} variants={fadeUp}>
                <GlassPanel className="flex flex-col gap-5 p-5">
                  <div className="flex items-center gap-3">
                    {acc && <AccountAvatar account={acc} size={40} />}
                    <div className="min-w-0 flex-1">
                      <h2 className="truncate text-sm font-semibold text-fg">{acc ? accountName(acc) : item.accountId}</h2>
                      <p className="tabular text-xs text-fg-3">PID {item.pid}</p>
                    </div>
                    {!item.audioActive && <GlassChip tone="neutral">{t("mixer.noAudio")}</GlassChip>}
                  </div>

                  <div className="flex items-end gap-3">
                    <div className="min-w-0 flex-1">
                      <GlassSlider
                        label={t("mixer.volume")}
                        value={Math.round(d.volume * 100)}
                        min={0}
                        max={100}
                        disabled={d.muted}
                        display={d.muted ? t("mixer.muted") : `${Math.round(d.volume * 100)}%`}
                        onChange={(v) => patch(item.accountId, { volume: v / 100 })}
                      />
                    </div>
                    <GlassButton
                      size="icon"
                      variant={d.muted ? "danger" : "ghost"}
                      aria-pressed={d.muted}
                      aria-label={d.muted ? t("mixer.unmute") : t("mixer.mute")}
                      onClick={() => patch(item.accountId, { muted: !d.muted })}
                    >
                      {d.muted ? <VolumeX size={16} aria-hidden /> : <Volume2 size={16} aria-hidden />}
                    </GlassButton>
                  </div>

                  <div className="grid gap-4 sm:grid-cols-2">
                    <GlassSelect
                      label={t("perf.fps")}
                      value={FPS_OPTIONS.includes(d.fpsCap ?? -1) || d.fpsCap === null || d.fpsCap === 0 ? fpsValue : "keep"}
                      onChange={(e) => {
                        const v = e.target.value;
                        if (v !== "keep") patch(item.accountId, { fpsCap: v === "global" ? null : Number(v) });
                      }}
                    >
                      <option value="global">{t("mixer.followGlobal")}</option>
                      {FPS_OPTIONS.map((f) => (
                        <option key={f} value={f}>
                          {f} FPS
                        </option>
                      ))}
                      <option value="0">{t("perf.unlimited")}</option>
                      {d.fpsCap !== null && d.fpsCap !== 0 && !FPS_OPTIONS.includes(d.fpsCap) && (
                        <option value="keep">{`${d.fpsCap} FPS`}</option>
                      )}
                    </GlassSelect>
                    <GlassSlider
                      label={t("perf.graphics")}
                      value={d.graphicsLevel ?? 0}
                      min={0}
                      max={10}
                      display={d.graphicsLevel === null ? t("mixer.auto") : String(d.graphicsLevel)}
                      onChange={(v) => patch(item.accountId, { graphicsLevel: v === 0 ? null : v })}
                    />
                  </div>
                </GlassPanel>
              </motion.div>
            );
          })}
        </div>
      </motion.div>
    </>
  );
}
