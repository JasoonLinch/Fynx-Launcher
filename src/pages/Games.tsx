import { CircleAlert, Gamepad2, RefreshCw, Search, Star } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { EmptyState } from "@/components/common/EmptyState";
import { GameDetailView } from "@/components/games/GameDetailView";
import { GameTile, type TileGame } from "@/components/games/GameTile";
import { GlassButton, GlassInput, GlassTabs } from "@/components/glass";
import { PageHeader } from "@/components/layout/PageHeader";
import { useT } from "@/i18n";
import { staggerContainer } from "@/lib/motion";
import { api, errorMessage } from "@/lib/tauri";
import { useGames, type GamesTab } from "@/stores/games";
import type { GameSummary } from "@/types/models";

function Grid({ games }: { games: TileGame[] }) {
  return (
    <motion.div
      key={games
        .map((g) => g.placeId)
        .join(",")
        .slice(0, 64)}
      variants={staggerContainer}
      initial="hidden"
      animate="show"
      className="grid grid-cols-[repeat(auto-fill,minmax(160px,1fr))] gap-3"
    >
      {games.map((g) => (
        <GameTile key={g.placeId} game={g} />
      ))}
    </motion.div>
  );
}

function Skeleton() {
  return (
    <div className="grid grid-cols-[repeat(auto-fill,minmax(160px,1fr))] gap-3" aria-hidden>
      {Array.from({ length: 12 }, (_, i) => (
        <div key={i} className="glass h-[240px] animate-pulse rounded-xl" />
      ))}
    </div>
  );
}

/** Chart (Top Playing/Rated/Earning), pencarian, favorit, dan detail game (spec §7.10). */
export default function GamesPage() {
  const t = useT();
  const tab = useGames((s) => s.tab);
  const query = useGames((s) => s.query);
  const openPlace = useGames((s) => s.openPlace);
  const charts = useGames((s) => s.charts);
  const favorites = useGames((s) => s.favorites);
  const [error, setError] = useState<string | null>(null);
  const [results, setResults] = useState<GameSummary[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [reload, setReload] = useState(0);

  // Chart aktif / favorit.
  useEffect(() => {
    const g = useGames.getState();
    const job = tab === "favorites" ? g.loadFavorites() : g.loadChart(tab, reload > 0);
    job.then(() => setError(null)).catch((err: unknown) => setError(errorMessage(err)));
  }, [tab, reload]);

  // Pencarian dengan debounce.
  useEffect(() => {
    const q = query.trim();
    if (q.length < 2) return;
    let alive = true;
    const handle = window.setTimeout(() => {
      setSearching(true);
      api
        .searchGames(q)
        .then((r) => {
          if (!alive) return;
          setResults(r);
          setError(null);
        })
        .catch((err: unknown) => alive && setError(errorMessage(err)))
        .finally(() => alive && setSearching(false));
    }, 350);
    return () => {
      alive = false;
      window.clearTimeout(handle);
    };
  }, [query]);

  if (openPlace !== null) return <GameDetailView key={openPlace} placeId={openPlace} />;

  const searchMode = query.trim().length >= 2;
  const list: TileGame[] | undefined = searchMode
    ? (results ?? undefined)
    : tab === "favorites"
      ? favorites.map((f) => ({ ...f, favorite: true }))
      : charts[tab];
  const loading = searchMode ? searching && !results : list === undefined && !error;

  return (
    <>
      <PageHeader
        title={t("page.games.title")}
        subtitle={t("page.games.subtitle")}
        actions={
          <GlassInput
            label={t("games.search")}
            hideLabel
            placeholder={t("games.searchPlaceholder")}
            icon={<Search size={15} />}
            className="w-72"
            value={query}
            onChange={(e) => {
              useGames.getState().setQuery(e.target.value);
              if (e.target.value.trim().length < 2) setResults(null);
            }}
          />
        }
      />
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <GlassTabs<GamesTab>
          label={t("games.charts")}
          idPrefix="games"
          value={tab}
          onChange={(v) => {
            useGames.getState().setTab(v);
            useGames.getState().setQuery("");
            setResults(null);
          }}
          tabs={[
            { value: "playing", label: t("games.tab.playing") },
            { value: "rated", label: t("games.tab.rated") },
            { value: "earning", label: t("games.tab.earning") },
            { value: "favorites", label: t("games.tab.favorites") },
          ]}
        />
        {!searchMode && tab !== "favorites" && (
          <GlassButton size="sm" variant="ghost" onClick={() => setReload((n) => n + 1)}>
            <RefreshCw size={14} aria-hidden />
            {t("servers.refresh")}
          </GlassButton>
        )}
      </div>
      <div id={`games-panel-${tab}`} role="tabpanel" aria-labelledby={`games-tab-${tab}`} className="pb-8">
        {error ? (
          <EmptyState
            icon={CircleAlert}
            title={t("games.loadFailed")}
            body={error}
            actions={
              <GlassButton onClick={() => setReload((n) => n + 1)}>
                <RefreshCw size={14} aria-hidden />
                {t("action.retry")}
              </GlassButton>
            }
          />
        ) : loading ? (
          <Skeleton />
        ) : list && list.length > 0 ? (
          <Grid games={list} />
        ) : searchMode ? (
          <EmptyState
            icon={Search}
            title={t("games.noResults")}
            body={t("games.noResultsBody", { q: query.trim() })}
          />
        ) : tab === "favorites" ? (
          <EmptyState icon={Star} title={t("games.noFavorites")} body={t("games.noFavoritesBody")} />
        ) : (
          <EmptyState icon={Gamepad2} title={t("page.games.emptyTitle")} body={t("page.games.emptyBody")} />
        )}
      </div>
    </>
  );
}
