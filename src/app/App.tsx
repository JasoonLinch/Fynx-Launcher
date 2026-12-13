import { AnimatePresence, MotionConfig, motion } from "motion/react";
import type { ComponentType } from "react";
import { ConfirmHost, GlassToastViewport } from "@/components/glass";
import { ErrorBoundary } from "@/components/common/ErrorBoundary";
import { CommandPalette } from "@/components/palette/CommandPalette";
import { TitleBar } from "@/components/layout/TitleBar";
import { MultiRobloxBlockedDialog } from "@/components/roblox/MultiRobloxBlocked";
import { LockScreen } from "@/components/security/LockScreen";
import { useAppearance } from "@/hooks/useAppearance";
import { useBackendEvents } from "@/hooks/useBackendEvents";
import { usePageShortcuts } from "@/hooks/usePageShortcuts";
import { pageVariants } from "@/lib/motion";
import AccountsPage from "@/pages/Accounts";
import AutomationPage from "@/pages/Automation";
import GamesPage from "@/pages/Games";
import GroupsPage from "@/pages/Groups";
import LogsPage from "@/pages/Logs";
import MixerPage from "@/pages/Mixer";
import PerformancePage from "@/pages/Performance";
import SettingsPage from "@/pages/Settings";
import { useUi, type PageId } from "@/stores/ui";
import { useLocked } from "@/stores/vault";

const PAGES: Record<PageId, ComponentType> = {
  accounts: AccountsPage,
  groups: GroupsPage,
  games: GamesPage,
  mixer: MixerPage,
  performance: PerformancePage,
  automation: AutomationPage,
  logs: LogsPage,
  settings: SettingsPage,
};

export function App() {
  useAppearance();
  useBackendEvents();
  usePageShortcuts();
  const page = useUi((s) => s.page);
  const locked = useLocked();
  const Page = PAGES[page];

  return (
    // reducedMotion="user": hormati prefers-reduced-motion (transform dimatikan, fade tetap).
    <MotionConfig reducedMotion="user">
      <div className="flex h-full flex-col">
        <TitleBar />
        {locked ? (
          <LockScreen />
        ) : (
          <main className="min-h-0 flex-1 overflow-y-auto px-7 pb-7">
            <div className="mx-auto w-full max-w-[1400px]">
              <AnimatePresence mode="wait" initial={false}>
                <motion.div key={page} variants={pageVariants} initial="initial" animate="enter" exit="exit">
                  <ErrorBoundary key={page}>
                    <Page />
                  </ErrorBoundary>
                </motion.div>
              </AnimatePresence>
            </div>
          </main>
        )}
      </div>
      <MultiRobloxBlockedDialog />
      {!locked && <CommandPalette />}
      <ConfirmHost />
      <GlassToastViewport />
    </MotionConfig>
  );
}
