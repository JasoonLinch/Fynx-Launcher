// Cermin tipe Rust di `src-tauri/src/models`. Cookie tidak pernah ada di frontend.

export type WindowMode = "default" | "normal" | "small" | "minimized" | "headless";
export type CpuProfile = "performance" | "balanced" | "eco" | "farm" | "custom";
export type CookieStatus = "valid" | "expired";
export type TargetKind = "place" | "private_server" | "job" | "share_link" | "private_access";
export type PriorityLevel = "idle" | "below_normal" | "normal" | "above_normal" | "high";

export type Target = { kind: TargetKind; placeId: number | null; code: string | null };

export type AdvancedGraphics = {
  antiAliasing: number | null;
  textureQuality: number | null;
  grass: boolean | null;
};

export type PerfProfile = {
  fpsCap: number | null;
  graphicsLevel: number | null;
  windowMode: WindowMode;
  ramLimitMb: number | null;
  cpuProfile: CpuProfile;
  customCpuCap: number | null;
  customAffinity: number | null;
  advanced: AdvancedGraphics | null;
};

export type Crop = { x: number; y: number; w: number; h: number };

export type Account = {
  id: string;
  robloxUserId: number;
  username: string;
  displayName: string;
  alias: string | null;
  avatarUrl: string | null;
  isMain: boolean;
  target: Target | null;
  gameName: string | null;
  groupIds: string[];
  profile: PerfProfile;
  autoRelaunch: boolean;
  trackingEnabled: boolean;
  trackingCrop: Crop | null;
  tags: string[];
  sortOrder: number;
  createdAt: string;
  lastUsedAt: string | null;
  cookieStatus: CookieStatus;
};

export type AccountPatch = Partial<{
  alias: string | null;
  isMain: boolean;
  target: Target | null;
  groupIds: string[];
  profile: PerfProfile;
  autoRelaunch: boolean;
  trackingEnabled: boolean;
  trackingCrop: Crop | null;
  tags: string[];
}>;

export type JoinMode = "same" | "random" | "closest" | "own_private";

export type Group = {
  id: string;
  name: string;
  color: string;
  placeId: number | null;
  joinMode: JoinMode;
  launchDelayMs: number;
  sortOrder: number;
  memberIds: string[];
};

export type GroupInput = {
  id: string | null;
  name: string;
  color: string;
  placeId: number | null;
  joinMode: JoinMode;
  launchDelayMs: number;
  memberIds: string[];
};

export type GroupStatusEvent = { groupId: string; active: boolean };

/* ---------- Games & servers (Fase 6) ---------- */

export type ChartKind = "playing" | "rated" | "earning";

export type GameSummary = {
  universeId: number;
  placeId: number;
  name: string;
  playing: number;
  upVotes: number;
  downVotes: number;
  iconUrl: string | null;
  creator: string | null;
  favorite: boolean;
};

export type ChartPage = { games: GameSummary[]; nextCursor: string | null };

export type GameDetail = {
  universeId: number;
  placeId: number;
  name: string;
  description: string;
  creator: string;
  playing: number;
  visits: number;
  maxPlayers: number;
  favoritedCount: number;
  upVotes: number;
  downVotes: number;
  iconUrl: string | null;
  thumbnails: string[];
  favorite: boolean;
};

export type SavedGame = { placeId: number; universeId: number | null; name: string; iconUrl: string | null };

export type ServerInfo = { id: string; playing: number; maxPlayers: number; ping: number | null; fps: number | null };
export type ServerPage = { servers: ServerInfo[]; nextCursor: string | null };

export type PrivateServer = {
  id: string | null;
  vipServerId: number;
  name: string;
  ownerId: number | null;
  ownerName: string | null;
  playing: number;
  maxPlayers: number;
  accessCode: string | null;
  owned: boolean;
};

export type PrivateServerOffer = { price: number | null };

export type SessionSummary = {
  id: string;
  accountId: string;
  gameName: string | null;
  startedAt: string;
  endedAt: string | null;
  endReason: string | null;
  avgCpu: number | null;
  avgRamMb: number | null;
  peakRamMb: number | null;
};

export type RunningInstance = {
  accountId: string;
  pid: number;
  startedAt: number;
  headless: boolean;
};

export type InstancesSnapshot = { running: RunningInstance[]; launching: string[] };

export type LaunchStage = "ticket" | "opening";
export type LaunchingEvent = { accountId: string; stage: LaunchStage };
export type ExitedEvent = { accountId: string; reason: string };

export type SystemMetrics = {
  cpu: number;
  ramUsedMb: number;
  ramTotalMb: number;
  /** null = counter GPU tidak tersedia. */
  gpu: number | null;
  gpuMemMb?: number | null;
};

export type InstanceMetrics = {
  accountId: string;
  pid: number;
  cpu: number;
  ramMb: number;
  gpu: number | null;
  uptimeSec: number;
  /** CPU cap Governor yang terpasang (%); null = tidak dibatasi. */
  capPct: number | null;
  headless: boolean;
};

export type MetricsTick = { ts: number; system: SystemMetrics; instances: InstanceMetrics[] };

// ---- Fase 2: brankas cookie & import ----
export type VaultStatus = { passphrase: boolean; locked: boolean };
export type AccountAddedEvent = { account: Account; created: boolean };
export type InvalidCookieEvent = { accountId: string };
export type LoginFailedEvent = { message: string };

export type ImportStatus = "ready" | "exists" | "invalid" | "locked" | "error";
export type ImportPreview = {
  id: string | null;
  index: number;
  username: string | null;
  displayName: string | null;
  userId: number | null;
  avatarUrl: string | null;
  status: ImportStatus;
  message: string | null;
};
export type ImportResult = { imported: number; updated: number; failed: string[] };

// ---- Fase 3: launch & Roblox ----
export type LaunchFailedEvent = { accountId: string; code: string; message: string };
export type AccountIdEvent = { accountId: string };
export type InstallSource = "vanilla" | "bootstrapper" | "registry";
export type RobloxInstall = {
  root: string;
  name: string;
  source: InstallSource;
  version: string;
  exePath: string;
  modified: number;
  upToDate: boolean | null;
  modificationsDir: string | null;
};
export type RobloxProcess = { pid: number; path: string | null; store: boolean };
export type MultiRobloxStatus = {
  enabled: boolean;
  holding: boolean;
  blockers: RobloxProcess[];
  trayAutostart: boolean;
};
export type LaunchSettings = { multiRoblox: boolean; installRoot: string | null; launchDelayMs: number };

// ---- Fase 4: grafik & Mixer ----
export type GraphicsApi = "auto" | "d3d11" | "vulkan" | "opengl";
export type GraphicsSettings = {
  /** null = biarkan Roblox, 0 = unlimited. */
  fpsCap: number | null;
  fpsGuard: boolean;
  graphicsApi: GraphicsApi;
  customFflags: Record<string, string>;
  settleMs: number;
  smallWidth: number;
  smallHeight: number;
};
export type GraphicsPatch = Partial<Omit<GraphicsSettings, "customFflags">>;
export type FlagDef = { name: string; kind: "bool" | "int"; group: "geometry" | "rendering" | "ui" };
export type MixerItem = {
  accountId: string;
  pid: number;
  volume: number;
  muted: boolean;
  audioActive: boolean;
  fpsCap: number | null;
  graphicsLevel: number | null;
};
export type MixerDraftItem = Omit<MixerItem, "pid" | "audioActive">;

// ---- Fase 5: Resource Governor ----
export type GovernorSettings = {
  enabled: boolean;
  bgCap: number;
  ecoQos: boolean;
  trimMinutes: number;
  fairCap: boolean;
  spreadCores: boolean;
  throttleMemMb: number | null;
  throttleCap: number;
  restartMemMb: number | null;
  ramLimitMb: number | null;
  lowPriority: boolean;
  lowPriorityMin: number;
  exemptMain: boolean;
};
export type GovernorPreset = "performance" | "balanced" | "eco" | "farm";
export type BandwidthStatus = { kbps: number | null; active: boolean; stale: boolean };

/* ---------- Automation & window (Fase 7) ---------- */

export type Corner = "top_left" | "top_right" | "bottom_left" | "bottom_right";
export type AfkKey = "space" | "right_arrow";

export type AutomationSettings = {
  antiAfk: boolean;
  afkIntervalMin: number;
  afkKey: AfkKey;
  layoutAuto: boolean;
  layoutWidth: number;
  layoutHeight: number;
  layoutCorner: Corner;
  layoutGap: number;
  layoutMonitor: number;
  thumbnails: boolean;
  renameWindows: boolean;
  tracking: boolean;
  webhookUrl: string | null;
  trackingIntervalMin: number;
};

export type WinRect = { x: number; y: number; w: number; h: number };
export type MonitorArea = { index: number; primary: boolean; work: WinRect };

export type ScheduleAction = "start" | "stop";
export type ScheduleTarget = "account" | "group";
export type Schedule = {
  id: string;
  name: string;
  action: ScheduleAction;
  targetKind: ScheduleTarget;
  targetId: string;
  time: string;
  days: number;
  enabled: boolean;
  lastRun: string | null;
};
export type ScheduleInput = Omit<Schedule, "id" | "lastRun"> & { id: string | null };

export type ThumbnailEvent = { accountId: string; dataUrl: string };
export type AutomationNotice = { level: "info" | "success" | "warning"; message: string };

/* ---------- Polish (Fase 8) ---------- */

export type GeneralSettings = {
  closeToTray: boolean;
  startMinimized: boolean;
  notifications: boolean;
  lang: "id" | "en";
};
export type GeneralView = GeneralSettings & { autostart: boolean; dataDir: string };

export type LogLevel = "error" | "warn" | "info" | "debug" | "trace";
export type LogEntry = {
  id: number;
  ts: string;
  level: LogLevel;
  target: string;
  message: string;
  accountId: string | null;
};
export type LogFilter = { level?: string; accountId?: string; query?: string; limit?: number };

export type StatsRange = "day" | "week" | "month";
export type AccountStat = {
  accountId: string;
  sessions: number;
  seconds: number;
  crashes: number;
  avgCpu: number | null;
  avgRamMb: number | null;
};
export type StatsSummary = {
  sessions: number;
  seconds: number;
  crashes: number;
  relaunches: number;
  accounts: AccountStat[];
  games: { placeId: number; name: string | null; seconds: number }[];
  days: { day: string; seconds: number }[];
};
