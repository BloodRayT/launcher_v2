// Состояние блокировки доступа: проверка бана на сервере при старте лаунчера.
// Rust-команда check_access (src-tauri/src/core/ban.rs) регистрирует launcher-ID
// установки и возвращает banned/reason/expires. Сервер недоступен → не блокируем.

import { invoke, isTauri } from "@tauri-apps/api/core";
import { journalError, journalInfo } from "./journal.svelte";

/** Ответ Rust-команды check_access (camelCase). */
export interface AccessStatus {
  available: boolean;
  banned: boolean;
  reason: string;
  /** Unix-время окончания бана; 0 — бессрочный. */
  expires: number;
  account: string;
  username: string;
  launcherId: string;
}

export const ban = $state({
  /** Проверка уже завершалась (успешно или нет). */
  checked: false,
  /** Идёт проверка при старте. */
  checking: false,
  /** Игрок забанен — лаунчер полностью заблокирован. */
  blocked: false,
  reason: "",
  expires: 0,
  username: "",
  account: "",
});

let checkPromise: Promise<void> | null = null;

/** Проверить доступ один раз за сессию лаунчера. */
export function checkBan(): Promise<void> {
  if (checkPromise) return checkPromise;
  checkPromise = (async () => {
    if (!isTauri()) {
      ban.checked = true;
      return;
    }
    ban.checking = true;
    try {
      const status = await invoke<AccessStatus>("check_access");
      ban.blocked = status.available && status.banned;
      ban.reason = status.reason ?? "";
      ban.expires = status.expires ?? 0;
      ban.username = status.username ?? "";
      ban.account = status.account ?? "";
      if (ban.blocked) {
        journalInfo("ban", `Доступ закрыт: ${ban.reason || "причина не указана"}`);
      }
    } catch (err) {
      // Сбой проверки не блокирует игрока (fail-open).
      journalError("ban", `Проверка доступа не удалась: ${String(err)}`);
    } finally {
      ban.checking = false;
      ban.checked = true;
    }
  })();
  return checkPromise;
}

/** Повторная проверка после смены аккаунта (вход): переустановить регистрацию
 *  под новой идентичностью (ник/Ely) и обновить статус бана. */
export function recheckBan(): Promise<void> {
  checkPromise = null;
  return checkBan();
}

/** «Навсегда» или дата/время окончания бана по-русски. */
export function banExpiryText(): string {
  if (!ban.expires) return "Навсегда";
  const date = new Date(ban.expires * 1000);
  if (Number.isNaN(date.getTime())) return "Навсегда";
  return date.toLocaleString("ru-RU", {
    day: "numeric",
    month: "long",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}