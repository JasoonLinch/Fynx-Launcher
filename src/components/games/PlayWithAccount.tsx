import { ChevronDown, Play } from "lucide-react";
import { useState } from "react";
import { GlassButton, GlassMenu, type MenuEntry } from "@/components/glass";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { useInstances } from "@/stores/instances";
import { toast } from "@/stores/toast";
import type { Target } from "@/types/models";

type Props = {
  target: Target;
  label?: string;
  size?: "sm" | "md";
  variant?: "primary" | "default" | "ghost";
  disabled?: boolean;
};

/** Tombol "Play / Join dengan akun…" → menu akun; akun yang sedang berjalan dinonaktifkan. */
export function PlayWithAccount({ target, label, size = "md", variant = "primary", disabled }: Props) {
  const t = useT();
  const accounts = useAccounts((s) => s.accounts);
  const byAccount = useInstances((s) => s.byAccount);
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);

  const play = async (id: string, name: string) => {
    try {
      await api.startAccount(id, target);
      toast.info(t("games.queued", { name }));
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };

  const entries: MenuEntry[] =
    accounts.length === 0
      ? [{ id: "none", label: t("games.noAccounts"), disabled: true }]
      : accounts.map((a) => {
          const busy = byAccount[a.id] !== undefined;
          return {
            id: a.id,
            label: accountName(a),
            hint: busy ? t("games.accountBusy") : a.isMain ? "MAIN" : undefined,
            disabled: busy,
            onSelect: () => void play(a.id, accountName(a)),
          };
        });

  return (
    <>
      <GlassButton
        size={size}
        variant={variant}
        disabled={disabled}
        aria-haspopup="menu"
        aria-expanded={at !== null}
        onClick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          setAt(at ? null : { x: r.left, y: r.bottom + 6 });
        }}
      >
        <Play size={14} aria-hidden />
        {label ?? t("games.play")}
        <ChevronDown size={13} aria-hidden />
      </GlassButton>
      <GlassMenu
        open={at !== null}
        at={at}
        entries={entries}
        onClose={() => setAt(null)}
        label={t("games.pickAccount")}
      />
    </>
  );
}
