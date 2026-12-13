import { Loader2, RefreshCw, Wifi } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { GlassButton } from "@/components/glass";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import type { ServerInfo } from "@/types/models";
import { PlayWithAccount } from "./PlayWithAccount";

export function ServerRow({
  players,
  max,
  children,
}: {
  players: number;
  max: number;
  children: React.ReactNode;
}) {
  const pct = max > 0 ? Math.min(100, (players / max) * 100) : 0;
  return (
    <li className="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-md border border-glass-border bg-glass px-3 py-2.5">
      <div className="w-32 shrink-0">
        <div className="flex justify-between text-xs text-fg-2 tabular">
          <span>
            {players}/{max}
          </span>
        </div>
        <div className="mt-1 h-1.5 overflow-hidden rounded-pill bg-black/25" aria-hidden>
          <div className="h-full rounded-pill bg-accent" style={{ width: `${pct}%` }} />
        </div>
      </div>
      {children}
    </li>
  );
}

/** Daftar server publik (yang belum penuh) + "Join dengan akun…" per server. */
export function PublicServers({ placeId }: { placeId: number }) {
  const t = useT();
  const [servers, setServers] = useState<ServerInfo[]>([]);
  const [cursor, setCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Hanya set state di callback promise (aman dipanggil dari effect).
  const fetchPage = useCallback(
    (from: string | null) => {
      api
        .publicServers(placeId, from)
        .then((page) => {
          setServers((prev) => (from ? [...prev, ...page.servers] : page.servers));
          setCursor(page.nextCursor);
          setError(null);
        })
        .catch((err: unknown) => setError(errorMessage(err)))
        .finally(() => setLoading(false));
    },
    [placeId],
  );

  useEffect(() => fetchPage(null), [fetchPage]);

  const load = (from: string | null) => {
    setLoading(true);
    setError(null);
    fetchPage(from);
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-2">
        <p className="text-sm text-fg-2">{t("servers.publicHint")}</p>
        <GlassButton size="sm" variant="ghost" disabled={loading} onClick={() => load(null)}>
          <RefreshCw size={14} aria-hidden />
          {t("servers.refresh")}
        </GlassButton>
      </div>
      {error && <p className="text-sm text-danger">{error}</p>}
      {!loading && !error && servers.length === 0 && <p className="text-sm text-fg-3">{t("servers.none")}</p>}
      <ul className="flex flex-col gap-2">
        {servers.map((s) => (
          <ServerRow key={s.id} players={s.playing} max={s.maxPlayers}>
            <span
              className="flex w-20 items-center gap-1 text-xs text-fg-2 tabular"
              title={t("servers.ping")}
            >
              <Wifi size={12} aria-hidden />
              {s.ping !== null ? `${s.ping} ms` : "—"}
            </span>
            <span className="w-16 text-xs text-fg-3 tabular">
              {s.fps !== null ? `${Math.round(s.fps)} FPS` : ""}
            </span>
            <span className="min-w-0 flex-1 truncate font-mono text-[11px] text-fg-3" title={s.id}>
              {s.id}
            </span>
            <PlayWithAccount
              size="sm"
              variant="default"
              label={t("servers.join")}
              target={{ kind: "job", placeId, code: s.id }}
            />
          </ServerRow>
        ))}
      </ul>
      {loading && (
        <p className="flex items-center gap-2 text-sm text-fg-3">
          <Loader2 size={14} className="animate-spin" aria-hidden />
          {t("servers.loading")}
        </p>
      )}
      {!loading && cursor && (
        <GlassButton variant="ghost" className="self-center" onClick={() => load(cursor)}>
          {t("servers.more")}
        </GlassButton>
      )}
    </div>
  );
}
