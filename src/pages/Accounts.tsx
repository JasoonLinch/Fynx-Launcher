import { CircleAlert, RefreshCw, Search, SearchX, UsersRound } from "lucide-react";
import { motion } from "motion/react";
import { useCallback, useMemo, useState, type KeyboardEvent, type MouseEvent } from "react";
import { AccountCard } from "@/components/accounts/AccountCard";
import { AccountDrawer } from "@/components/accounts/AccountDrawer";
import { accountMenuEntries } from "@/components/accounts/accountMenu";
import { AccountRow } from "@/components/accounts/AccountRow";
import { AccountsToolbar } from "@/components/accounts/AccountsToolbar";
import { AddAccountModal } from "@/components/accounts/add/AddAccountModal";
import { AddAccountCard } from "@/components/accounts/AddAccountCard";
import { AccountEditModal } from "@/components/accounts/edit/AccountEditModal";
import { SelectionBar } from "@/components/accounts/SelectionBar";
import { useAccountActions } from "@/components/accounts/useAccountActions";
import { useDragReorder } from "@/components/accounts/useDragReorder";
import { useVisibleAccounts } from "@/components/accounts/useVisibleAccounts";
import { EmptyState } from "@/components/common/EmptyState";
import { GlassButton, GlassInput, GlassMenu, type MenuEntry } from "@/components/glass";
import { PageHeader } from "@/components/layout/PageHeader";
import { useT } from "@/i18n";
import { cn } from "@/lib/cn";
import { staggerContainer } from "@/lib/motion";
import { inTauri } from "@/lib/tauri";
import { useAccounts } from "@/stores/accounts";
import { useInstances } from "@/stores/instances";
import { useUi } from "@/stores/ui";
import type { Account } from "@/types/models";

function LoadingGrid({ compact }: { compact: boolean }) {
  return (
    <div
      aria-busy
      className={cn(
        compact ? "flex flex-col gap-2" : "grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-3",
      )}
    >
      {Array.from({ length: compact ? 5 : 8 }, (_, i) => (
        <div key={i} className={cn("skeleton rounded-lg", compact ? "h-14" : "h-[280px]")} />
      ))}
    </div>
  );
}

export default function AccountsPage() {
  const t = useT();
  const actions = useAccountActions();
  const status = useAccounts((s) => s.status);
  const error = useAccounts((s) => s.error);
  const total = useAccounts((s) => s.accounts.length);
  const search = useAccounts((s) => s.search);
  const selected = useAccounts((s) => s.selected);
  const viewMode = useUi((s) => s.viewMode);
  const { visible, filtered } = useVisibleAccounts();
  const [menu, setMenu] = useState<{ at: { x: number; y: number }; entries: MenuEntry[] } | null>(null);

  const ids = useMemo(() => visible.map((a) => a.id), [visible]);
  const dnd = useDragReorder(ids, t("toast.reorderFailed"));
  // Drag & drop hanya aktif tanpa pencarian/filter (urutan global jadi tidak ambigu).
  const ordered = useMemo(() => {
    if (!dnd.order) return visible;
    const byId = new Map(visible.map((a) => [a.id, a]));
    return dnd.order.flatMap((id) => byId.get(id) ?? []);
  }, [visible, dnd.order]);

  const compact = viewMode === "compact";
  const selectionMode = selected.length > 0;

  const onActivate = useCallback(
    (a: Account, e: MouseEvent | KeyboardEvent) => {
      const st = useAccounts.getState();
      if (e.ctrlKey || e.metaKey) st.select(a.id, "toggle", ids);
      else if (e.shiftKey) st.select(a.id, "range", ids);
      // Saat mode pilih aktif, klik/Enter biasa menambah/melepas pilihan.
      else if (st.selected.length > 0) st.select(a.id, "toggle", ids);
      else st.openDrawer(a.id);
    },
    [ids],
  );

  const onContextMenu = useCallback(
    (a: Account, e: MouseEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const inst = useInstances.getState().byAccount[a.id];
      const at =
        e.clientX === 0 && e.clientY === 0
          ? (() => {
              const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
              return { x: r.left, y: r.bottom + 4 };
            })()
          : { x: e.clientX, y: e.clientY };
      setMenu({ at, entries: accountMenuEntries(a, inst, actions, t) });
    },
    [actions, t],
  );

  const handlers = {
    actions,
    selectionMode,
    onActivate,
    onContextMenu,
    drag: filtered ? undefined : dnd,
  };

  const onPageKey = (e: KeyboardEvent) => {
    if (e.key === "a" && (e.ctrlKey || e.metaKey) && !(e.target as HTMLElement).closest("input, textarea")) {
      e.preventDefault();
      useAccounts.getState().selectAll(ids);
    }
    if (e.key === "Escape" && selectionMode) useAccounts.getState().clearSelection();
  };

  const addAccount = () => useAccounts.getState().openAdd();

  let body: React.ReactNode;
  if (status === "error" || (!inTauri() && status !== "ready")) {
    body = (
      <EmptyState
        icon={CircleAlert}
        title={t("page.accounts.errorTitle")}
        body={error ?? t("page.accounts.errorBody")}
        actions={
          <GlassButton onClick={() => void useAccounts.getState().load()}>
            <RefreshCw size={14} aria-hidden />
            {t("action.retry")}
          </GlassButton>
        }
      />
    );
  } else if (status !== "ready") {
    body = <LoadingGrid compact={compact} />;
  } else if (total === 0) {
    body = (
      <EmptyState
        icon={UsersRound}
        title={t("page.accounts.emptyTitle")}
        body={t("page.accounts.emptyBody")}
        actions={
          <GlassButton variant="primary" onClick={addAccount}>
            {t("page.accounts.add")}
          </GlassButton>
        }
      />
    );
  } else if (visible.length === 0) {
    body = (
      <EmptyState
        icon={SearchX}
        title={t("page.accounts.noMatchTitle")}
        body={t("page.accounts.noMatchBody")}
        actions={
          <GlassButton
            onClick={() => {
              useAccounts.getState().setSearch("");
              useAccounts.getState().resetFilters();
            }}
          >
            {t("filter.reset")}
          </GlassButton>
        }
      />
    );
  } else {
    body = (
      <motion.div
        key={viewMode}
        variants={staggerContainer}
        initial="hidden"
        animate="show"
        role="list"
        aria-label={t("page.accounts.title")}
        className={cn(
          compact ? "flex flex-col gap-2" : "grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-3",
        )}
      >
        {ordered.map((a) =>
          compact ? (
            <div role="listitem" key={a.id}>
              <AccountRow account={a} selected={selected.includes(a.id)} {...handlers} />
            </div>
          ) : (
            <div role="listitem" key={a.id} className="flex">
              <AccountCard account={a} selected={selected.includes(a.id)} {...handlers} />
            </div>
          ),
        )}
        {!filtered && (
          <div role="listitem" className="flex">
            <div className="flex-1">
              <AddAccountCard onClick={addAccount} compact={compact} />
            </div>
          </div>
        )}
      </motion.div>
    );
  }

  return (
    <div onKeyDown={onPageKey} className="pb-20">
      <PageHeader
        title={t("page.accounts.title")}
        subtitle={t("page.accounts.subtitle", { n: total })}
        actions={
          <GlassInput
            label={t("page.accounts.search")}
            hideLabel
            type="search"
            placeholder={t("page.accounts.search")}
            icon={<Search size={16} />}
            value={search}
            onChange={(e) => useAccounts.getState().setSearch(e.target.value)}
            className="w-[280px]"
          />
        }
      />
      <div className="mb-4">
        <AccountsToolbar actions={actions} />
      </div>
      {filtered && status === "ready" && visible.length > 0 && (
        <p className="mb-3 text-xs text-fg-3" aria-live="polite">
          {t("page.accounts.showing", { n: visible.length, total })} · {t("page.accounts.dragDisabled")}
        </p>
      )}
      {body}
      <SelectionBar actions={actions} />
      <AccountDrawer actions={actions} />
      <AccountEditModal />
      <AddAccountModal />
      <GlassMenu
        open={menu !== null}
        at={menu?.at ?? null}
        entries={menu?.entries ?? []}
        onClose={() => setMenu(null)}
        label={t("menu.account")}
      />
    </div>
  );
}
