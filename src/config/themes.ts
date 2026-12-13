// Preset tema liquid glass (spec §12.4). Tiap preset hanya mengubah
// `--bg-gradient`, `--glass-fill`, dan `--accent` (+ turunan otomatis).

export type ThemePresetId =
  | "graphite"
  | "ocean"
  | "aurora"
  | "sunset"
  | "rose"
  | "mint"
  | "lavender"
  | "midnight"
  | "sand"
  | "ember"
  | "ice"
  | "mono";

type Palette = {
  /** Warna blob kiri-atas & kanan-bawah + warna dasar. */
  a: string;
  b: string;
  base: string;
};

export type ThemePreset = {
  id: ThemePresetId;
  name: string;
  accent: string;
  /** RGB tint kaca, mis. "255,255,255". */
  tint: string;
  dark: Palette;
  light: Palette;
};

export const THEME_PRESETS: readonly ThemePreset[] = [
  {
    id: "graphite",
    name: "Graphite",
    accent: "#0a84ff",
    tint: "255,255,255",
    dark: { a: "#1b2440", b: "#2a1838", base: "#07080c" },
    light: { a: "#d9e4ff", b: "#f1dcf6", base: "#eef1f7" },
  },
  {
    id: "ocean",
    name: "Ocean",
    accent: "#32ade6",
    tint: "200,235,255",
    dark: { a: "#0b3a5b", b: "#08263f", base: "#040a12" },
    light: { a: "#cdeeff", b: "#d6e6ff", base: "#edf5fb" },
  },
  {
    id: "aurora",
    name: "Aurora",
    accent: "#30d158",
    tint: "210,255,235",
    dark: { a: "#0f4a3c", b: "#3a1e5c", base: "#05090a" },
    light: { a: "#d0f5e4", b: "#e8dcfb", base: "#eff6f3" },
  },
  {
    id: "sunset",
    name: "Sunset",
    accent: "#ff9f0a",
    tint: "255,230,210",
    dark: { a: "#5a2a12", b: "#4a1238", base: "#0c0708" },
    light: { a: "#ffe3c7", b: "#ffd6e6", base: "#fbf3ee" },
  },
  {
    id: "rose",
    name: "Rose",
    accent: "#ff375f",
    tint: "255,220,230",
    dark: { a: "#561a2c", b: "#2a1238", base: "#0b0609" },
    light: { a: "#ffd9e2", b: "#f2dcf5", base: "#fbf0f3" },
  },
  {
    id: "mint",
    name: "Mint",
    accent: "#00c7be",
    tint: "210,255,250",
    dark: { a: "#0b4440", b: "#102c40", base: "#050a0a" },
    light: { a: "#cff7f3", b: "#d8ecf9", base: "#eef7f6" },
  },
  {
    id: "lavender",
    name: "Lavender",
    accent: "#bf5af2",
    tint: "235,220,255",
    dark: { a: "#34205c", b: "#1d2450", base: "#08070d" },
    light: { a: "#e6dcff", b: "#dbe3ff", base: "#f3f1fa" },
  },
  {
    id: "midnight",
    name: "Midnight",
    accent: "#5e5ce6",
    tint: "220,225,255",
    dark: { a: "#141a4a", b: "#0a0f2c", base: "#03040a" },
    light: { a: "#dadcff", b: "#d4e0f7", base: "#eef0f8" },
  },
  {
    id: "sand",
    name: "Sand",
    accent: "#c69c6d",
    tint: "255,240,220",
    dark: { a: "#3f3222", b: "#2c2418", base: "#0a0806" },
    light: { a: "#f3e6d2", b: "#efe0cc", base: "#f8f4ee" },
  },
  {
    id: "ember",
    name: "Ember",
    accent: "#ff453a",
    tint: "255,215,200",
    dark: { a: "#5c1a10", b: "#3c1a08", base: "#0c0605" },
    light: { a: "#ffd8cf", b: "#ffe5cc", base: "#fbf1ee" },
  },
  {
    id: "ice",
    name: "Ice",
    accent: "#64d2ff",
    tint: "225,245,255",
    dark: { a: "#1e3a4e", b: "#233048", base: "#070a0e" },
    light: { a: "#dff3ff", b: "#e4ebff", base: "#f2f7fb" },
  },
  {
    id: "mono",
    name: "Mono",
    accent: "#8e8e93",
    tint: "255,255,255",
    dark: { a: "#232326", b: "#1a1a1d", base: "#070708" },
    light: { a: "#e7e7ea", b: "#dedee2", base: "#f2f2f4" },
  },
];

export function getPreset(id: ThemePresetId): ThemePreset {
  return THEME_PRESETS.find((p) => p.id === id) ?? (THEME_PRESETS[0] as ThemePreset);
}

function hexToRgb(hex: string): [number, number, number] {
  const n = Number.parseInt(hex.replace("#", ""), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function luminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex).map((c) => {
    const v = c / 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(l1: number, l2: number): number {
  const [hi, lo] = l1 > l2 ? [l1, l2] : [l2, l1];
  return (hi + 0.05) / (lo + 0.05);
}

/** Gelapkan aksen sampai teks putih mencapai kontras ≥ 4.5:1 (untuk tombol primary). */
export function strongAccent(hex: string): string {
  let [r, g, b] = hexToRgb(hex);
  for (let i = 0; i < 20 && contrast(luminance(toHex(r, g, b)), 1) < 4.5; i++) {
    r = Math.round(r * 0.92);
    g = Math.round(g * 0.92);
    b = Math.round(b * 0.92);
  }
  return toHex(r, g, b);
}

function toHex(r: number, g: number, b: number): string {
  return `#${[r, g, b].map((c) => c.toString(16).padStart(2, "0")).join("")}`;
}

function rgba(hex: string, alpha: number): string {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

/** Variabel CSS untuk preset + mode. */
export function themeVars(preset: ThemePreset, dark: boolean): Record<string, string> {
  const p = dark ? preset.dark : preset.light;
  const blobs = (alphaA: number, alphaB: number) =>
    `radial-gradient(1200px 800px at 15% 0%, ${rgba(p.a, alphaA)} 0%, transparent 60%), ` +
    `radial-gradient(900px 700px at 100% 100%, ${rgba(p.b, alphaB)} 0%, transparent 55%)`;
  return {
    "--bg-base": p.base,
    "--bg-gradient": `${blobs(1, 1)}, ${p.base}`,
    "--bg-overlay": `${blobs(0.85, 0.8)}, ${rgba(p.base, dark ? 0.55 : 0.6)}`,
    "--glass-fill": dark ? `rgba(${preset.tint}, 0.06)` : "rgba(255, 255, 255, 0.55)",
    "--glass-fill-strong": dark ? `rgba(${preset.tint}, 0.10)` : "rgba(255, 255, 255, 0.72)",
    "--glass-fill-hover": dark ? `rgba(${preset.tint}, 0.09)` : "rgba(255, 255, 255, 0.65)",
    "--accent": preset.accent,
    "--accent-strong": strongAccent(preset.accent),
  };
}
