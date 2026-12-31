// Ивенты FenixCraft: активные ивенты с карточками и наградами, запись/отмена
// записи. Данные приходят с бэкенда (Rust-команды core::events с идентичностью
// Ely.by/пиратки). Если сервер недоступен — available=false, UI показывает
// пустой список и не блокирует раздел.

import { invoke } from "@tauri-apps/api/core";
import { journalInfo, journalWarn } from "./journal.svelte.ts";

/** Карточка ивента (ответ /events; поля — колонки SQLite + imageUrl и флаги). */
export interface ServerEvent {
  id: number;
  title: string;
  subtitle: string;
  text: string;
  /** Имя файла картинки; пустая строка — картинки нет. */
  image: string;
  /** Абсолютный URL картинки (бекенд) или "" . */
  imageUrl: string;
  prize_coins: number;
  prize_item: string;
  prize_qty: number;
  active: boolean;
  /** Сколько игроков записано. */
  participants: number;
  /** Записан ли текущий игрок. */
  joined: boolean;
}

export interface EventsState {
  /** Загрузка уже завершалась (успешно или нет). */
  loaded: boolean;
  /** Сервер ивентов доступен. */
  available: boolean;
  error: string;
  events: ServerEvent[];
  /** История призов игрока (выданные админом за выполненные ивенты). */
  wins: ServerWin[];
  /** Идёт запрос (чтобы не дёргать кнопки дважды). */
  busy: boolean;
}

/** Выданный приз (ответ /events/wins). */
export interface ServerWin {
  eventId: number;
  title: string;
  coins: number;
  item: string;
  qty: number;
  /** Предмет выдан на сервере (монеты начисляются сразу). */
  itemGiven: boolean;
}

export const events = $state<EventsState>({
  loaded: false,
  available: false,
  error: "",
  events: [],
  wins: [],
  busy: false,
});

interface RawResult {
  available?: boolean;
  error?: string;
  success?: boolean;
}

/** Загрузить список активных ивентов. */
export async function loadEvents(): Promise<void> {
  if (events.busy) return;
  events.busy = true;
  try {
    const result = await invoke<RawResult & { events?: ServerEvent[] }>("events_list");
    if (result.available === false) {
      events.available = false;
      events.error = result.error || "Сервер ивентов недоступен.";
      events.loaded = true;
      return;
    }
    events.available = true;
    events.error = "";
    events.events = result.events ?? [];
    events.loaded = true;
    journalInfo("events", `Ивенты: загружено ${events.events.length}`);
  } catch (err) {
    events.available = false;
    events.error = err instanceof Error ? err.message : String(err);
    events.loaded = true;
    journalWarn("events", `Ивенты недоступны: ${events.error}`);
  } finally {
    events.busy = false;
  }
}

/** История призов игрока; при недоступности сервера — пустой список. */
export async function loadWins(): Promise<void> {
  try {
    const result = await invoke<RawResult & { wins?: ServerWin[] }>("event_wins");
    events.wins = result.available === false ? [] : result.wins ?? [];
  } catch {
    events.wins = [];
  }
}

/** Результат действия: null — успех, иначе текст ошибки для пользователя. */
export type ActionResult = string | null;

function actionError(result: RawResult | null): ActionResult {
  if (!result) return "Сервер не ответил.";
  if (result.available === false || result.success === false) {
    return result.error || "Сервер отклонил операцию.";
  }
  return null;
}

/** Записаться в ивент. null — успех, иначе текст ошибки. */
export async function joinEvent(id: number): Promise<ActionResult> {
  const result = await invoke<RawResult>("event_join", { id });
  const error = actionError(result);
  if (!error) void loadEvents();
  return error;
}

/** Отменить запись в ивент. null — успех, иначе текст ошибки. */
export async function leaveEvent(id: number): Promise<ActionResult> {
  const result = await invoke<RawResult>("event_leave", { id });
  const error = actionError(result);
  if (!error) void loadEvents();
  return error;
}