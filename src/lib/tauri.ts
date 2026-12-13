import { invoke, isTauri } from "@tauri-apps/api/core";
import type {
  Account,
  AccountPatch,
  AutomationSettings,
  GeneralSettings,
  GeneralView,
  LogEntry,
  LogFilter,
  StatsRange,
  StatsSummary,
  ChartKind,
  MonitorArea,
  Schedule,
  ScheduleInput,
  ChartPage,
  GameDetail,
  GameSummary,
  Group,
  GroupInput,
  PrivateServer,
  PrivateServerOffer,
  SavedGame,
  ServerPage,
  ImportPreview,
  ImportResult,
  BandwidthStatus,
  FlagDef,
  GovernorPreset,
  GovernorSettings,
  GraphicsPatch,
  GraphicsSettings,
  InstancesSnapshot,
  MixerDraftItem,
  MixerItem,
  LaunchSettings,
  MultiRobloxStatus,
  RobloxInstall,
  PriorityLevel,
  SessionSummary,
  Target,
  VaultStatus,
} from "@/types/models";

/** Bentuk error dari backend Rust (`AppError` → `{ code, message }`). */
export type AppError = { code: string; message: string };

export type WindowEffect = "mica" | "acrylic" | "none";

export type AppInfo = { name: string; version: string };

export const inTauri = (): boolean => isTauri();

export function isAppError(value: unknown): value is AppError {
  return (
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    "message" in value &&
    typeof (value as AppError).message === "string"
  );
}

export function errorMessage(err: unknown): string {
  return isAppError(err) ? err.message : String(err);
}

/** `invoke` yang selalu melempar `AppError` terstruktur. */
export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw { code: "not_tauri", message: "Berjalan di luar Tauri (mode browser)." } satisfies AppError;
  }
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    if (isAppError(err)) throw err;
    throw { code: "unknown", message: String(err) } satisfies AppError;
  }
}

export const api = {
  // Sistem
  getWindowEffect: () => call<WindowEffect>("get_window_effect"),
  setWindowTheme: (dark: boolean) => call<null>("set_window_theme", { dark }),
  appInfo: () => call<AppInfo>("app_info"),

  // Akun & group
  listAccounts: () => call<Account[]>("list_accounts"),
  updateAccount: (id: string, patch: AccountPatch) => call<Account>("update_account", { id, patch }),
  deleteAccount: (id: string) => call<null>("delete_account", { id }),
  reorderAccounts: (ids: string[]) => call<null>("reorder_accounts", { ids }),
  refreshAccount: (id: string) => call<Account>("refresh_account", { id }),
  listGroups: () => call<Group[]>("list_groups"),
  saveGroup: (group: GroupInput) => call<Group>("save_group", { group }),
  deleteGroup: (id: string) => call<null>("delete_group", { id }),
  launchGroup: (id: string) => call<number>("launch_group", { id }),
  killGroup: (id: string) => call<number>("kill_group", { id }),
  launchingGroups: () => call<string[]>("launching_groups"),
  listSessions: (accountId: string) => call<SessionSummary[]>("list_sessions", { accountId }),
  resolveTarget: (input: string) => call<Target>("resolve_target", { input }),

  // Tambah akun (cookie tidak pernah kembali ke frontend)
  addAccountByCookie: (cookie: string, alias: string | null) =>
    call<Account>("add_account_by_cookie", { cookie, alias }),
  openLoginWindow: () => call<null>("open_login_window"),
  previewVantaImport: () => call<ImportPreview[]>("preview_vanta_import"),
  importVanta: (ids: string[]) => call<ImportResult>("import_vanta", { ids }),
  cancelVantaImport: () => call<null>("cancel_vanta_import"),

  // Keamanan
  vaultStatus: () => call<VaultStatus>("vault_status"),
  takeStartupNotices: () => call<string[]>("take_startup_notices"),
  unlock: (pass: string) => call<VaultStatus>("unlock", { pass }),
  lockVault: () => call<VaultStatus>("lock_vault"),
  setPassphrase: (old: string | null, next: string | null) =>
    call<VaultStatus>("set_passphrase", { old, next }),

  // Instance
  listRunning: () => call<InstancesSnapshot>("list_running"),
  startAccount: (id: string, target?: Target) => call<null>("start_account", { id, target: target ?? null }),
  cancelLaunch: (id: string) => call<null>("cancel_launch", { id }),
  stopAccount: (id: string) => call<null>("stop_account", { id }),
  stopAll: () => call<number>("stop_all"),
  setHeadless: (id: string | "all", on: boolean) => call<number>("set_headless", { id, on }),
  focusAccount: (id: string) => call<null>("focus_account", { id }),
  trimMemory: (id?: string) => call<null>("trim_memory", { id: id ?? null }),
  setPriority: (id: string, level: PriorityLevel) => call<null>("set_priority", { id, level }),

  // Roblox & launch
  listRobloxInstalls: () => call<RobloxInstall[]>("list_roblox_installs"),
  getLaunchSettings: () => call<LaunchSettings>("get_launch_settings"),
  updateLaunchSettings: (patch: { launchDelayMs?: number }) =>
    call<LaunchSettings>("update_launch_settings", { patch }),
  selectRobloxInstall: (root: string | "auto") => call<LaunchSettings>("select_roblox_install", { root }),
  getMultiRobloxStatus: () => call<MultiRobloxStatus>("get_multi_roblox_status"),
  setMultiRoblox: (enabled: boolean) => call<MultiRobloxStatus>("set_multi_roblox", { enabled }),
  closeForeignRoblox: () => call<number>("close_foreign_roblox"),

  // Grafik & Mixer
  getGraphicsSettings: () => call<GraphicsSettings>("get_graphics_settings"),
  updateGraphicsSettings: (patch: GraphicsPatch) => call<GraphicsSettings>("update_graphics_settings", { patch }),
  setGlobalFps: (fps: number | null, guard: boolean) => call<GraphicsSettings>("set_global_fps", { fps, guard }),
  getFflagAllowlist: () => call<FlagDef[]>("get_fflag_allowlist"),
  setCustomFflags: (flags: Record<string, string | number | boolean>) =>
    call<GraphicsSettings>("set_custom_fflags", { flags }),
  getMixer: () => call<MixerItem[]>("get_mixer"),
  applyMixer: (draft: MixerDraftItem[]) => call<MixerItem[]>("apply_mixer", { draft }),

  // Performance & Governor
  getGovernor: () => call<GovernorSettings>("get_governor"),
  setGovernor: (patch: Partial<GovernorSettings>) => call<GovernorSettings>("set_governor", { patch }),
  applyPreset: (name: GovernorPreset) => call<GovernorSettings>("apply_preset", { name }),
  setAffinity: (id: string, mask: number | null) => call<null>("set_affinity", { id, mask }),
  getBandwidth: () => call<BandwidthStatus>("get_bandwidth"),
  setBandwidthLimit: (kbps: number | null) => call<BandwidthStatus>("set_bandwidth_limit", { kbps }),

  // Umum, keluar, log, statistik (Fase 8)
  getGeneral: () => call<GeneralView>("get_general"),
  setGeneral: (settings: GeneralSettings, autostart: boolean) =>
    call<GeneralView>("set_general", { settings, autostart }),
  setUiLang: (lang: string) => call<null>("set_ui_lang", { lang }),
  requestQuit: () => call<null>("request_quit"),
  quitApp: () => call<null>("quit_app"),
  getLogs: (filter: LogFilter) => call<LogEntry[]>("get_logs", { filter }),
  exportLogs: (filter: LogFilter) => call<string>("export_logs", { filter }),
  openDataFolder: (which: "logs" | "data") => call<null>("open_data_folder", { which }),
  getStats: (range: StatsRange) => call<StatsSummary>("get_stats", { range }),

  // Automation & window
  getAutomation: () => call<AutomationSettings>("get_automation"),
  setAutomation: (settings: AutomationSettings) => call<AutomationSettings>("set_automation", { settings }),
  listMonitors: () => call<MonitorArea[]>("list_monitors"),
  autoLayout: () => call<number>("auto_layout"),
  restoreLayout: () => call<number>("restore_layout"),
  minimizeAllExceptMain: () => call<number>("minimize_all_except_main"),
  testWebhook: (url: string) => call<null>("test_webhook", { url }),
  capturePreview: (accountId: string) => call<string>("capture_preview", { accountId }),
  listSchedules: () => call<Schedule[]>("list_schedules"),
  saveSchedule: (schedule: ScheduleInput) => call<Schedule>("save_schedule", { schedule }),
  deleteSchedule: (id: string) => call<null>("delete_schedule", { id }),

  // Games & servers
  gameCharts: (kind: ChartKind) => call<ChartPage>("game_charts", { kind, cursor: null }),
  searchGames: (q: string) => call<GameSummary[]>("search_games", { q }),
  gameDetail: (placeId: number) => call<GameDetail>("game_detail", { placeId }),
  favoriteGames: () => call<SavedGame[]>("favorite_games"),
  setFavoriteGame: (placeId: number, fav: boolean, game: SavedGame | null) =>
    call<null>("set_favorite_game", { placeId, fav, game }),
  publicServers: (placeId: number, cursor: string | null) =>
    call<ServerPage>("public_servers", { placeId, cursor }),
  privateServers: (accountId: string, placeId: number) =>
    call<PrivateServer[]>("private_servers", { accountId, placeId }),
  privateServerOffer: (placeId: number) => call<PrivateServerOffer>("private_server_offer", { placeId }),
  buyPrivateServer: (accountId: string, universeId: number, name: string, expectedPrice: number) =>
    call<PrivateServer>("buy_private_server", { accountId, universeId, name, expectedPrice }),
  updatePrivateServer: (accountId: string, vipServerId: number, name: string | null, active: boolean | null) =>
    call<null>("update_private_server", { accountId, vipServerId, name, active }),
};
