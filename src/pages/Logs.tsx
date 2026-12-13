import { ArrowDownToLine, Download, FolderOpen, ScrollText, Search, Trash2 } from "lucide-react";
import { useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { EmptyState } from "@/components/common/EmptyState";
import { GlassButton, GlassChip, GlassInput, GlassPanel, GlassSelect, GlassToggle } from "@/components/glass";
import { PageHeader } from "@/components/layout/PageHeader";
import { LogRow } from "@/components/logs/LogRow";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { useLogs } from "@/stores/logs";
import { toast } from "@/stores/toast";
import type { LogFilter } from "@/types/models";

const RANK: Record<string, number> = { trace: 0, debug: 1, info: 2, warn: 3, error: 4 };
/** Baris yang dirender sekaligus (sisanya lewat "Tampilkan lebih lama"). */
const PAGE = 600;

export default function LogsPage() {
  const t = useT();
  const entries = useLogs((s) => s.entries);
  const accounts = useAccounts((s) => s.accounts);
  const [level, setLevel] = useState("info");
  const [accountId, setAccountId] = useState("");
  const [query, setQuery] = useState("");
  const [follow, setFollow] = useState(true);
  const [shown, setShown] = useState(PAGE);
  const q = useDeferredValue(query.trim());
  const searchRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    void useLogs
      .getState()
      .load()
      .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)));
  }, [t]);

  // Ctrl+F → fokus kotak cari di halaman ini (bukan pencarian bawaan WebView).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const names = useMemo(() => new Map(accounts.map((a) => [a.id, accountName(a)])), [accounts]);
  const filtered = useMemo(() => {
    const min = RANK[level] ?? 0;
    const needle = q.toLowerCase();
    return entries.filter(
      (e) =>
        (RANK[e.level] ?? 0) >= min &&
        (!accountId || e.accountId === accountId) &&
        (!needle || e.message.toLowerCase().includes(needle) || e.target.toLowerCase().includes(needle)),
    );
  }, [entries, level, accountId, q]);
  const visible = filtered.slice(-shown);

  // Ikuti log terbaru.
  useEffect(() => {
    if (follow && listRef.current) listRef.current.scrollTop = listRef.current.scrollHeight;
  }, [visible.length, follow, entries]);

  const filter: LogFilter = { level, accountId: accountId || undefined, query: q || undefined };
  const exportLogs = async () => {
    try {
      const path = await api.exportLogs(filter);
      toast.success(t("logs.exported"), path);
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };

  return (
    <>
      <PageHeader
        title={t("page.logs.title")}
        subtitle={t("page.logs.subtitle")}
        actions={
          <>
            <GlassButton
              variant="ghost"
              onClick={() =>
                void api
                  .openDataFolder("logs")
                  .catch((err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err)))
              }
            >
              <FolderOpen size={15} aria-hidden />
              {t("logs.openFolder")}
            </GlassButton>
            <GlassButton onClick={() => void exportLogs()} disabled={filtered.length === 0}>
              <Download size={15} aria-hidden />
              {t("logs.export")}
            </GlassButton>
          </>
        }
      />
      <GlassPanel className="flex flex-col gap-4 p-4">
        <div className="flex flex-wrap items-end gap-3">
          <GlassInput
            ref={searchRef}
            label={t("logs.search")}
            hideLabel
            icon={<Search size={15} />}
            placeholder={t("logs.searchPlaceholder")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && setQuery("")}
            className="min-w-[240px] flex-1"
          />
          <GlassSelect
            label={t("logs.level")}
            hideLabel
            value={level}
            onChange={(e) => setLevel(e.target.value)}
            className="w-40"
          >
            <option value="error">{t("logs.level.error")}</option>
            <option value="warn">{t("logs.level.warn")}</option>
            <option value="info">{t("logs.level.info")}</option>
            <option value="debug">{t("logs.level.all")}</option>
          </GlassSelect>
          <GlassSelect
            label={t("logs.account")}
            hideLabel
            value={accountId}
            onChange={(e) => setAccountId(e.target.value)}
            className="w-48"
          >
            <option value="">{t("logs.allAccounts")}</option>
            {accounts.map((a) => (
              <option key={a.id} value={a.id}>
                {accountName(a)}
              </option>
            ))}
          </GlassSelect>
          <GlassToggle label={t("logs.follow")} checked={follow} onChange={setFollow} />
          <GlassButton
            variant="ghost"
            size="sm"
            aria-label={t("logs.clear")}
            title={t("logs.clear")}
            onClick={() => useLogs.getState().clear()}
          >
            <Trash2 size={14} aria-hidden />
          </GlassButton>
        </div>
        <div className="flex items-center gap-2 text-xs text-fg-3">
          <GlassChip>{t("logs.count", { n: filtered.length })}</GlassChip>
          {q && <span>{t("logs.matches", { q })}</span>}
        </div>
        {filtered.length === 0 ? (
          <EmptyState
            icon={ScrollText}
            title={t("logs.emptyTitle")}
            body={entries.length ? t("logs.noMatch") : t("logs.emptyBody")}
          />
        ) : (
          <div
            ref={listRef}
            role="log"
            aria-live="off"
            aria-label={t("page.logs.title")}
            onScroll={(e) => {
              const el = e.currentTarget;
              const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
              if (atBottom !== follow) setFollow(atBottom);
            }}
            className="h-[calc(100vh-330px)] min-h-[280px] overflow-y-auto rounded-md border border-glass-border bg-black/20"
          >
            {filtered.length > visible.length && (
              <button
                type="button"
                className="w-full cursor-pointer py-2 text-xs text-accent-text hover:underline"
                onClick={() => setShown((n) => n + PAGE)}
              >
                {t("logs.older", { n: filtered.length - visible.length })}
              </button>
            )}
            {visible.map((e) => (
              <LogRow key={e.id} e={e} q={q} account={e.accountId ? names.get(e.accountId) : undefined} />
            ))}
          </div>
        )}
        {!follow && filtered.length > 0 && (
          <div className="flex justify-end">
            <GlassButton size="sm" onClick={() => setFollow(true)}>
              <ArrowDownToLine size={13} aria-hidden />
              {t("logs.jumpLatest")}
            </GlassButton>
          </div>
        )}
      </GlassPanel>
    </>
  );
}
