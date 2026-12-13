import { getCurrentWindow, type Window } from "@tauri-apps/api/window";
import { Copy, Minus, Square, X } from "lucide-react";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useT } from "@/i18n";
import { cn } from "@/lib/cn";
import { inTauri } from "@/lib/tauri";

function logErr(action: string) {
  return (err: unknown) => console.warn(`Aksi jendela gagal: ${action}`, err);
}

function CtrlButton(props: { label: string; onClick: () => void; danger?: boolean; children: ReactNode }) {
  return (
    <button
      type="button"
      aria-label={props.label}
      title={props.label}
      onClick={props.onClick}
      className={cn(
        "flex h-full w-[46px] cursor-pointer items-center justify-center text-fg-2 transition-colors duration-150 outline-offset-[-2px]",
        props.danger ? "hover:bg-danger hover:text-white" : "hover:bg-glass-hover hover:text-fg",
      )}
    >
      {props.children}
    </button>
  );
}

/** Tombol minimize / maximize / close ala Windows untuk jendela tanpa dekorasi. */
export function WindowControls() {
  const t = useT();
  const win: Window | null = useMemo(() => (inTauri() ? getCurrentWindow() : null), []);
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!win) return;
    let unlisten: (() => void) | undefined;
    let alive = true;
    const sync = () =>
      win
        .isMaximized()
        .then((m) => alive && setMaximized(m))
        .catch(logErr("isMaximized"));
    void sync();
    win
      .onResized(() => void sync())
      .then((fn) => {
        if (alive) unlisten = fn;
        else fn();
      })
      .catch(logErr("onResized"));
    return () => {
      alive = false;
      unlisten?.();
    };
  }, [win]);

  return (
    <div className="flex h-full items-stretch">
      <CtrlButton
        label={t("titlebar.minimize")}
        onClick={() => void win?.minimize().catch(logErr("minimize"))}
      >
        <Minus size={16} aria-hidden />
      </CtrlButton>
      <CtrlButton
        label={maximized ? t("titlebar.restore") : t("titlebar.maximize")}
        onClick={() => void win?.toggleMaximize().catch(logErr("toggleMaximize"))}
      >
        {maximized ? (
          <Copy size={13} aria-hidden className="-scale-x-100" />
        ) : (
          <Square size={13} aria-hidden />
        )}
      </CtrlButton>
      <CtrlButton danger label={t("titlebar.close")} onClick={() => void win?.close().catch(logErr("close"))}>
        <X size={17} aria-hidden />
      </CtrlButton>
    </div>
  );
}
