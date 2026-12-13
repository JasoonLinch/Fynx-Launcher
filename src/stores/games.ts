import { create } from "zustand";
import { api } from "@/lib/tauri";
import type { ChartKind, GameSummary, SavedGame } from "@/types/models";

export type GamesTab = ChartKind | "favorites";

type GamesState = {
  tab: GamesTab;
  query: string;
  /** Game yang sedang dibuka (halaman detail). */
  openPlace: number | null;
  charts: Partial<Record<ChartKind, GameSummary[]>>;
  favorites: SavedGame[];
  setTab: (tab: GamesTab) => void;
  setQuery: (q: string) => void;
  open: (placeId: number | null) => void;
  loadChart: (kind: ChartKind, force?: boolean) => Promise<void>;
  loadFavorites: () => Promise<void>;
  toggleFavorite: (game: SavedGame, fav: boolean) => Promise<void>;
};

export const useGames = create<GamesState>()((set, get) => ({
  tab: "playing",
  query: "",
  openPlace: null,
  charts: {},
  favorites: [],
  setTab: (tab) => set({ tab }),
  setQuery: (query) => set({ query }),
  open: (openPlace) => set({ openPlace }),
  loadChart: async (kind, force) => {
    if (!force && get().charts[kind]) return;
    const page = await api.gameCharts(kind);
    set((s) => ({ charts: { ...s.charts, [kind]: page.games } }));
  },
  loadFavorites: async () => set({ favorites: await api.favoriteGames() }),
  toggleFavorite: async (game, fav) => {
    await api.setFavoriteGame(game.placeId, fav, game);
    // Tandai juga di chart yang sudah dimuat.
    set((s) => ({
      charts: Object.fromEntries(
        Object.entries(s.charts).map(([k, list]) => [
          k,
          list?.map((g) => (g.placeId === game.placeId ? { ...g, favorite: fav } : g)),
        ]),
      ) as GamesState["charts"],
    }));
    await get().loadFavorites();
  },
}));

export function likeRatio(up: number, down: number): number | null {
  const total = up + down;
  return total > 0 ? Math.round((up / total) * 100) : null;
}

export function compactNumber(n: number, lang: string): string {
  return new Intl.NumberFormat(lang === "id" ? "id-ID" : "en-US", {
    notation: "compact",
    maximumFractionDigits: 1,
  }).format(n);
}
