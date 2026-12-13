import { ArrowLeft, Eye, Heart, Star, ThumbsDown, ThumbsUp, Users } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useState } from "react";
import { GlassButton, GlassChip, GlassPanel, GlassTabs } from "@/components/glass";
import { useLang, useT } from "@/i18n";
import { fadeUp, staggerContainer } from "@/lib/motion";
import { api, errorMessage } from "@/lib/tauri";
import { compactNumber, likeRatio, useGames } from "@/stores/games";
import { toast } from "@/stores/toast";
import type { GameDetail } from "@/types/models";
import { GameIcon } from "./GameTile";
import { PlayWithAccount } from "./PlayWithAccount";
import { PrivateServers } from "./PrivateServers";
import { PublicServers } from "./PublicServers";

function Stat({ icon, label, value }: { icon: React.ReactNode; label: string; value: string }) {
  return (
    <div className="glass flex min-w-[120px] flex-1 flex-col gap-0.5 rounded-lg px-3 py-2.5">
      <span className="flex items-center gap-1.5 text-xs text-fg-3">
        {icon}
        {label}
      </span>
      <span className="text-base font-semibold text-fg tabular">{value}</span>
    </div>
  );
}

/** Halaman game: ikon, thumbnail, deskripsi, statistik, favorit, Play, server publik & private. */
export function GameDetailView({ placeId }: { placeId: number }) {
  const t = useT();
  const lang = useLang();
  const [game, setGame] = useState<GameDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [shot, setShot] = useState(0);
  const [tab, setTab] = useState<"public" | "private">("public");
  const [more, setMore] = useState(false);

  useEffect(() => {
    let alive = true;
    api
      .gameDetail(placeId)
      .then((g) => alive && setGame(g))
      .catch((err: unknown) => alive && setError(errorMessage(err)));
    return () => {
      alive = false;
    };
  }, [placeId]);

  const back = (
    <GlassButton variant="ghost" size="sm" onClick={() => useGames.getState().open(null)}>
      <ArrowLeft size={15} aria-hidden />
      {t("games.back")}
    </GlassButton>
  );

  if (error) {
    return (
      <div className="flex flex-col items-start gap-3 pt-5">
        {back}
        <p className="text-sm text-danger">{error}</p>
      </div>
    );
  }
  if (!game) {
    return (
      <div className="flex flex-col gap-4 pt-5">
        {back}
        <div className="glass h-64 animate-pulse rounded-xl" />
        <div className="glass h-32 animate-pulse rounded-xl" />
      </div>
    );
  }

  const like = likeRatio(game.upVotes, game.downVotes);
  const toggleFav = async () => {
    const next = !game.favorite;
    try {
      await useGames
        .getState()
        .toggleFavorite(
          { placeId: game.placeId, universeId: game.universeId, name: game.name, iconUrl: game.iconUrl },
          next,
        );
      setGame({ ...game, favorite: next });
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };
  const cover = game.thumbnails[shot] ?? game.thumbnails[0];

  return (
    <motion.div
      variants={staggerContainer}
      initial="hidden"
      animate="show"
      className="flex flex-col gap-4 pt-5 pb-8"
    >
      <motion.div variants={fadeUp}>{back}</motion.div>
      <motion.div variants={fadeUp}>
        <GlassPanel className="overflow-hidden">
          <div className="grid gap-0 lg:grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)]">
            <div className="relative aspect-video bg-black/30">
              {cover && <img src={cover} alt="" className="h-full w-full object-cover" draggable={false} />}
              {game.thumbnails.length > 1 && (
                <div className="absolute inset-x-0 bottom-2 flex justify-center gap-1.5">
                  {game.thumbnails.map((u, i) => (
                    <button
                      key={u}
                      type="button"
                      aria-label={t("games.shot", { n: i + 1 })}
                      aria-pressed={i === shot}
                      onClick={() => setShot(i)}
                      className="flex h-6 w-6 cursor-pointer items-center justify-center"
                    >
                      <span
                        className={`h-2 rounded-pill transition-all ${i === shot ? "w-5 bg-white" : "w-2 bg-white/50"}`}
                      />
                    </button>
                  ))}
                </div>
              )}
            </div>
            <div className="flex flex-col gap-4 p-5">
              <div className="flex items-start gap-3">
                <GameIcon url={game.iconUrl} size={64} />
                <div className="min-w-0">
                  <h1 className="text-xl leading-tight font-semibold text-fg">{game.name}</h1>
                  <p className="mt-1 truncate text-sm text-fg-2">{t("games.by", { name: game.creator })}</p>
                </div>
              </div>
              <div className="flex flex-wrap gap-2">
                <PlayWithAccount target={{ kind: "place", placeId: game.placeId, code: null }} />
                <GlassButton
                  variant={game.favorite ? "default" : "ghost"}
                  aria-pressed={game.favorite}
                  onClick={() => void toggleFav()}
                >
                  <Star
                    size={15}
                    fill={game.favorite ? "currentColor" : "none"}
                    className={game.favorite ? "text-warning" : undefined}
                    aria-hidden
                  />
                  {game.favorite ? t("games.unfavorite") : t("games.addFavorite")}
                </GlassButton>
              </div>
              <div className="flex flex-wrap gap-2">
                <GlassChip>Place {game.placeId}</GlassChip>
                <GlassChip>{t("games.maxPlayers", { n: game.maxPlayers })}</GlassChip>
              </div>
            </div>
          </div>
        </GlassPanel>
      </motion.div>

      <motion.div variants={fadeUp} className="flex flex-wrap gap-3">
        <Stat
          icon={<Users size={12} aria-hidden />}
          label={t("games.playing")}
          value={compactNumber(game.playing, lang)}
        />
        <Stat
          icon={<Eye size={12} aria-hidden />}
          label={t("games.visits")}
          value={compactNumber(game.visits, lang)}
        />
        <Stat
          icon={<ThumbsUp size={12} aria-hidden />}
          label={t("games.likes")}
          value={like !== null ? `${like}%` : "—"}
        />
        <Stat
          icon={<ThumbsDown size={12} aria-hidden />}
          label={t("games.dislikes")}
          value={compactNumber(game.downVotes, lang)}
        />
        <Stat
          icon={<Heart size={12} aria-hidden />}
          label={t("games.favorites")}
          value={compactNumber(game.favoritedCount, lang)}
        />
      </motion.div>

      {game.description && (
        <motion.div variants={fadeUp}>
          <GlassPanel className="p-5">
            <h2 className="text-sm font-semibold text-fg">{t("games.description")}</h2>
            <p
              className={`mt-2 text-sm leading-relaxed whitespace-pre-line text-fg-2 ${more ? "" : "line-clamp-4"}`}
            >
              {game.description}
            </p>
            <button
              type="button"
              onClick={() => setMore(!more)}
              className="mt-2 cursor-pointer text-sm font-medium text-accent-text"
            >
              {more ? t("games.less") : t("games.more")}
            </button>
          </GlassPanel>
        </motion.div>
      )}

      <motion.div variants={fadeUp}>
        <GlassPanel className="p-5">
          <div className="mb-4 flex items-center justify-between gap-3">
            <h2 className="text-base font-semibold text-fg">{t("servers.title")}</h2>
            <GlassTabs
              label={t("servers.title")}
              idPrefix="servers"
              value={tab}
              onChange={setTab}
              tabs={[
                { value: "public", label: t("servers.public") },
                { value: "private", label: t("servers.private") },
              ]}
            />
          </div>
          <div role="tabpanel" id={`servers-panel-${tab}`} aria-labelledby={`servers-tab-${tab}`}>
            {tab === "public" ? <PublicServers placeId={game.placeId} /> : <PrivateServers game={game} />}
          </div>
        </GlassPanel>
      </motion.div>
    </motion.div>
  );
}
