// Настройки лаунчера: launcher.json (Rust core::config) в Tauri,
// localStorage — в предпросмотре в браузере.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { errorText } from "#lib/utils/platform.ts";
import { journalError, journalInfo } from "./journal.svelte";
import { launch } from "./launch.svelte";

export interface LauncherConfig {
  gameDir: string;
  memoryMb: number;
  javaPath: string;
  autoUpdate: boolean;
  accountMode: "ely" | "microsoft" | "offline";
  offlineNick: string;
  elyNick: string;
  /** Ник и UUID аккаунта Microsoft; заполняются только после входа. */
  msUsername: string;
  msUuid: string;
  /** Refresh-токен Microsoft (запечатан DPAPI на стороне Rust; фронтенд только переносит). */
  msRefreshToken: string;
  buildId: string;
  serverId: string;
  jvmArgs: string;
  /** Ширина окна лаунчера, пиксели (800–7680). */
  windowWidth: number;
  /** Высота окна лаунчера, пиксели (600–4320). */
  windowHeight: number;
  /** Запускать лаунчер развёрнутым на весь экран. */
  fullscreen: boolean;
  /** Игровой ник (отдельно от ника лаунчера; пусто — берётся ник аккаунта). */
  gameNick: string;
  /** Сворачивать лаунчер при запуске игры. */
  minimizeOnLaunch: boolean;
  /** Автоматически скачивать подходящую Java при запуске. */
  autoJava: boolean;
  /** URL сервера скинов для authlib-injector (пусто — не подключать). */
  authlibUrl: string;
}

export const DEFAULT_CONFIG: LauncherConfig = {
  gameDir: "",
  memoryMb: 2048,
  javaPath: "",
  autoUpdate: true,
  accountMode: "ely",
  offlineNick: "Player",
  elyNick: "BloodRayT",
  msUsername: "",
  msUuid: "",
  msRefreshToken: "",
  buildId: "fenix-1.21.1",
  serverId: "survival",
  jvmArgs: "-Xmx4G -XX:+UseG1GC",
  windowWidth: 1280,
  windowHeight: 720,
  fullscreen: false,
  gameNick: "",
  minimizeOnLaunch: true,
  autoJava: true,
  authlibUrl: "",
};

const LS_KEY = "fenixcraft.launcher.config";
/** Запасная версия для предпросмотра в браузере (в Tauri берём из Cargo.toml). */
const FALLBACK_VERSION = "0.15.0";

export const settings = $state({
  loaded: false,
  saving: false,
  config: { ...DEFAULT_CONFIG } as LauncherConfig,
  version: FALLBACK_VERSION,
  notice: null as { kind: "ok" | "error"; text: string } | null,
});

let initPromise: Promise<void> | null = null;

function applyConfigToLaunch(cfg: LauncherConfig): void {
  launch.accountMode =
    cfg.accountMode === "offline"
      ? "offline"
      : cfg.accountMode === "microsoft"
        ? "microsoft"
        : "ely";
  if (cfg.offlineNick.trim()) launch.offlineNick = cfg.offlineNick.trim();
  if (cfg.elyNick.trim()) launch.elyNick = cfg.elyNick.trim();
  if (cfg.msUsername.trim()) launch.msNick = cfg.msUsername.trim();
  if (cfg.buildId.trim()) launch.buildId = cfg.buildId;
  if (cfg.serverId.trim()) launch.serverId = cfg.serverId;
  if (cfg.jvmArgs.trim()) launch.jvmArgs = cfg.jvmArgs;
}

/** Аккаунт и выбранные параметры запуска храним в launch-сторе — переносим их в конфиг при сохранении. */
function withLaunchState(cfg: LauncherConfig): LauncherConfig {
  return {
    ...cfg,
    accountMode: launch.accountMode,
    offlineNick: launch.offlineNick,
    elyNick: launch.elyNick,
    msUsername: launch.msNick,
    buildId: launch.buildId,
    serverId: launch.serverId,
    jvmArgs: launch.jvmArgs,
  };
}

export function initSettingsStore(): Promise<void> {
  if (initPromise) return initPromise;
  initPromise = (async () => {
    if (!isTauri()) {
      try {
        const raw = localStorage.getItem(LS_KEY);
        const parsed = raw ? (JSON.parse(raw) as Partial<LauncherConfig>) : {};
        settings.config = { ...DEFAULT_CONFIG, ...parsed };
      } catch {
        settings.config = { ...DEFAULT_CONFIG };
      }
      settings.loaded = true;
      applyConfigToLaunch(settings.config);
      return;
    }

    try {
      const cfg = await invoke<LauncherConfig>("load_config");
      settings.config = { ...DEFAULT_CONFIG, ...cfg };
      applyConfigToLaunch(settings.config);
      journalInfo("config", "Настройки загружены из launcher.json");
    } catch (err) {
      journalError("config", `Не удалось загрузить настройки: ${errorText(err, "ошибка")}`);
    }
    try {
      settings.version = await invoke<string>("get_app_version");
    } catch {
      // оставляем запасную версию
    }
    settings.loaded = true;
    void applyWindowSettings();
  })();
  return initPromise;
}

export async function saveSettings(): Promise<boolean> {
  if (settings.saving) return false;
  settings.saving = true;
  settings.notice = null;
  const payload = withLaunchState(settings.config);
  try {
    if (isTauri()) {
      const saved = await invoke<LauncherConfig>("save_config", { config: payload });
      settings.config = { ...DEFAULT_CONFIG, ...saved };
    } else {
      settings.config = payload;
      localStorage.setItem(LS_KEY, JSON.stringify(payload));
    }
    applyConfigToLaunch(settings.config);
    settings.notice = { kind: "ok", text: "Настройки сохранены" };
    journalInfo("config", `Настройки сохранены (память ${settings.config.memoryMb} МБ)`);
    void applyWindowSettings();
    return true;
  } catch (err) {
    const text = errorText(err, "Не удалось сохранить настройки");
    settings.notice = { kind: "error", text };
    journalError("config", text);
    return false;
  } finally {
    settings.saving = false;
  }
}

export function clearSettingsNotice(): void {
  settings.notice = null;
}

/** Применить размер окна и fullscreen к реальному окну Tauri (после загрузки и сохранения конфига). */
export async function applyWindowSettings(): Promise<void> {
  if (!isTauri()) return;
  const cfg = settings.config;
  try {
    const win = getCurrentWindow();
    await win.setFullscreen(cfg.fullscreen);
    if (!cfg.fullscreen) {
      await win.setSize(new LogicalSize(cfg.windowWidth, cfg.windowHeight));
    }
    journalInfo("config", `Окно применено: ${cfg.windowWidth}×${cfg.windowHeight}${cfg.fullscreen ? ", весь экран" : ""}`);
  } catch (err) {
    journalError("config", `Не удалось применить размер окна: ${errorText(err, "ошибка")}`);
  }
}
