import {
  Activity,
  Gamepad2,
  Layers,
  ScrollText,
  Settings,
  SlidersHorizontal,
  UsersRound,
  Workflow,
  type LucideIcon,
} from "lucide-react";
import type { TKey } from "@/i18n";
import type { PageId } from "@/stores/ui";

export type NavItem = {
  id: PageId;
  icon: LucideIcon;
  label: TKey;
  /** Fase pengerjaan tempat halaman ini diisi (spec §16). */
  phase: number;
};

/** Urutan NavDock = urutan shortcut Ctrl+1…8 (spec §12.7). */
export const NAV_ITEMS: readonly NavItem[] = [
  { id: "accounts", icon: UsersRound, label: "nav.accounts", phase: 1 },
  { id: "groups", icon: Layers, label: "nav.groups", phase: 6 },
  { id: "games", icon: Gamepad2, label: "nav.games", phase: 6 },
  { id: "mixer", icon: SlidersHorizontal, label: "nav.mixer", phase: 4 },
  { id: "performance", icon: Activity, label: "nav.performance", phase: 5 },
  { id: "automation", icon: Workflow, label: "nav.automation", phase: 7 },
  { id: "logs", icon: ScrollText, label: "nav.logs", phase: 8 },
  { id: "settings", icon: Settings, label: "nav.settings", phase: 8 },
];

export function navItem(id: PageId): NavItem {
  return NAV_ITEMS.find((n) => n.id === id) ?? (NAV_ITEMS[0] as NavItem);
}
