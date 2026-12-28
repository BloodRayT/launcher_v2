// Состояние мониторинга игровых серверов FenixCraft.
// В Tauri снимок прилетает из Rust: фоновый цикл (net::status) раз в 45 с
// пингует play.fenixcraft.ru по Minecraft Server List Ping, кладёт снимок в
// RwLock и эмитит событие `servers-status`; `get_servers_status` отдаёт
// последний снимок сразу при старте.
// В обычном браузере (npm run dev вне Tauri) для предпросмотра UI берём те же
// данные через публичный статус-API (CORS *) — в приложении этот путь не используется.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { journalError, journalInfo } from "./journal.svelte";

export interface ServerStatus {
  id: string;
  name: string;
  address: string;
  online: boolean;
  playersOnline: number;
  playersMax: number;
  version: string | null;
  latencyMs: number | null;
}

/** Payload события `servers-status` (см. src-tauri/src/net/status.rs). */
export interface ServersStatusPayload {
  onlineServers: number;
  totalServers: number;
  totalPlayers: number;
  maxPlayers: number;
  servers: ServerStatus[];
  /** Unix-время (мс), когда снят снимок. */
  updatedAt: number;
}

export const serversStatus = $state({
  snapshot: null as ServersStatusPayload | null,
  error: null as string | null,
});

let unlisten: UnlistenFn | null = null;
let browserTimer: ReturnType<typeof setInterval> | null = null;
let initPromise: Promise<void> | null = null;
let lastSummary = "";

function applySnapshot(payload: ServersStatusPayload): void {
  serversStatus.snapshot = payload;
  serversStatus.error = null;
  const summary = `${payload.onlineServers}/${payload.totalServers} онлайн, игроков ${payload.totalPlayers}/${payload.maxPlayers}`;
  // В журнал пишем только изменения, чтобы не засорять его каждые 45 с.
  if (summary !== lastSummary) {
    lastSummary = summary;
    journalInfo("servers", `play.fenixcraft.ru: ${summary}`);
  }
}

export function initServersStore(): Promise<void> {
  if (initPromise) return initPromise;
  initPromise = (async () => {
    if (!isTauri()) {
      void pollBrowserPreview();
      browserTimer = setInterval(() => void pollBrowserPreview(), BROWSER_POLL_MS);
      return;
    }

    try {
      unlisten = await listen<ServersStatusPayload>("servers-status", (event) => {
        applySnapshot(event.payload);
      });
    } catch (err) {
      console.error("Не удалось подписаться на servers-status:", err);
    }

    try {
      const snapshot = await invoke<ServersStatusPayload | null>("get_servers_status");
      // Не перетираем более свежее событие, если оно успело прийти раньше.
      if (snapshot && !serversStatus.snapshot) applySnapshot(snapshot);
    } catch (err) {
      console.error("Не удалось получить статус серверов:", err);
      serversStatus.error = "Мониторинг недоступен";
    }
  })();
  return initPromise;
}

export function disposeServersStore(): void {
  unlisten?.();
  unlisten = null;
  if (browserTimer) {
    clearInterval(browserTimer);
    browserTimer = null;
  }
  initPromise = null;
}

// --- Предпросмотр в браузере вне Tauri ---

const BROWSER_PREVIEW_URL = "https://api.mcstatus.io/v2/status/java/play.fenixcraft.ru";
const BROWSER_POLL_MS = 45_000;
const PREVIEW_SERVER = { id: "survival", name: "FenixCraft", address: "play.fenixcraft.ru" };

interface PreviewResponse {
  online?: boolean;
  players?: { online?: number; max?: number };
  version?: { name_raw?: string };
}

async function pollBrowserPreview(): Promise<void> {
  try {
    const res = await fetch(BROWSER_PREVIEW_URL, {
      signal: AbortSignal.timeout(8000),
      cache: "no-store",
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = (await res.json()) as PreviewResponse;
    const online = Boolean(data.online);
    const playersOnline = online ? (data.players?.online ?? 0) : 0;
    const playersMax = online ? (data.players?.max ?? 0) : 0;
    applySnapshot({
      onlineServers: online ? 1 : 0,
      totalServers: 1,
      totalPlayers: playersOnline,
      maxPlayers: playersMax,
      servers: [
        {
          ...PREVIEW_SERVER,
          online,
          playersOnline,
          playersMax,
          version: data.version?.name_raw ?? null,
          latencyMs: null,
        },
      ],
      updatedAt: Date.now(),
    });
  } catch (err) {
    serversStatus.error = err instanceof Error ? err.message : "Мониторинг недоступен";
  }
}
