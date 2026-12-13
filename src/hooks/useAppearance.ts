import { useEffect, useState } from "react";
import { getPreset, themeVars } from "@/config/themes";
import { api, inTauri } from "@/lib/tauri";
import { useUi } from "@/stores/ui";

function useSystemDark(): boolean {
  const [dark, setDark] = useState(() => window.matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (e: MediaQueryListEvent) => setDark(e.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);
  return dark;
}

/** Mode gelap efektif (memperhitungkan "Auto"). */
export function useIsDark(): boolean {
  const mode = useUi((s) => s.themeMode);
  const systemDark = useSystemDark();
  return mode === "auto" ? systemDark : mode === "dark";
}

/** Sinkronkan tema, preset, transparansi, dan efek jendela (Mica/Acrylic) ke `<html>`. */
export function useAppearance() {
  const dark = useIsDark();
  const presetId = useUi((s) => s.themePreset);
  const lang = useUi((s) => s.lang);
  const reduce = useUi((s) => s.reduceTransparency);
  const effect = useUi((s) => s.windowEffect);
  const setWindowEffect = useUi((s) => s.setWindowEffect);

  useEffect(() => {
    if (!inTauri()) return;
    api
      .getWindowEffect()
      .then(setWindowEffect)
      .catch((err: unknown) => console.warn("Gagal membaca efek jendela", err));
  }, [setWindowEffect]);

  useEffect(() => {
    if (!inTauri() || effect === "none") return;
    api.setWindowTheme(dark).catch((err: unknown) => console.warn("Gagal mengganti tema jendela", err));
  }, [dark, effect]);

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = dark ? "dark" : "light";
    root.dataset.reduceTransparency = String(reduce);
    // Reduce transparency juga mematikan tembus-pandang latar ke Mica.
    root.dataset.effect = reduce ? "none" : effect;
    root.lang = lang;
    for (const [k, v] of Object.entries(themeVars(getPreset(presetId), dark))) {
      root.style.setProperty(k, v);
    }
  }, [dark, presetId, reduce, effect, lang]);

  // Bahasa UI juga dipakai backend untuk menu tray & notifikasi Windows.
  useEffect(() => {
    if (inTauri()) void api.setUiLang(lang).catch(() => undefined);
  }, [lang]);
}
