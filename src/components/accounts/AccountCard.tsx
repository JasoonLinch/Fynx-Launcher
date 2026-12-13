import { Pencil, Play, Square, Trash2 } from "lucide-react";
import { motion } from "motion/react";
import type { DragEvent, KeyboardEvent, MouseEvent } from "react";
import { GlassButton, GlassTooltip, SelectCheck } from "@/components/glass";
import { useCursorGlow } from "@/hooks/useCursorGlow";
import { useT } from "@/i18n";
import { cn } from "@/lib/cn";
import { fadeUp } from "@/lib/motion";
import { accountName, useAccounts } from "@/stores/accounts";
import { useInstances } from "@/stores/instances";
import type { Account } from "@/types/models";
import { AccountAvatar, accountBackdrop } from "./AccountAvatar";
import { MainChip, MetricsLine, SecondaryBadges, StatusBadge, TargetChips, useLive } from "./AccountParts";
import type { AccountActions } from "./useAccountActions";

export type ItemHandlers = {
  onActivate: (a: Account, e: MouseEvent | KeyboardEvent) => void;
  onContextMenu: (a: Account, e: MouseEvent) => void;
  drag?: {
    onDragStart: (id: string, e: DragEvent) => void;
    onDragOver: (id: string, e: DragEvent) => void;
    onDragEnd: () => void;
    draggingId: string | null;
  };
};

type Props = ItemHandlers & {
  account: Account;
  selected: boolean;
  selectionMode: boolean;
  actions: AccountActions;
};

/** Di atas thumbnail terang, chip kaca tembus pandang sulit dibaca → beri dasar gelap. */
const ON_IMAGE = "[&>*]:bg-black/65! [&>*]:backdrop-blur-sm";

export function AccountCard({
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
  const thumb = useInstances((s) => (running ? s.thumbs[a.id] : undefined));

  return (
    <motion.div layout="position" variants={fadeUp} className="flex min-w-0 flex-1">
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
          "glass glass-interactive group flex w-full cursor-pointer flex-col gap-3 rounded-lg p-3 outline-offset-2 has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-accent",
          running && "glow-running",
          launching && "launching-shimmer",
          selected && "outline-2 outline-accent",
          drag?.draggingId === a.id && "opacity-40",
        )}
      >
        {/* Thumbnail live (Automation) atau avatar di atas latar warna akun */}
        <div
          className="relative flex aspect-[16/9] items-center justify-center overflow-hidden rounded-md border border-white/10"
          style={{ background: accountBackdrop(a.username) }}
        >
          {thumb ? (
            <img
              src={thumb}
              alt=""
              className="absolute inset-0 h-full w-full object-cover"
              draggable={false}
            />
          ) : (
            <AccountAvatar account={a} size={58} />
          )}
          <div
            className={cn(
              "absolute top-2 left-2 flex max-w-[calc(100%-40px)] flex-wrap gap-1",
              thumb && ON_IMAGE,
            )}
          >
            <StatusBadge account={a} live={live} />
          </div>
          <div
            className={cn("absolute right-2 bottom-2 flex flex-wrap justify-end gap-1", thumb && ON_IMAGE)}
          >
            <SecondaryBadges live={live} />
          </div>
          <SelectCheck
            checked={selected}
            className={cn(
              "absolute top-2 right-2 transition-opacity",
              selected || selectionMode ? "opacity-100" : "opacity-0 group-hover:opacity-100",
            )}
          />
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
            {a.alias ? `@${a.username} · ` : ""}ID {a.robloxUserId}
          </p>
        </div>

        <TargetChips account={a} />
        <MetricsLine live={live} />

        <div className="mt-auto flex items-center gap-1.5" onClick={(e) => e.stopPropagation()}>
          <GlassButton
            size="sm"
            variant={running || launching ? "danger" : "primary"}
            className="flex-1"
            onClick={() => actions.toggle(a)}
          >
            {running || launching ? <Square size={13} aria-hidden /> : <Play size={13} aria-hidden />}
            {launching ? t("action.cancel") : running ? t("action.stop") : t("action.start")}
          </GlassButton>
          <GlassTooltip label={t("action.edit")}>
            <GlassButton
              size="icon"
              variant="ghost"
              aria-label={t("action.editNamed", { name })}
              onClick={() => useAccounts.getState().openEdit(a.id)}
            >
              <Pencil size={15} aria-hidden />
            </GlassButton>
          </GlassTooltip>
          <GlassTooltip label={t("action.delete")}>
            <GlassButton
              size="icon"
              variant="ghost"
              className="hover:text-danger"
              aria-label={t("action.deleteNamed", { name })}
              onClick={() => void actions.remove(a)}
            >
              <Trash2 size={15} aria-hidden />
            </GlassButton>
          </GlassTooltip>
        </div>
      </article>
    </motion.div>
  );
}
