import { useState } from "react";
import { cn } from "@/lib/cn";
import { hueFromString, initials } from "@/lib/format";
import type { Account } from "@/types/models";

/** Headshot Roblox; fallback inisial dengan gradasi warna stabil dari username. */
export function AccountAvatar({
  account,
  size = 56,
  className,
}: {
  account: Account;
  size?: number;
  className?: string;
}) {
  const [broken, setBroken] = useState(false);
  const hue = hueFromString(account.username);
  const showImg = account.avatarUrl && !broken;
  return (
    <span
      aria-hidden
      className={cn(
        "relative flex shrink-0 items-center justify-center overflow-hidden rounded-pill border border-white/20 font-semibold text-white shadow-[0_4px_14px_rgba(0,0,0,0.3)]",
        className,
      )}
      style={{
        width: size,
        height: size,
        fontSize: size * 0.34,
        background: `linear-gradient(140deg, hsl(${hue} 70% 58%), hsl(${(hue + 50) % 360} 65% 38%))`,
      }}
    >
      {showImg ? (
        <img
          src={account.avatarUrl ?? undefined}
          alt=""
          className="h-full w-full object-cover"
          onError={() => setBroken(true)}
          draggable={false}
        />
      ) : (
        initials(account.username)
      )}
    </span>
  );
}

/** Latar kartu (pengganti thumbnail live sampai Fase 7). */
export function accountBackdrop(username: string): string {
  const hue = hueFromString(username);
  return `radial-gradient(120% 90% at 20% 10%, hsl(${hue} 60% 45% / 0.55), transparent 60%), radial-gradient(90% 80% at 90% 100%, hsl(${(hue + 60) % 360} 60% 40% / 0.45), transparent 60%)`;
}
