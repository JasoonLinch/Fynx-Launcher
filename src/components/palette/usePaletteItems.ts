import {
  Gamepad2,
  LayoutPanelTop,
  LogOut,
  Play,
  Settings2,
  Square,
  UserRound,
  type LucideIcon,
} from "lucide-react";
import { useMemo } from "react";
import { NAV_ITEMS } from "@/app/routes";
import { revealAnchor, SEARCHABLES } from "@/config/searchables";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { useGames } from "@/stores/games";
import { toast } from "@/stores/toast";
import { useUi } from "@/stores/ui";

export type PaletteItem = {
  id: string;
  /** Kelompok tampilan. */
  group: "pages" | "accounts" | "games" | "settings" | "actions";
  icon: LucideIcon;
  label: string;
  hint?: string;
  /** Teks tambahan untuk pencocokan (tidak ditampilkan). */
  keywords: string;
  run: () => void;
};

/** Skor kecocokan sederhana: awalan > awal kata > substring > semua kata ada. 0 = tidak cocok. */
export function score(item: Pick<PaletteItem, "label" | "keywords" | "hint">, q: string): number {
  const needle = q.trim().toLowerCase();
  if (!needle) return 1;
  const label = item.label.toLowerCase();
  const hay = `${label} ${item.hint ?? ""} ${item.keywords}`.toLowerCase();
  if (label.startsWith(needle)) return 100;
  if (label.split(/\s+/).some((w) => w.startsWith(needle))) return 80;
  if (label.includes(needle)) return 60;
  if (hay.includes(needle)) return 40;
  const words = needle.split(/\s+/);
  return words.every((w) => hay.includes(w)) ? 20 : 0;
}

export function usePaletteItems(): PaletteItem[] {
  const t = useT();
  const accounts = useAccounts((s) => s.accounts);
  const favorites = useGames((s) => s.favorites);

  return useMemo(() => {
    const go = (page: Parameters<ReturnType<typeof useUi.getState>["setPage"]>[0]) =>
      useUi.getState().setPage(page);
    const fail = (err: unknown) => toast.error(t("toast.actionFailed"), errorMessage(err));
    const items: PaletteItem[] = [];

    NAV_ITEMS.forEach((n, i) =>
      items.push({
        id: `page:${n.id}`,
        group: "pages",
        icon: n.icon,
        label: t(n.label),
        hint: `Ctrl+${i + 1}`,
        keywords: n.id,
        run: () => go(n.id),
      }),
    );

    for (const a of accounts) {
      items.push({
        id: `acc:${a.id}`,
        group: "accounts",
        icon: UserRound,
        label: accountName(a),
        hint: a.alias ? `@${a.username}` : undefined,
        keywords: `${a.username} ${a.displayName} ${a.robloxUserId} ${a.tags.join(" ")}`,
        run: () => {
          go("accounts");
          useAccounts.getState().openDrawer(a.id);
        },
      });
      items.push({
        id: `start:${a.id}`,
        group: "actions",
        icon: Play,
        label: t("palette.startAccount", { name: accountName(a) }),
        keywords: `start launch jalankan ${a.username}`,
        run: () => void api.startAccount(a.id).catch(fail),
      });
    }

    for (const g of favorites) {
      items.push({
        id: `game:${g.placeId}`,
        group: "games",
        icon: Gamepad2,
        label: g.name,
        hint: String(g.placeId),
        keywords: `game ${g.placeId}`,
        run: () => {
          go("games");
          useGames.getState().open(g.placeId);
        },
      });
    }

    for (const s of SEARCHABLES) {
      items.push({
        id: `set:${s.anchor}`,
        group: "settings",
        icon: Settings2,
        label: t(s.label),
        hint: t(NAV_ITEMS.find((n) => n.id === s.page)?.label ?? "nav.settings"),
        keywords: s.keywords,
        run: () => {
          go(s.page);
          revealAnchor(s.anchor);
        },
      });
    }

    items.push(
      {
        id: "act:layout",
        group: "actions",
        icon: LayoutPanelTop,
        label: t("toolbar.autoLayout"),
        keywords: "grid tile susun layout",
        run: () => void api.autoLayout().catch(fail),
      },
      {
        id: "act:stopAll",
        group: "actions",
        icon: Square,
        label: t("action.stopAll"),
        keywords: "stop kill matikan semua all",
        run: () => {
          go("accounts");
          // Konfirmasi Stop semua lewat alur yang sama dengan tray.
          window.dispatchEvent(new CustomEvent("fynx:stop-all"));
        },
      },
      {
        id: "act:quit",
        group: "actions",
        icon: LogOut,
        label: t("general.quit"),
        keywords: "exit quit keluar tutup",
        run: () => void api.requestQuit(),
      },
    );
    return items;
  }, [t, accounts, favorites]);
}
