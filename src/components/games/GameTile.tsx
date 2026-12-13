import { Gamepad2, Star, ThumbsUp, Users } from "lucide-react";
import { motion } from "motion/react";
import { useState } from "react";
import { GlassPanel } from "@/components/glass";
import { useLang, useT } from "@/i18n";
import { cn } from "@/lib/cn";
import { fadeUp } from "@/lib/motion";
import { compactNumber, likeRatio, useGames } from "@/stores/games";

export type TileGame = {
  placeId: number;
  name: string;
  iconUrl: string | null;
  playing?: number;
  upVotes?: number;
  downVotes?: number;
  creator?: string | null;
  favorite?: boolean;
};

/** Ikon game; tanpa `size` mengisi lebar induk (persegi). */
export function GameIcon({
  url,
  size,
  className,
}: {
  url: string | null;
  size?: number;
  className?: string;
}) {
  const [broken, setBroken] = useState(false);
  return (
    <span
      aria-hidden
      className={cn(
        "glass flex shrink-0 items-center justify-center overflow-hidden rounded-lg text-fg-3",
        size === undefined && "aspect-square w-full",
        className,
      )}
      style={size === undefined ? undefined : { width: size, height: size }}
    >
      {url && !broken ? (
        <img
          src={url}
          alt=""
          className="h-full w-full object-cover"
          draggable={false}
          onError={() => setBroken(true)}
          loading="lazy"
        />
      ) : (
        <Gamepad2 size={size ? size * 0.4 : 36} />
      )}
    </span>
  );
}

/** Kartu game di chart/pencarian/favorit; klik membuka detail. */
export function GameTile({ game }: { game: TileGame }) {
  const t = useT();
  const lang = useLang();
  const like = game.upVotes !== undefined ? likeRatio(game.upVotes, game.downVotes ?? 0) : null;
  return (
    <motion.div variants={fadeUp}>
      <GlassPanel
        interactive
        role="button"
        tabIndex={0}
        aria-label={t("games.openNamed", { name: game.name })}
        onClick={() => useGames.getState().open(game.placeId)}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            useGames.getState().open(game.placeId);
          }
        }}
        className="flex h-full cursor-pointer flex-col gap-3 p-3"
      >
        <div className="relative">
          <GameIcon url={game.iconUrl} />
          {game.favorite && (
            <span className="glass glass-strong absolute top-2 right-2 flex h-7 w-7 items-center justify-center rounded-pill text-warning">
              <Star size={14} fill="currentColor" aria-label={t("games.favorite")} />
            </span>
          )}
        </div>
        <div className="min-w-0">
          <p className="line-clamp-2 text-sm leading-snug font-semibold text-fg">{game.name}</p>
          {game.creator && <p className="mt-0.5 truncate text-xs text-fg-3">{game.creator}</p>}
        </div>
        {(game.playing !== undefined || like !== null) && (
          <div className="mt-auto flex items-center gap-3 text-xs text-fg-2 tabular">
            {game.playing !== undefined && (
              <span className="flex items-center gap-1">
                <Users size={12} aria-hidden />
                {compactNumber(game.playing, lang)}
              </span>
            )}
            {like !== null && (
              <span className="flex items-center gap-1">
                <ThumbsUp size={12} aria-hidden />
                {like}%
              </span>
            )}
          </div>
        )}
      </GlassPanel>
    </motion.div>
  );
}
