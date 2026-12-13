import { Filter, LayoutGrid, LayoutPanelTop, List, Power } from "lucide-react";
import { useState } from "react";
import {
  GlassButton,
  GlassMenu,
  GlassPanel,
  GlassSegmented,
  GlassToggle,
  type MenuEntry,
} from "@/components/glass";
import { MetricBar } from "@/components/metrics/MetricBar";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { useAccounts, type StatusFilter } from "@/stores/accounts";
import { useAutomation } from "@/stores/automation";
import { confirm } from "@/stores/confirm";
import { useInstances } from "@/stores/instances";
import { toast } from "@/stores/toast";
import { useUi, type ViewMode } from "@/stores/ui";
import type { AccountActions } from "./useAccountActions";

function Divider() {
  return <span aria-hidden className="hidden h-6 w-px bg-glass-border md:block" />;
}

export function AccountsToolbar({ actions }: { actions: AccountActions }) {
  const t = useT();
  const system = useInstances((s) => s.system);
  const anyActive = useInstances((s) => Object.keys(s.byAccount).length > 0);
  const viewMode = useUi((s) => s.viewMode);
  const setViewMode = useUi((s) => s.setViewMode);
  const antiAfk = useAutomation((s) => s.settings?.antiAfk ?? false);
  const headlessAll = useUi((s) => s.headlessAll);
  const filters = useAccounts((s) => s.filters);
  const groups = useAccounts((s) => s.groups);
  const accounts = useAccounts((s) => s.accounts);
  const [filterAt, setFilterAt] = useState<{ x: number; y: number } | null>(null);

  const filterCount = (filters.status !== "all" ? 1 : 0) + (filters.groupId ? 1 : 0) + (filters.tag ? 1 : 0);
  const tags = Array.from(new Set(accounts.flatMap((a) => a.tags))).sort();

  const onAntiAfk = async (on: boolean) => {
    const ui = useUi.getState();
    if (on && !ui.antiAfkDisclaimerSeen) {
      const ok = await confirm({
        title: t("antiAfk.disclaimerTitle"),
        body: t("antiAfk.disclaimerBody"),
        confirmLabel: t("antiAfk.enable"),
        cancelLabel: t("action.cancel"),
      });
      if (!ok) return;
      ui.markAntiAfkDisclaimerSeen();
    }
    try {
      await useAutomation.getState().update({ antiAfk: on });
      toast.info(t(on ? "antiAfk.on" : "antiAfk.off"));
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };

  const onAutoLayout = async () => {
    try {
      const n = await api.autoLayout();
      toast.info(n > 0 ? t("layout.applied", { n }) : t("layout.nothing"));
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };

  const onHeadlessAll = (on: boolean) => {
    useUi.getState().setHeadlessAll(on);
    api
      .setHeadless("all", on)
      .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)));
  };

  const status = (value: StatusFilter, key: Parameters<typeof t>[0]): MenuEntry => ({
    id: `st-${value}`,
    label: t(key),
    checked: filters.status === value,
    onSelect: () => useAccounts.getState().setFilters({ status: value }),
  });

  const filterEntries: MenuEntry[] = [
    { type: "label", id: "l-status", label: t("filter.status") },
    status("all", "filter.all"),
    status("running", "filter.running"),
    status("stopped", "filter.stopped"),
    { type: "label", id: "l-group", label: t("filter.group") },
    {
      id: "g-any",
      label: t("filter.anyGroup"),
      checked: filters.groupId === null,
      onSelect: () => useAccounts.getState().setFilters({ groupId: null }),
    },
    ...groups.map<MenuEntry>((g) => ({
      id: `g-${g.id}`,
      label: g.name,
      checked: filters.groupId === g.id,
      onSelect: () => useAccounts.getState().setFilters({ groupId: g.id }),
    })),
    ...(tags.length
      ? ([
          { type: "label", id: "l-tag", label: t("filter.tag") },
          {
            id: "t-any",
            label: t("filter.anyTag"),
            checked: filters.tag === null,
            onSelect: () => useAccounts.getState().setFilters({ tag: null }),
          },
          ...tags.map<MenuEntry>((tag) => ({
            id: `t-${tag}`,
            label: `#${tag}`,
            checked: filters.tag === tag,
            onSelect: () => useAccounts.getState().setFilters({ tag }),
          })),
        ] satisfies MenuEntry[])
      : []),
    { type: "separator", id: "sep" },
    {
      id: "reset",
      label: t("filter.reset"),
      disabled: filterCount === 0,
      onSelect: () => useAccounts.getState().resetFilters(),
    },
  ];

  return (
    <GlassPanel className="flex flex-wrap items-center gap-x-4 gap-y-3 rounded-lg px-4 py-3">
      <div
        className="flex flex-wrap items-center gap-x-4 gap-y-2"
        aria-label={t("toolbar.system")}
        role="group"
      >
        <MetricBar label="CPU" value={system?.cpu ?? null} />
        <MetricBar
          label={t("toolbar.memory")}
          value={system ? (system.ramUsedMb / system.ramTotalMb) * 100 : null}
        />
        <MetricBar label="GPU" value={system?.gpu ?? null} />
      </div>
      <Divider />
      <GlassToggle label="Anti-AFK" checked={antiAfk} onChange={(on) => void onAntiAfk(on)} />
      <GlassToggle label="Headless" checked={headlessAll} onChange={onHeadlessAll} />
      <Divider />
      <GlassButton size="sm" onClick={() => void onAutoLayout()}>
        <LayoutPanelTop size={14} aria-hidden />
        {t("toolbar.autoLayout")}
      </GlassButton>

      <div className="ml-auto flex items-center gap-2">
        <GlassSegmented<ViewMode>
          label={t("toolbar.view")}
          value={viewMode}
          onChange={setViewMode}
          iconOnly
          options={[
            { value: "cards", label: t("toolbar.cards"), icon: <LayoutGrid size={15} /> },
            { value: "compact", label: t("toolbar.compact"), icon: <List size={15} /> },
          ]}
        />
        <GlassButton
          size="sm"
          aria-haspopup="menu"
          aria-expanded={filterAt !== null}
          onClick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            setFilterAt(filterAt ? null : { x: r.left, y: r.bottom + 6 });
          }}
        >
          <Filter size={14} aria-hidden />
          {t("toolbar.filter")}
          {filterCount > 0 && (
            <span className="tabular rounded-pill bg-accent-strong px-1.5 text-[11px] text-white">
              {filterCount}
            </span>
          )}
        </GlassButton>
        <GlassButton size="sm" variant="danger" disabled={!anyActive} onClick={() => void actions.stopAll()}>
          <Power size={14} aria-hidden />
          {t("action.stopAll")}
        </GlassButton>
      </div>
      <GlassMenu
        open={filterAt !== null}
        at={filterAt}
        entries={filterEntries}
        onClose={() => setFilterAt(null)}
        label={t("toolbar.filter")}
      />
    </GlassPanel>
  );
}
