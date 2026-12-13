import { useMemo } from "react";
import { useAccounts } from "@/stores/accounts";
import { useInstances } from "@/stores/instances";
import type { Account } from "@/types/models";

/** Normalisasi untuk pencarian: huruf kecil tanpa diakritik. */
const norm = (s: string) =>
  s
    .toLowerCase()
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "");

/** Akun setelah pencarian & filter, urut sesuai `sortOrder`. */
export function useVisibleAccounts(): { visible: Account[]; filtered: boolean } {
  const accounts = useAccounts((s) => s.accounts);
  const search = useAccounts((s) => s.search);
  const filters = useAccounts((s) => s.filters);
  const byAccount = useInstances((s) => s.byAccount);

  return useMemo(() => {
    const q = norm(search.trim());
    const visible = [...accounts]
      .sort((a, b) => a.sortOrder - b.sortOrder)
      .filter((a) => {
        const active = byAccount[a.id] !== undefined;
        if (filters.status === "running" && !active) return false;
        if (filters.status === "stopped" && active) return false;
        if (filters.groupId && !a.groupIds.includes(filters.groupId)) return false;
        if (filters.tag && !a.tags.includes(filters.tag)) return false;
        if (!q) return true;
        const hay = [
          a.username,
          a.displayName,
          a.alias ?? "",
          String(a.robloxUserId),
          a.gameName ?? "",
          ...a.tags,
        ]
          .map(norm)
          .join(" ");
        return hay.includes(q);
      });
    const filtered = q !== "" || filters.status !== "all" || filters.groupId !== null || filters.tag !== null;
    return { visible, filtered };
  }, [accounts, search, filters, byAccount]);
}
