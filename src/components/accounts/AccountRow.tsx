import { MoreHorizontal, Play, Square } from "lucide-react";
import { motion } from "motion/react";
import { GlassButton, SelectCheck } from "@/components/glass";
import { useCursorGlow } from "@/hooks/useCursorGlow";
import { useT } from "@/i18n";
import { cn } from "@/lib/cn";
import { fadeUp } from "@/lib/motion";
import { accountName } from "@/stores/accounts";
import type { Account } from "@/types/models";
import { AccountAvatar } from "./AccountAvatar";
import { MainChip, MetricsLine, SecondaryBadges, StatusBadge, TargetChips, useLive } from "./AccountParts";
import type { ItemHandlers } from "./AccountCard";
import type { AccountActions } from "./useAccountActions";

type Props = ItemHandlers & {
  account: Account;
  selected: boolean;
  selectionMode: boolean;
  actions: AccountActions;
};

/** Baris kaca untuk tampilan Compact. */
export function AccountRow({
  account: a,
  selected,
  selectionMode,
  actions,
  onActivate,
  onContextMenu,
  drag,
}: Props) {
  const t = useT();
  const live = useLive(a.id);
  const glow = useCursorGlow<HTMLElement>();
  const running = live.inst?.status === "running";
  const launching = live.inst?.status === "launching";
  const name = accountName(a);

  return (
    <motion.div layout="position" variants={fadeUp}>
      <article
        aria-label={`${name}, ${running ? t("status.running") : t("status.notRunning")}`}
        draggable={!!drag}
        onDragStart={drag ? (e) => drag.onDragStart(a.id, e) : undefined}
        onDragOver={drag ? (e) => drag.onDragOver(a.id, e) : undefined}
        onDragEnd={drag?.onDragEnd}
        onPointerMove={glow}
        onClick={(e) => onActivate(a, e)}
        onContextMenu={(e) => onContextMenu(a, e)}
        className={cn(
          "glass glass-interactive group grid cursor-pointer grid-cols-[auto_minmax(150px,1.3fr)_minmax(0,1.4fr)_minmax(150px,1fr)_auto] items-center gap-4 rounded-md px-3 py-2.5",
          running && "glow-running",
          launching && "launching-shimmer",
          selected && "outline-2 outline-accent",
          drag?.draggingId === a.id && "opacity-40",
        )}
      >
        <div className="relative">
          <AccountAvatar account={a} size={36} />
          {(selected || selectionMode) && (
            <SelectCheck checked={selected} className="absolute -right-1 -bottom-1 h-4 w-4" />
          )}
        </div>
        <div className="min-w-0">
          <div className="flex min-w-0 items-center gap-1.5">
            <h3 className="min-w-0 truncate text-sm font-semibold text-fg">
              {/* Tombol nama = titik fokus keyboard/screen reader; Ctrl/Shift tetap berlaku. */}
              <button
                type="button"
                aria-pressed={selectionMode ? selected : undefined}
                aria-label={t("action.openDetail", { name })}
                onClick={(e) => {
                  e.stopPropagation();
                  onActivate(a, e);
                }}
                className="max-w-full cursor-pointer truncate rounded-xs text-left"
              >
                {name}
              </button>
            </h3>
            {a.isMain && <MainChip />}
          </div>
          <p className="tabular truncate text-xs text-fg-3">
            @{a.username} · ID {a.robloxUserId}
          </p>
        </div>
        <div className="flex min-w-0 flex-wrap items-center gap-1.5">
          <StatusBadge account={a} live={live} />
          <SecondaryBadges live={live} />
          <TargetChips account={a} max={1} />
        </div>
        <MetricsLine live={live} />
        <div className="flex items-center gap-1" onClick={(e) => e.stopPropagation()}>
          <GlassButton
            size="sm"
            variant={running || launching ? "danger" : "primary"}
            className="w-[92px]"
            onClick={() => actions.toggle(a)}
          >
            {running || launching ? <Square size={13} aria-hidden /> : <Play size={13} aria-hidden />}
            {launching ? t("action.cancel") : running ? t("action.stop") : t("action.start")}
          </GlassButton>
          <GlassButton
            size="icon"
            variant="ghost"
            aria-label={t("action.moreNamed", { name })}
            onClick={(e) => onContextMenu(a, e)}
          >
            <MoreHorizontal size={16} aria-hidden />
          </GlassButton>
        </div>
      </article>
    </motion.div>
  );
}
