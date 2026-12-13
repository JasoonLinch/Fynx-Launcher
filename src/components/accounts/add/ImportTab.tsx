import { FileUp, LoaderCircle } from "lucide-react";
import { useEffect, useState } from "react";
import { GlassButton, GlassChip, SelectCheck } from "@/components/glass";
import { useT, type TKey } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { cn } from "@/lib/cn";
import { useAccounts } from "@/stores/accounts";
import { toast } from "@/stores/toast";
import type { ImportPreview, ImportStatus } from "@/types/models";

const STATUS: Record<ImportStatus, { key: TKey; tone: "success" | "accent" | "danger" | "warning" | "neutral" }> = {
  ready: { key: "import.ready", tone: "success" },
  exists: { key: "import.exists", tone: "accent" },
  invalid: { key: "import.invalid", tone: "danger" },
  locked: { key: "import.locked", tone: "warning" },
  error: { key: "import.error", tone: "neutral" },
};

const selectable = (p: ImportPreview) => p.id !== null && (p.status === "ready" || p.status === "exists");

/** Import dari Vanta Manager: pindai → pratinjau (valid/tidak) → pilih → impor. File Vanta tidak diubah. */
export function ImportTab({ onDone }: { onDone: () => void }) {
  const t = useT();
  const [rows, setRows] = useState<ImportPreview[] | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<"scan" | "import" | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Cookie pratinjau yang tidak diimpor dibuang di backend saat tab/modal ditutup.
  useEffect(() => () => void api.cancelVantaImport().catch(() => undefined), []);

  const scan = async () => {
    setBusy("scan");
    setError(null);
    try {
      const list = await api.previewVantaImport();
      setRows(list);
      setPicked(new Set(list.filter((p) => p.status === "ready" && p.id).map((p) => p.id as string)));
    } catch (err) {
      setRows(null);
      setError(errorMessage(err));
    } finally {
      setBusy(null);
    }
  };

  const toggle = (id: string) =>
    setPicked((s) => {
      const next = new Set(s);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const runImport = async () => {
    setBusy("import");
    try {
      const r = await api.importVanta([...picked]);
      await useAccounts.getState().load();
      const title = t("import.done", { n: r.imported, m: r.updated });
      if (r.failed.length) toast.warning(title, r.failed.join("\n"));
      else toast.success(title);
      onDone();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(null);
    }
  };

  if (!rows) {
    return (
      <div className="flex flex-col items-center gap-4 py-4 text-center">
        <span className="glass flex h-14 w-14 items-center justify-center rounded-pill text-accent-text" aria-hidden>
          {busy === "scan" ? <LoaderCircle size={24} className="animate-spin" /> : <FileUp size={24} />}
        </span>
        <div className="max-w-sm">
          <h3 className="text-sm font-semibold text-fg">{t("import.title")}</h3>
          <p className="mt-1 text-[13px] text-fg-2">{t("import.body")}</p>
        </div>
        {error && (
          <p role="alert" className="max-w-sm text-[13px] text-danger">
            {error}
          </p>
        )}
        <GlassButton variant="primary" onClick={() => void scan()} disabled={busy !== null}>
          {busy === "scan" ? t("import.scanning") : t("import.scan")}
        </GlassButton>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      {rows.length === 0 ? (
        <p className="py-6 text-center text-[13px] text-fg-2">{t("import.empty")}</p>
      ) : (
        <ul className="flex max-h-[340px] flex-col gap-1.5 overflow-y-auto pr-1" aria-label={t("import.listLabel")}>
          {rows.map((p) => {
            const can = selectable(p);
            const on = !!p.id && picked.has(p.id);
            const s = STATUS[p.status];
            const name = p.displayName ?? p.username ?? t("import.unknown", { n: p.index + 1 });
            return (
              <li key={p.index}>
                <button
                  type="button"
                  role="checkbox"
                  aria-checked={on}
                  disabled={!can}
                  onClick={() => p.id && toggle(p.id)}
                  className={cn(
                    "glass flex w-full items-center gap-3 rounded-md px-3 py-2 text-left",
                    can ? "glass-interactive" : "opacity-70",
                  )}
                >
                  {can ? <SelectCheck checked={on} /> : <span className="w-5" aria-hidden />}
                  <span className="h-9 w-9 shrink-0 overflow-hidden rounded-pill bg-glass">
                    {p.avatarUrl && <img src={p.avatarUrl} alt="" className="h-full w-full object-cover" />}
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-sm font-medium text-fg">{name}</span>
                    <span className="block truncate text-xs text-fg-3">
                      {p.message ?? (p.username ? `@${p.username} · ID ${p.userId ?? "?"}` : "")}
                    </span>
                  </span>
                  <GlassChip tone={s.tone}>{t(s.key)}</GlassChip>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {error && (
        <p role="alert" className="text-[13px] text-danger">
          {error}
        </p>
      )}
      <div className="flex items-center justify-between gap-3">
        <GlassButton variant="ghost" onClick={() => void scan()} disabled={busy !== null}>
          {t("import.rescan")}
        </GlassButton>
        <GlassButton variant="primary" onClick={() => void runImport()} disabled={busy !== null || picked.size === 0}>
          {busy === "import" ? t("import.importing") : t("import.importN", { n: picked.size })}
        </GlassButton>
      </div>
    </div>
  );
}
