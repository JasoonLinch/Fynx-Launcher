import { Search } from "lucide-react";
import { GlassChip, GlassTooltip } from "@/components/glass";
import { APP_CONFIG } from "@/config/app";
import { useT } from "@/i18n";
import { useRunningCount } from "@/stores/instances";
import { NavDock } from "./NavDock";
import { WindowControls } from "./WindowControls";

/**
 * Title bar kustom (jendela `decorations: false`).
 * Elemen ber-`data-tauri-drag-region` bisa diseret dan di-double-click untuk maximize.
 */
export function TitleBar() {
  const t = useT();
  const running = useRunningCount();

  return (
    <header
      data-tauri-drag-region
      className="relative z-20 grid h-[var(--titlebar-h)] shrink-0 grid-cols-[1fr_auto_1fr] items-center"
    >
      <div data-tauri-drag-region className="flex min-w-0 items-center gap-2.5 pl-4">
        <img src="/fynx.png" alt="" width={22} height={22} className="pointer-events-none shrink-0" />
        <span data-tauri-drag-region className="truncate text-[13px] font-semibold tracking-tight text-fg">
          {APP_CONFIG.name}
        </span>
      </div>

      <NavDock />

      <div data-tauri-drag-region className="flex h-full items-center justify-end gap-2">
        <span role="status" aria-live="polite">
          <GlassChip tone={running > 0 ? "success" : "neutral"} dot={running > 0 ? "pulse" : true}>
            <span className="tabular">{t("titlebar.running", { n: running })}</span>
          </GlassChip>
        </span>
        <GlassTooltip label={t("palette.open")}>
          <button
            type="button"
            aria-label={t("palette.open")}
            aria-keyshortcuts="Control+K"
            onClick={() => window.dispatchEvent(new Event("fynx:palette"))}
            className="flex h-8 w-8 cursor-pointer items-center justify-center rounded-pill text-fg-2 transition-colors hover:bg-glass-hover hover:text-fg"
          >
            <Search size={17} aria-hidden />
          </button>
        </GlassTooltip>
        <WindowControls />
      </div>
    </header>
  );
}
