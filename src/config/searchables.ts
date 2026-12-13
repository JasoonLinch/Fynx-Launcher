import type { TKey } from "@/i18n";
import type { PageId } from "@/stores/ui";

/**
 * Setting yang bisa dicari lewat Command Palette (spec §12.8). `anchor` = id elemen di halaman;
 * memilihnya membuka halaman lalu menggulir & menyorot elemen tersebut.
 */
export type Searchable = { page: PageId; anchor: string; label: TKey; keywords: string };

export const SEARCHABLES: readonly Searchable[] = [
  {
    page: "settings",
    anchor: "setting-closeToTray",
    label: "general.closeToTray",
    keywords: "tray close tutup x minimize",
  },
  {
    page: "settings",
    anchor: "setting-autostart",
    label: "general.autostart",
    keywords: "startup windows login boot autostart",
  },
  {
    page: "settings",
    anchor: "setting-startMinimized",
    label: "general.startMinimized",
    keywords: "tray hidden tersembunyi start",
  },
  {
    page: "settings",
    anchor: "setting-notifications",
    label: "general.notifications",
    keywords: "notifikasi notification toast windows",
  },
  {
    page: "settings",
    anchor: "setting-appearance",
    label: "palette.appearance",
    keywords: "tema theme warna color dark light gelap terang transparansi transparency mica bahasa language",
  },
  {
    page: "settings",
    anchor: "setting-roblox",
    label: "palette.roblox",
    keywords: "install bootstrapper bloxstrap fishstrap multi roblox singleton",
  },
  {
    page: "settings",
    anchor: "setting-graphics",
    label: "palette.graphics",
    keywords: "fps fflag graphics api vulkan d3d11 opengl grafik",
  },
  {
    page: "settings",
    anchor: "setting-security",
    label: "palette.security",
    keywords: "passphrase password kunci lock dpapi keamanan security",
  },
  {
    page: "settings",
    anchor: "setting-about",
    label: "about.title",
    keywords: "versi version credits tentang about",
  },
  {
    page: "performance",
    anchor: "perf-governor",
    label: "palette.governor",
    keywords: "governor cpu cap ram limit preset eco farm affinity prioritas priority",
  },
  {
    page: "performance",
    anchor: "perf-bandwidth",
    label: "palette.bandwidth",
    keywords: "bandwidth qos internet kbps network jaringan",
  },
  {
    page: "performance",
    anchor: "perf-stats",
    label: "stats.title",
    keywords: "statistik stats playtime jam main sesi session crash",
  },
  { page: "automation", anchor: "auto-antiafk", label: "antiAfk.title", keywords: "afk anti idle kick" },
  {
    page: "automation",
    anchor: "auto-layout",
    label: "layout.title",
    keywords: "layout grid tile susun jendela window monitor restore",
  },
  {
    page: "automation",
    anchor: "auto-windows",
    label: "windows.title",
    keywords: "thumbnail judul title rename alias",
  },
  {
    page: "automation",
    anchor: "auto-tracking",
    label: "tracking.title",
    keywords: "discord webhook screenshot tracking crop",
  },
  {
    page: "automation",
    anchor: "auto-schedule",
    label: "schedule.title",
    keywords: "jadwal schedule scheduler waktu jam timer",
  },
  {
    page: "automation",
    anchor: "auto-launch",
    label: "launchAuto.title",
    keywords: "relaunch delay jeda crash otomatis",
  },
];

/** Gulir ke elemen `anchor` lalu sorot sebentar (menunggu halaman selesai dirender). */
export function revealAnchor(anchor: string) {
  const started = performance.now();
  const tick = () => {
    const el = document.getElementById(anchor);
    if (el) {
      el.scrollIntoView({ behavior: "smooth", block: "center" });
      el.classList.remove("flash-highlight");
      // Paksa reflow agar animasi bisa diulang.
      void el.offsetWidth;
      el.classList.add("flash-highlight");
      window.setTimeout(() => el.classList.remove("flash-highlight"), 1800);
      return;
    }
    if (performance.now() - started < 2000) window.setTimeout(tick, 80);
  };
  window.setTimeout(tick, 120);
}
