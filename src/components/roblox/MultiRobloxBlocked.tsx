import { TriangleAlert } from "lucide-react";
import { useState } from "react";
import { GlassButton, GlassModal } from "@/components/glass";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { confirm } from "@/stores/confirm";
import { useRoblox } from "@/stores/roblox";
import { toast } from "@/stores/toast";
import type { MultiRobloxStatus } from "@/types/models";

/** Isi peringatan: Roblox lain memegang singleton → tutup dulu lalu Coba lagi. */
export function BlockedNotice({ status }: { status: MultiRobloxStatus }) {
  const t = useT();
  const [busy, setBusy] = useState<"retry" | "close" | null>(null);
  const store = status.blockers.some((b) => b.store);

  const retry = async () => {
    setBusy("retry");
    try {
      const st = await useRoblox.getState().setMulti(true);
      if (st.holding) {
        toast.success(t("roblox.multiActive"));
        useRoblox.getState().setBlockedOpen(false);
      } else {
        toast.warning(t("roblox.stillBlocked"));
      }
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    } finally {
      setBusy(null);
    }
  };

  const closeAll = async () => {
    const ok = await confirm({
      title: t("roblox.closeTitle"),
      body: t("roblox.closeBody", { n: status.blockers.length }),
      confirmLabel: t("roblox.closeConfirm"),
      cancelLabel: t("action.cancel"),
      danger: true,
    });
    if (!ok) return;
    setBusy("close");
    try {
      const n = await api.closeForeignRoblox();
      toast.info(t("roblox.closedN", { n }));
      await new Promise((r) => window.setTimeout(r, 800));
      await retry();
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="flex gap-3 rounded-md bg-[color-mix(in_srgb,var(--warning)_12%,transparent)] p-3 text-[13px] text-fg-2">
        <TriangleAlert size={18} className="mt-0.5 shrink-0 text-warning" aria-hidden />
        <div className="flex flex-col gap-1">
          <p>{t("roblox.blockedBody", { n: status.blockers.length })}</p>
          {(store || status.trayAutostart) && <p>{t("roblox.trayHint")}</p>}
        </div>
      </div>
      <div className="flex flex-wrap gap-2">
        <GlassButton variant="primary" disabled={busy !== null} onClick={() => void retry()}>
          {busy === "retry" ? t("roblox.retrying") : t("roblox.retry")}
        </GlassButton>
        {status.blockers.length > 0 && (
          <GlassButton variant="danger" disabled={busy !== null} onClick={() => void closeAll()}>
            {t("roblox.closeConfirm")}
          </GlassButton>
        )}
      </div>
    </div>
  );
}

/** Dialog saat app dibuka dan Roblox sudah berjalan lebih dulu (spec §7.2). */
export function MultiRobloxBlockedDialog() {
  const t = useT();
  const open = useRoblox((s) => s.blockedOpen);
  const status = useRoblox((s) => s.status);
  const close = () => useRoblox.getState().setBlockedOpen(false);
  return (
    <GlassModal
      open={open && !!status && !status.holding}
      onClose={close}
      size="sm"
      title={t("roblox.blockedTitle")}
      closeLabel={t("action.close")}
      footer={
        <GlassButton variant="ghost" onClick={close}>
          {t("roblox.later")}
        </GlassButton>
      }
    >
      {status && <BlockedNotice status={status} />}
    </GlassModal>
  );
}
