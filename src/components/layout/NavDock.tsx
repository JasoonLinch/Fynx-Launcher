import { LayoutGroup, motion } from "motion/react";
import { NAV_ITEMS } from "@/app/routes";
import { GlassTooltip } from "@/components/glass";
import { useT } from "@/i18n";
import { cn } from "@/lib/cn";
import { spring } from "@/lib/motion";
import { useUi } from "@/stores/ui";

/** Dock navigasi 8 halaman. Item aktif melebar menampilkan label; pill meluncur via `layoutId`. */
export function NavDock() {
  const t = useT();
  const page = useUi((s) => s.page);
  const setPage = useUi((s) => s.setPage);

  return (
    <nav aria-label={t("nav.label")} className="glass rounded-pill p-1">
      <LayoutGroup id="navdock">
        <ul className="flex items-center gap-0.5">
          {NAV_ITEMS.map((item, i) => {
            const active = item.id === page;
            const label = t(item.label);
            const Icon = item.icon;
            return (
              <li key={item.id}>
                <GlassTooltip label={label} hint={t("common.shortcut", { n: i + 1 })} disabled={active}>
                  <motion.button
                    layout
                    transition={spring}
                    type="button"
                    aria-label={label}
                    aria-current={active ? "page" : undefined}
                    onClick={() => setPage(item.id)}
                    className={cn(
                      "relative flex h-9 cursor-pointer items-center gap-2 rounded-pill px-3 text-[13px] font-medium",
                      "outline-offset-[-2px] transition-colors duration-200",
                      active ? "text-fg" : "text-fg-2 hover:text-fg",
                    )}
                  >
                    {active && (
                      <motion.span
                        layoutId="navdock-pill"
                        transition={spring}
                        aria-hidden
                        className="absolute inset-0 rounded-pill border border-glass-border bg-glass-strong shadow-[inset_0_1px_0_rgba(255,255,255,0.18),0_4px_14px_rgba(0,0,0,0.25)]"
                      />
                    )}
                    <motion.span layout="position" className="relative flex">
                      <Icon size={17} strokeWidth={active ? 2.2 : 1.9} aria-hidden />
                    </motion.span>
                    {active && (
                      <motion.span
                        layout="position"
                        initial={{ opacity: 0 }}
                        animate={{ opacity: 1, transition: { delay: 0.06, duration: 0.18 } }}
                        className="relative whitespace-nowrap"
                      >
                        {label}
                      </motion.span>
                    )}
                  </motion.button>
                </GlassTooltip>
              </li>
            );
          })}
        </ul>
      </LayoutGroup>
    </nav>
  );
}
