/**
 * Mode demo (hanya `pnpm dev`, buka `http://localhost:1420/?demo`): meniru backend Tauri dengan
 * data contoh agar UI bisa difoto untuk README tanpa memperlihatkan akun asli.
 * Parameter: `page=<PageId>`, `view=compact`, `palette=1`, `lang=en`.
 * Tidak ikut build rilis (diimpor dinamis di balik `import.meta.env.DEV`).
 */
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { ThemePresetId } from "@/config/themes";
import { useUi, type PageId } from "@/stores/ui";
import type {
  Account,
  AutomationSettings,
  GameSummary,
  GovernorSettings,
  Group,
  LogEntry,
  MetricsTick,
  PerfProfile,
  Schedule,
  StatsSummary,
} from "@/types/models";

const NOW = Date.now();
const MIN = 60_000;

const profile = (p: Partial<PerfProfile> = {}): PerfProfile => ({
  fpsCap: null,
  graphicsLevel: null,
  windowMode: "default",
  ramLimitMb: null,
  cpuProfile: "balanced",
  customCpuCap: null,
  customAffinity: null,
  advanced: null,
  ...p,
});

const GAMES: GameSummary[] = [
  ["Skyline Tycoon", 412_380, 1_204_000, 98_000],
  ["Pet Valley Simulator", 288_910, 902_000, 61_000],
  ["Obby Rush 3", 175_440, 640_000, 52_000],
  ["Crystal Miners", 121_020, 480_000, 30_500],
  ["Kart Kingdom", 98_330, 322_000, 21_800],
  ["Haunted Hotel", 76_900, 288_000, 25_100],
  ["Island Survival", 64_150, 199_000, 17_300],
  ["Blocky Football", 52_870, 175_000, 12_900],
  ["Ninja Legends X", 47_300, 160_000, 14_200],
  ["Farm Life RP", 39_810, 120_000, 9_400],
  ["Space Station Builder", 31_220, 98_000, 6_100],
  ["Rainbow Tower", 27_640, 87_000, 8_800],
].map(([name, playing, up, down], i) => ({
  universeId: 9_000_000 + i,
  placeId: 1_000_000_000 + i * 7919,
  name: name as string,
  playing: playing as number,
  upVotes: up as number,
  downVotes: down as number,
  iconUrl: null as string | null,
  creator: ["Nimbus Studio", "Lumen Games", "Pixel Forge", "Blue Cactus"][i % 4] ?? null,
  favorite: i < 3,
}));
const game = (i: number) => GAMES[i] as GameSummary;

const ACC: [string, string, string | null, boolean, number | null, string[], PerfProfile][] = [
  ["a1", "NovaStrike", "Main", true, 0, ["main"], profile({ cpuProfile: "performance", fpsCap: 144 })],
  [
    "a2",
    "PixelFarmer01",
    "Farm 1",
    false,
    1,
    ["farm"],
    profile({ cpuProfile: "farm", fpsCap: 15, windowMode: "small" }),
  ],
  [
    "a3",
    "PixelFarmer02",
    "Farm 2",
    false,
    1,
    ["farm"],
    profile({ cpuProfile: "farm", fpsCap: 15, windowMode: "headless" }),
  ],
  ["a4", "PixelFarmer03", "Farm 3", false, 1, ["farm"], profile({ cpuProfile: "farm", fpsCap: 15 })],
  ["a5", "LunaBuilds", null, false, 2, ["alt"], profile({ cpuProfile: "eco", fpsCap: 30 })],
  ["a6", "TurboKitten", "Trader", false, null, ["trade"], profile()],
  ["a7", "QuietOwl_77", null, false, 3, [], profile({ cpuProfile: "eco" })],
  ["a8", "MossyGolem", "AFK", false, 0, ["afk"], profile({ cpuProfile: "farm", windowMode: "minimized" })],
];
const accounts: Account[] = ACC.map(([id, username, alias, isMain, g, tags, prof], i) => {
  const gm = g === null ? null : game(g);
  return {
    id,
    robloxUserId: 100_000 + i * 1337,
    username,
    displayName: username,
    alias,
    avatarUrl: null,
    isMain,
    target: gm ? { kind: "place", placeId: gm.placeId, code: null } : null,
    gameName: gm?.name ?? null,
    groupIds: tags.includes("farm") ? ["g1"] : tags.includes("main") ? ["g2"] : [],
    profile: prof,
    autoRelaunch: tags.includes("farm"),
    trackingEnabled: tags.includes("farm"),
    trackingCrop: null,
    tags,
    sortOrder: i,
    createdAt: new Date(NOW - (40 - i) * 86_400_000).toISOString(),
    lastUsedAt: new Date(NOW - i * 3_600_000).toISOString(),
    cookieStatus: id === "a7" ? "expired" : "valid",
  };
});

const RUNNING = ["a1", "a2", "a3", "a4", "a8"];
const groups: Group[] = [
  {
    id: "g1",
    name: "Farm",
    color: "#30d158",
    placeId: game(1).placeId,
    joinMode: "same",
    launchDelayMs: 4000,
    sortOrder: 0,
    memberIds: ["a2", "a3", "a4"],
  },
  {
    id: "g2",
    name: "Main + Trade",
    color: "#0a84ff",
    placeId: game(0).placeId,
    joinMode: "random",
    launchDelayMs: 5000,
    sortOrder: 1,
    memberIds: ["a1", "a6"],
  },
  {
    id: "g3",
    name: "Weekend Obby",
    color: "#ff9f0a",
    placeId: game(2).placeId,
    joinMode: "closest",
    launchDelayMs: 3000,
    sortOrder: 2,
    memberIds: ["a5", "a7"],
  },
];

const governor: GovernorSettings = {
  enabled: true,
  bgCap: 25,
  ecoQos: true,
  trimMinutes: 10,
  fairCap: true,
  spreadCores: true,
  throttleMemMb: 1800,
  throttleCap: 10,
  restartMemMb: 3000,
  ramLimitMb: null,
  lowPriority: true,
  lowPriorityMin: 5,
  exemptMain: true,
};

const automation: AutomationSettings = {
  antiAfk: true,
  afkIntervalMin: 12,
  afkKey: "space",
  layoutAuto: true,
  layoutWidth: 480,
  layoutHeight: 270,
  layoutCorner: "top_left",
  layoutGap: 8,
  layoutMonitor: 0,
  thumbnails: true,
  renameWindows: true,
  tracking: true,
  webhookUrl: "https://discord.com/api/webhooks/123456789012345678/demo-token",
  trackingIntervalMin: 30,
};

const schedules: Schedule[] = [
  {
    id: "s1",
    name: "Farm malam",
    action: "start",
    targetKind: "group",
    targetId: "g1",
    time: "22:00",
    days: 127,
    enabled: true,
    lastRun: null,
  },
  {
    id: "s2",
    name: "Stop pagi",
    action: "stop",
    targetKind: "group",
    targetId: "g1",
    time: "07:30",
    days: 31,
    enabled: true,
    lastRun: null,
  },
  {
    id: "s3",
    name: "Obby akhir pekan",
    action: "start",
    targetKind: "group",
    targetId: "g3",
    time: "10:00",
    days: 96,
    enabled: false,
    lastRun: null,
  },
];

const LOG_LINES: [LogEntry["level"], string, string, string | null][] = [
  ["info", "launch", "singleton Roblox dipegang — Multi Roblox aktif", null],
  ["info", "launch::pipeline", "Roblox berjalan pid=11840 attempt=0", "a1"],
  ["info", "launch::group", "group dijalankan mode=same n=3", null],
  ["info", "launch::pipeline", "Roblox berjalan pid=12904 attempt=0", "a2"],
  ["info", "launch::pipeline", "Roblox berjalan pid=13372 attempt=0", "a3"],
  ["info", "launch::pipeline", "Roblox berjalan pid=14016 attempt=0", "a4"],
  ["debug", "launch::governor", "governor diterapkan pid=12904 cap=Some(25) eco=true", "a2"],
  ["info", "automation::afk", "Anti-AFK dijalankan n=5", null],
  ["warn", "launch::watcher", "Roblox keluar pid=14016 code=Some(3221225477) reason=crash", "a4"],
  ["info", "launch::watcher", "auto-relaunch dalam 5 dtk", "a4"],
  ["info", "launch::pipeline", "Roblox berjalan pid=15120 attempt=0", "a4"],
  ["info", "automation::tracking", "tracking Discord terkirim sent=3", null],
  ["info", "automation::scheduler", "jadwal dijalankan schedule=Farm malam ok=true", null],
  ["info", "launch::pipeline", "Roblox berjalan pid=16488 attempt=0", "a8"],
  ["info", "launch::governor", "RAM tinggi → restart dijadwalkan mem_mb=3120", "a8"],
  ["info", "automation::afk", "Anti-AFK dijalankan n=5", null],
];
const logs: LogEntry[] = LOG_LINES.map(([level, target, message, accountId], i) => ({
  id: i + 1,
  ts: new Date(NOW - (LOG_LINES.length - i) * 4 * MIN).toISOString(),
  level,
  target,
  message,
  accountId,
}));

const stats: StatsSummary = {
  sessions: 64,
  seconds: 312 * 3600,
  crashes: 3,
  relaunches: 2,
  accounts: [
    { accountId: "a2", sessions: 14, seconds: 96 * 3600, crashes: 1, avgCpu: 6.2, avgRamMb: 980 },
    { accountId: "a3", sessions: 13, seconds: 92 * 3600, crashes: 0, avgCpu: 4.8, avgRamMb: 940 },
    { accountId: "a4", sessions: 15, seconds: 88 * 3600, crashes: 2, avgCpu: 6.9, avgRamMb: 1010 },
    { accountId: "a1", sessions: 12, seconds: 24 * 3600, crashes: 0, avgCpu: 18.4, avgRamMb: 1420 },
    { accountId: "a8", sessions: 10, seconds: 12 * 3600, crashes: 0, avgCpu: 3.1, avgRamMb: 760 },
  ],
  games: [
    { placeId: game(1).placeId, name: game(1).name, seconds: 276 * 3600 },
    { placeId: game(0).placeId, name: game(0).name, seconds: 24 * 3600 },
    { placeId: game(3).placeId, name: game(3).name, seconds: 12 * 3600 },
  ],
  days: [38, 44, 41, 52, 47, 49, 41].map((h, i) => ({
    day: new Date(NOW - (6 - i) * 86_400_000).toISOString().slice(0, 10),
    seconds: h * 3600,
  })),
};

/** Thumbnail palsu: gradasi + siluet sederhana, digambar di canvas. */
function fakeThumb(seed: number, square = false): string {
  const c = document.createElement("canvas");
  c.width = 320;
  c.height = 180;
  if (square) c.width = 180;
  const g = c.getContext("2d");
  if (!g) return "";
  // Ikon game: potongan persegi bagian tengah adegan.
  if (square) g.translate(-70, 0);
  const hues = [205, 140, 28, 280, 350];
  const h = hues[(seed * 3) % hues.length] ?? 200;
  const sky = g.createLinearGradient(0, 0, 0, 180);
  sky.addColorStop(0, `hsl(${h} 70% 62%)`);
  sky.addColorStop(1, `hsl(${h + 30} 55% 32%)`);
  g.fillStyle = sky;
  g.fillRect(0, 0, 320, 180);
  g.fillStyle = `hsl(${h + 60} 35% 24%)`;
  for (let i = 0; i < 9; i++) {
    const w = 22 + ((seed * 7 + i * 13) % 30);
    const hh = 40 + ((seed * 11 + i * 29) % 80);
    g.fillRect(i * 38 - 6, 180 - hh, w, hh);
  }
  g.fillStyle = "hsl(0 0% 100% / 0.85)";
  g.fillRect(150, 112, 14, 24);
  g.fillRect(148, 98, 18, 16);
  return c.toDataURL("image/jpeg", 0.8);
}

function tick(t: number): MetricsTick {
  const wave = (a: number, b: number, k: number) => a + b * (0.5 + 0.5 * Math.sin(t / k));
  return {
    ts: NOW - (60 - t) * 1000,
    system: { cpu: wave(22, 18, 5), ramUsedMb: wave(9800, 900, 9), ramTotalMb: 16_384, gpu: wave(28, 20, 4) },
    instances: RUNNING.map((id, i) => ({
      accountId: id,
      pid: 11_840 + i * 1064,
      cpu: id === "a1" ? wave(14, 10, 3) : wave(2, 4, 4 + i),
      ramMb: id === "a1" ? wave(1350, 120, 7) : wave(800, 200, 6 + i),
      gpu: id === "a1" ? wave(18, 9, 3) : id === "a3" ? 0 : wave(2, 3, 5),
      uptimeSec: 3600 + i * 900 + t,
      capPct: id === "a1" ? null : 25,
      headless: id === "a3",
    })),
  };
}

export async function setupDemo(params: URLSearchParams) {
  GAMES.forEach((g, i) => (g.iconUrl = fakeThumb(i + 2, true)));
  (window as unknown as { isTauri: boolean }).isTauri = true;
  mockWindows("main");
  mockIPC(
    (cmd) => {
      switch (cmd) {
        case "get_window_effect":
          return "none";
        case "app_info":
          return { name: "Fynx Launcher", version: "0.1.0" };
        case "vault_status":
          return { passphrase: false, locked: false };
        case "take_startup_notices":
          return [];
        case "list_accounts":
          return accounts;
        case "list_groups":
          return groups;
        case "launching_groups":
          return [];
        case "list_running":
          return {
            running: RUNNING.map((id, i) => ({
              accountId: id,
              pid: 11_840 + i * 1064,
              startedAt: NOW - (90 - i * 12) * MIN,
              headless: id === "a3",
            })),
            launching: ["a6"],
          };
        case "get_multi_roblox_status":
          return { enabled: true, holding: true, blockers: [], trayAutostart: false };
        case "list_roblox_installs":
          return [
            {
              root: "C:\\Users\\demo\\AppData\\Local\\Roblox",
              name: "Roblox",
              source: "vanilla",
              version: "version-demo",
              exePath: "",
              modified: 0,
              upToDate: true,
              modificationsDir: null,
            },
          ];
        case "get_launch_settings":
          return { multiRoblox: true, installRoot: null, launchDelayMs: 5000 };
        case "get_graphics_settings":
          return {
            fpsCap: 60,
            fpsGuard: true,
            graphicsApi: "auto",
            customFflags: {},
            settleMs: 8000,
            smallWidth: 800,
            smallHeight: 600,
          };
        case "get_fflag_allowlist":
          return [];
        case "get_mixer":
          return RUNNING.map((id, i) => ({
            accountId: id,
            pid: 11_840 + i * 1064,
            volume: id === "a1" ? 0.8 : 0,
            muted: id !== "a1",
            audioActive: true,
            fpsCap: id === "a1" ? 144 : 15,
            graphicsLevel: id === "a1" ? 8 : 1,
          }));
        case "get_governor":
          return governor;
        case "get_bandwidth":
          return { kbps: null, active: false, stale: false };
        case "get_automation":
          return automation;
        case "list_monitors":
          return [{ index: 0, primary: true, work: { x: 0, y: 0, w: 1920, h: 1032 } }];
        case "list_schedules":
          return schedules;
        case "get_general":
          return {
            closeToTray: true,
            startMinimized: true,
            notifications: true,
            lang: "id",
            autostart: true,
            dataDir: "C:\\Users\\demo\\AppData\\Roaming\\FynxLauncher",
          };
        case "get_logs":
          return logs;
        case "get_stats":
          return stats;
        case "game_charts":
          return { games: GAMES, nextCursor: null };
        case "favorite_games":
          return GAMES.slice(0, 3).map((g) => ({
            placeId: g.placeId,
            universeId: g.universeId,
            name: g.name,
            iconUrl: null,
          }));
        case "list_sessions":
          return [];
        default:
          return null;
      }
    },
    { shouldMockEvents: true },
  );

  const page = params.get("page");
  useUi.setState({
    page: (page ?? "accounts") as PageId,
    themeMode: "dark",
    themePreset: (params.get("theme") ?? "graphite") as ThemePresetId,
    lang: params.get("lang") === "en" ? "en" : "id",
    reduceTransparency: false,
    viewMode: params.get("view") === "compact" ? "compact" : "cards",
    antiAfkDisclaimerSeen: true,
  });

  // Setelah app terpasang: isi grafik live, thumbnail, dan (opsional) buka palette.
  window.setTimeout(() => {
    for (let t = 0; t <= 60; t++) void emit("metrics:tick", tick(t));
    RUNNING.filter((id) => id !== "a3" && id !== "a8").forEach((id, i) => {
      void emit("instance:thumbnail", { accountId: id, dataUrl: fakeThumb(i) });
    });
    if (params.get("palette")) {
      window.dispatchEvent(new Event("fynx:palette"));
    }
  }, 400);
}
