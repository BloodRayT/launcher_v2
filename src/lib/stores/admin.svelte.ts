// Сессия админ-кабинета лаунчера: пароль + 2FA, токен и прокси-запросы к
// серверному админ-API. Rust-команды core::panel (panel_login / panel_request)
// добавляют Bearer-токен — прямой fetch из WebView не проходит из-за CORS.
// Токен хранится в localStorage до истечения срока (12 ч) — переживает перезапуск.

import { invoke } from "@tauri-apps/api/core";
import { journalInfo, journalWarn } from "./journal.svelte";

const TOKEN_KEY = "fc_admin_token";

export interface AdminToken {
  token: string;
  /** Время истечения, Unix-миллисекунды (как в ответе /panel/login). */
  expiresAt: number;
}

export interface AdminState {
  /** Вход выполнен: есть действующий токен. */
  loggedIn: boolean;
  /** Идёт запрос входа. */
  loggingIn: boolean;
  /** Сервер просит код 2FA на этом входе. */
  needCode: boolean;
  /** Ошибка последнего действия. */
  error: string;
  /** 2FA включена на сервере (после входа). */
  twoFaEnabled: boolean;
}

export const admin = $state<AdminState>({
  loggedIn: false,
  loggingIn: false,
  needCode: false,
  error: "",
  twoFaEnabled: false,
});

/** Ошибка Rust-команды panel_*: {status, detail} (status=0 — сервер недоступен). */
interface PanelError {
  status: number;
  detail: string;
}

function errorText(err: unknown): string {
  if (err && typeof err === "object" && "detail" in err) {
    const e = err as PanelError;
    return e.detail || "Сервер отклонил запрос.";
  }
  return err instanceof Error ? err.message : String(err);
}

function readStoredToken(): AdminToken | null {
  try {
    const raw = localStorage.getItem(TOKEN_KEY);
    if (!raw) return null;
    const saved = JSON.parse(raw) as AdminToken;
    if (!saved?.token) return null;
    if (saved.expiresAt && saved.expiresAt <= Date.now()) {
      localStorage.removeItem(TOKEN_KEY);
      return null;
    }
    return saved;
  } catch {
    return null;
  }
}

export function storedToken(): AdminToken | null {
  return readStoredToken();
}

/** Войти: пароль + (при включённой 2FA) код из аутентификатора. */
export async function adminLogin(password: string, code: string): Promise<boolean> {
  admin.loggingIn = true;
  admin.error = "";
  admin.needCode = false;
  try {
    const result = await invoke<AdminToken & { twoFa?: boolean }>("panel_login", {
      password,
      code,
    });
    localStorage.setItem(
      TOKEN_KEY,
      JSON.stringify({ token: result.token, expiresAt: result.expiresAt } satisfies AdminToken),
    );
    admin.loggedIn = true;
    admin.twoFaEnabled = Boolean(result.twoFa);
    journalInfo("admin", "Вход в админ-кабинет выполнен");
    return true;
  } catch (err) {
    const text = errorText(err);
    admin.error = text;
    // 403 без кода — сервер требует 2FA: показываем поле ввода.
    if (err && typeof err === "object" && "status" in err && (err as PanelError).status === 403) {
      admin.needCode = true;
    }
    return false;
  } finally {
    admin.loggingIn = false;
  }
}

/** Завершить сессию: стереть токен, показать форму входа. */
export function adminLogout(): void {
  localStorage.removeItem(TOKEN_KEY);
  admin.loggedIn = false;
  admin.needCode = false;
  admin.error = "";
  admin.twoFaEnabled = false;
}

/** Запрос к админ-API через Rust-прокси. Бросает {status, detail} при ошибке. */
export async function panelRequest<T = unknown>(
  method: "GET" | "POST" | "DELETE",
  path: string,
  body?: unknown,
): Promise<T> {
  const saved = readStoredToken();
  if (!saved) {
    adminLogout();
    throw { status: 401, detail: "Сессия истекла — войдите заново." } satisfies PanelError;
  }
  try {
    return (await invoke<T>("panel_request", {
      method,
      path,
      token: saved.token,
      body: body ?? null,
    })) as T;
  } catch (err) {
    // 401 — токен протух: сбрасываем сессию, чтобы не висеть с ошибкой.
    if (err && typeof err === "object" && "status" in err && (err as PanelError).status === 401) {
      adminLogout();
    }
    journalWarn("admin", `Ошибка ${method} ${path}: ${errorText(err)}`);
    throw err;
  }
}
