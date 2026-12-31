// Централизованное состояние запуска игры.
// Одно на всё приложение: split-кнопка «Играть» инициирует запуск, а прогресс
// прилетает из Rust событием `launch-progress` (app.emit) и складывается сюда же.
// В браузере (npm run dev без Tauri) запуск симулируется, чтобы UI можно было
// отлаживать без бэкенда.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { journalError, journalInfo } from "./journal.svelte";
import { noteGameLaunched } from "./profile.svelte";
import { ban } from "./ban.svelte";

export type LaunchStatus =
  | "idle"
  | "preparing"
  | "downloading"
  | "launching"
  | "running"
  | "error";

export type AccountMode = "ely" | "microsoft" | "offline";

/** Payload события `launch-progress` (см. src-tauri/src/launch/progress.rs). */
export interface LaunchProgressPayload {
  status: Exclude<LaunchStatus, "idle">;
  /** Процент 0–100. */
  progress: number;
  /** Человекочитаемый этап/сообщение. */
  message: string;
}

export interface LaunchBuild {
  id: string;
  name: string;
  loader: string;
  minecraft: string;
  description: string;
  installed: boolean;
}

export interface LaunchServer {
  id: string;
  name: string;
  address: string;
}

export const DEFAULT_JVM_ARGS = "-Xmx4G -XX:+UseG1GC";

// Официальные сборки FenixCraft. Моды, конфиги, ресурс-паки и шейдеры подгружаются
// с бекенда старого лаунчера (GET {BACKEND}/manifest/{profile}, см. core::sync).
// Третий источник сборок — выдача Modrinth (вкладка «Modrinth» в BuildsPage).
export const BUILDS: LaunchBuild[] = [
  {
    id: "fenix-1.21.1",
    name: "FenixCraft 1.21.1",
    loader: "NeoForge + Iris",
    minecraft: "1.21.1",
    description: "Официальная сборка сервера: моды, конфиги, ресурс-паки и шейдеры",
    installed: true,
  },
  {
    id: "fenix-26.2",
    name: "FenixCraft 26.2",
    loader: "NeoForge + Iris",
    minecraft: "26.2",
    description: "Официальная сборка для Minecraft 26.2: моды, конфиги, ресурс-паки и шейдеры",
    installed: false,
  },
];

export const SERVERS: LaunchServer[] = [
  { id: "survival", name: "Выживание", address: "play.fenixcraft.ru" },
  { id: "fenix-26.2", name: "FenixCraft 26.2", address: "play2.fenixcraft.ru" },
  { id: "anarchy", name: "Анархия", address: "anarchy.fenixcraft.ru" },
  { id: "solo", name: "Одиночная", address: "" },
];

/**
 * Сборка → сервер по умолчанию: выбор сборки автоматически подключает свой сервер
 * (FenixCraft 1.21.1 → play.fenixcraft.ru, 26.2 → play2.fenixcraft.ru).
 * Вручи сервер можно сменить в попапе запуска.
 */
const DEFAULT_SERVER_FOR_BUILD: Record<string, string> = {
  "fenix-1.21.1": "survival",
  "fenix-26.2": "fenix-26.2",
};

/** Выбрать сборку для запуска и подхватить её сервер по умолчанию. */
export function selectBuild(buildId: string): void {
  launch.buildId = buildId;
  const serverId = DEFAULT_SERVER_FOR_BUILD[buildId];
  if (serverId && SERVERS.some((s) => s.id === serverId)) launch.serverId = serverId;
}

export const launch = $state({
  status: "idle" as LaunchStatus,
  progress: 0,
  stageText: "Готов к запуску",
  error: null as string | null,
  buildId: BUILDS[0].id,
  serverId: SERVERS[0].id,
  /** Режим запуска: на сервере выбранной сборки или одиночная игра. */
  playMode: "build" as "build" | "solo",
  jvmArgs: DEFAULT_JVM_ARGS,
  accountMode: "ely" as AccountMode,
  elyNick: "BloodRayT",
  offlineNick: "Player",
  /** Ник аккаунта Microsoft (заполняется после входа, редактированию не подлежит). */
  msNick: "",
});

export function currentBuild(): LaunchBuild {
  return BUILDS.find((b) => b.id === launch.buildId) ?? BUILDS[0];
}

export function currentServer(): LaunchServer {
  return SERVERS.find((s) => s.id === launch.serverId) ?? SERVERS[0];
}

/**
 * Адрес сервера выбранной сборки для быстрого входа при запуске.
 * Официальные сборки имеют явное соответствие; для сборок Modrinth и других
 * сервер определяется по версии Minecraft (26.x → play2.fenixcraft.ru).
 */
export function serverForBuild(buildId: string): string {
  const mapped = DEFAULT_SERVER_FOR_BUILD[buildId];
  if (mapped) {
    const found = SERVERS.find((s) => s.id === mapped);
    if (found) return found.address;
  }
  const build = BUILDS.find((b) => b.id === buildId);
  const mc = build?.minecraft?.trim() || mcVersionOf(buildId);
  if (mc.startsWith("26.")) return "play2.fenixcraft.ru";
  return "play.fenixcraft.ru";
}

export function isLaunchBusy(): boolean {
  return (
    launch.status === "preparing" ||
    launch.status === "downloading" ||
    launch.status === "launching"
  );
}

/** Идентификатор аккаунта, который уходит в launch_profile(accountId). */
export function activeAccountId(): string {
  if (launch.accountMode === "microsoft") {
    return `microsoft:${launch.msNick.trim().toLowerCase()}`;
  }
  return launch.accountMode === "ely"
    ? `ely:${launch.elyNick.trim().toLowerCase()}`
    : `offline:${launch.offlineNick.trim()}`;
}

// --- Подписка на события Rust ---

interface GameExitedPayload {
  code: number | null;
  success: boolean;
}

interface ProfileRow {
  id: string;
  name: string;
  mc: string;
  loader: string;
  loaderVersion?: string;
  description: string;
  installed: boolean;
  resolvedVersion?: string;
  source?: string;
  memoryMb?: number;
}

const unlisteners: UnlistenFn[] = [];
let initPromise: Promise<void> | null = null;

export function initLaunchStore(): Promise<void> {
  if (initPromise) return initPromise;
  initPromise = (async () => {
    if (!isTauri()) return;
    try {
      unlisteners.push(
        await listen<LaunchProgressPayload>("launch-progress", (event) => {
          applyProgress(event.payload);
        }),
      );
      unlisteners.push(
        await listen<GameExitedPayload>("game-exited", (event) => {
          applyGameExited(event.payload);
        }),
      );
      unlisteners.push(
        await listen<{ stream: string; line: string }>("game-log", (event) => {
          gameLog.lastLine = event.payload.line;
          gameLog.lines += 1;
        }),
      );
    } catch (err) {
      console.error("Не удалось подписаться на события запуска:", err);
    }
    await refreshProfiles();
  })();
  return initPromise;
}

export function disposeLaunchStore(): void {
  for (const fn of unlisteners.splice(0)) fn();
  initPromise = null;
}

/** Последняя строка и счётчик строк лога игры. */
export const gameLog = $state({ lastLine: "", lines: 0 });

function applyGameExited(payload: GameExitedPayload): void {
  if (launch.status !== "running" && !isLaunchBusy()) return;
  launch.status = "idle";
  launch.progress = 0;
  launch.error = null;
  launch.stageText = payload.success ? "Игра завершена" : "Игра закрыта";
  journalInfo(
    "launch",
    payload.code === null
      ? "Игра остановлена"
      : `Игра завершена (код ${payload.code})`,
  );
}

/** Подтянуть профили из Rust (profiles.json) в список сборок. */
export async function refreshProfiles(): Promise<void> {
  if (!isTauri()) return;
  try {
    const rows = await invoke<ProfileRow[]>("list_profiles");
    if (!Array.isArray(rows) || rows.length === 0) return;
    const mapped: LaunchBuild[] = rows.map((row) => ({
      id: row.id,
      name: row.name,
      loader: row.loader === "vanilla" ? "Vanilla" : row.loader,
      minecraft: row.mc || "—",
      description: row.description ?? "",
      installed: Boolean(row.installed),
    }));
    BUILDS.splice(0, BUILDS.length, ...mapped);
    if (!BUILDS.some((b) => b.id === launch.buildId)) {
      launch.buildId = BUILDS[0].id;
    }
  } catch (err) {
    journalError("launch", `Не удалось загрузить список сборок: ${String(err)}`);
  }
}

/** Остановить запуск или игру. */
export async function stopGame(): Promise<void> {
  if (!isTauri()) {
    launch.status = "idle";
    launch.progress = 0;
    launch.stageText = "Готов к запуску";
    return;
  }
  try {
    await invoke("cancel_launch");
    launch.status = "idle";
    launch.progress = 0;
    launch.error = null;
    launch.stageText = "Готов к запуску";
  } catch (err) {
    journalError("launch", `Не удалось остановить игру: ${String(err)}`);
  }
}

/** Установить версию и загрузчик профиля (кнопка «Установить»). */
export async function installProfile(profileId: string): Promise<boolean> {
  if (!isTauri()) return false;
  try {
    await invoke<string>("install_profile", { profileId });
    await refreshProfiles();
    return true;
  } catch (err) {
    journalError("launch", `Установка ${profileId} не удалась: ${String(err)}`);
    return false;
  }
}

/** Удалить профиль сборки. */
export async function deleteProfile(profileId: string): Promise<boolean> {
  if (!isTauri()) return false;
  try {
    await invoke("delete_profile", { id: profileId });
    await refreshProfiles();
    return true;
  } catch (err) {
    journalError("launch", `Не удалось удалить сборку: ${String(err)}`);
    return false;
  }
}

function clampPercent(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return Math.min(100, Math.max(0, Math.round(value)));
}

function applyProgress(payload: LaunchProgressPayload): void {
  const progress = clampPercent(payload.progress);
  const message = payload.message?.trim() || "…";

  launch.progress = progress;
  launch.stageText = message;

  if (payload.status === "error") {
    if (/отмен/i.test(message)) {
      launch.status = "idle";
      launch.progress = 0;
      launch.error = null;
      launch.stageText = "Готов к запуску";
      journalInfo("launch", message);
      return;
    }
    launch.status = "error";
    launch.error = message;
    journalError("launch", message);
    return;
  }

  launch.status = payload.status;
  launch.error = null;
  journalInfo("launch", `${message} (${progress}%)`);
  if (payload.status === "running") noteGameLaunched();
}

// --- Запуск ---

const NICK_RE = /^[A-Za-z0-9_]{3,16}$/;

function validateOfflineNick(): string | null {
  if (launch.accountMode !== "offline") return null;
  const nick = launch.offlineNick.trim();
  if (!nick) return "Введите ник для офлайн-профиля";
  if (!NICK_RE.test(nick)) return "Ник: 3–16 символов — латиница, цифры и _";
  return null;
}

// Отдельная функция, чтобы TS не сужал launch.status до "preparing" после присваивания.
function storeHasError(): boolean {
  return launch.status === "error";
}

export async function startLaunch(): Promise<void> {
  if (isLaunchBusy() || launch.status === "running") return;

  // Забаненный игрок не может запустить игру — окно блокировки закрывает всё.
  if (ban.blocked) {
    journalError("launch", "Запуск заблокирован: аккаунт забанен");
    return;
  }

  const nickError = validateOfflineNick();
  if (nickError) {
    launch.status = "error";
    launch.progress = 0;
    launch.error = nickError;
    launch.stageText = nickError;
    return;
  }

  const profileId = launch.buildId;
  const accountId = activeAccountId();
  // Сервер сборки для быстрого входа; «одиночная игра» — без подключения.
  const server = launch.playMode === "solo" ? "" : serverForBuild(launch.buildId);
  journalInfo(
    "launch",
    `Запуск профиля ${profileId} (аккаунт ${accountId}${server ? `, сервер ${server}` : ", одиночная игра"})`,
  );

  launch.status = "preparing";
  launch.progress = 0;
  launch.error = null;
  launch.stageText = "Подготовка к запуску…";

  if (!isTauri()) {
    await simulateLaunch();
    return;
  }

  try {
    await invoke("launch_profile", { profileId, accountId, server: server || null });
  } catch (err) {
    // Если Rust уже прислал событие с ошибкой, текст уже в сторе.
    if (storeHasError()) return;
    const message =
      typeof err === "string"
        ? err
        : err instanceof Error
          ? err.message
          : "Не удалось запустить игру";
    launch.status = "error";
    launch.error = message;
    launch.stageText = message;
    journalError("launch", message);
  }
}

// --- Java и синхронизация сборки ---

/** Найденная Java (сер camelCase из src-tauri/src/java/manager.rs). */
export interface JavaInstallInfo {
  path: string;
  version: number;
  versionString: string;
  vendor: string;
}

/** Ответ команды `check_java`. */
export interface JavaCheckResult {
  required: number;
  installed: JavaInstallInfo[];
  recommended: JavaInstallInfo | null;
  downloadUrl: string | null;
}

/** Итог команды `sync_profile` (сер camelCase из src-tauri/src/core/sync.rs). */
export interface SyncReport {
  outcome: "fresh" | "cached" | "noProfile" | "unavailable";
  downloaded: number;
  skipped: number;
  removedMods: number;
  failed: string[];
  message: string;
}

/** Версия Minecraft сборки (первый числовой фрагмент имени профиля). */
function mcVersionOf(buildId: string): string {
  for (const token of buildId.split(/[-_ /]/)) {
    if (/^\d+(\.\d+)+$/.test(token)) return token;
  }
  return "";
}

/** Проверить Java под выбранную сборку (кнопка-индикатор в параметрах запуска). */
export async function checkBuildJava(buildId: string): Promise<JavaCheckResult | null> {
  if (!isTauri()) return null;
  const mc = mcVersionOf(buildId);
  if (!mc) return null;
  try {
    return await invoke<JavaCheckResult>("check_java", { mcVersion: mc });
  } catch (err) {
    journalError("launch", `Проверка Java не удалась: ${String(err)}`);
    return null;
  }
}

/**
 * Синхронизировать файлы сборки с бекендом (моды, конфиги, ресурс-паки, шейдеры).
 * После успеха помечает сборку установленной.
 */
export async function syncBuild(buildId: string): Promise<SyncReport | null> {
  if (!isTauri()) return null;
  try {
    const report = await invoke<SyncReport>("sync_profile", { profile: buildId });
    const target = BUILDS.find((b) => b.id === buildId);
    if (target && (report.outcome === "fresh" || report.outcome === "cached")) {
      target.installed = true;
    }
    journalInfo("launch", `Синхронизация ${buildId}: ${report.message}`);
    return report;
  } catch (err) {
    const message = typeof err === "string" ? err : err instanceof Error ? err.message : "Ошибка синхронизации";
    journalError("launch", `Синхронизация ${buildId} не удалась: ${message}`);
    return null;
  }
}

// --- Демо-пайплайн для браузера (вне Tauri) ---

let simulationId = 0;

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

async function simulateLaunch(): Promise<void> {
  const id = ++simulationId;
  const build = currentBuild();
  const steps: Array<{ delay: number; payload: LaunchProgressPayload }> = [
    {
      delay: 450,
      payload: { status: "preparing", progress: 12, message: "Проверка Java и окружения…" },
    },
    {
      delay: 500,
      payload: {
        status: "downloading",
        progress: 38,
        message: "Проверка файлов сборки по SHA-256…",
      },
    },
    {
      delay: 700,
      payload: { status: "downloading", progress: 64, message: "Загрузка недостающих файлов…" },
    },
    {
      delay: 700,
      payload: { status: "downloading", progress: 92, message: "Проверка целостности…" },
    },
    {
      delay: 450,
      payload: { status: "launching", progress: 97, message: `Запуск ${build.name}…` },
    },
    {
      delay: 600,
      payload: { status: "running", progress: 100, message: "Игра запущена" },
    },
  ];

  for (const step of steps) {
    await wait(step.delay);
    if (id !== simulationId) return;
    applyProgress(step.payload);
  }
}
