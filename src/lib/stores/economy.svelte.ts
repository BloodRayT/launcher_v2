// Серверная экономика FenixCraft: баланс FT coins, ежедневный бонус, промокоды,
// кейсы и магазин косметики. Все данные приходят с бэкенда (Rust-команды
// core::economy с идентичностью Ely.by/пиратки). Если сервер недоступен —
// available=false, UI показывает заметку и продолжает в локальном режиме.

import { invoke } from "@tauri-apps/api/core";
import { journalInfo, journalWarn } from "./journal.svelte.ts";
import { profile } from "./profile.svelte.ts";

/** Предмет каталога косметики (сервер). */
export interface ServerCosmetic {
  id: string;
  itemKey: string;
  kind: "avatar" | "background" | "frame" | string;
  title: string;
  price: number;
  rarity: string;
  imageUrl: string;
  owned: boolean;
}

/** Приз кейса. */
export interface CasePrize {
  kind: "coins" | "item" | string;
  amount: number;
  itemKey: string;
  label: string;
  weight?: number;
}

/** Серверный кейс. */
export interface ServerCase {
  id: string;
  title: string;
  desc: string;
  cost: number;
  prizes: CasePrize[];
}

/** Объявление сервера (из /economy/me). */
export interface ServerNotice {
  id: number;
  scope: string;
  message: string;
  expires: number;
}

export interface EconomyState {
  /** Загрузка уже завершалась (успешно или нет). */
  loaded: boolean;
  /** Сервер экономики доступен. */
  available: boolean;
  /** Текст ошибки последней неудачной загрузки. */
  error: string;
  coins: number;
  username: string;
  account: string;
  /** Секунд до следующего ежедневного бонуса; 0 — можно забрать. */
  dailyIn: number;
  dailyCoins: number;
  /** Инвентарь: itemKey -> количество. */
  inventory: Record<string, number>;
  notices: ServerNotice[];
  cases: ServerCase[];
  cosmetics: ServerCosmetic[];
  /** Идёт запрос (чтобы не дёргать кнопки дважды). */
  busy: boolean;
}

export const economy = $state<EconomyState>({
  loaded: false,
  available: false,
  error: "",
  coins: 0,
  username: "",
  account: "",
  dailyIn: 0,
  dailyCoins: 250,
  inventory: {},
  notices: [],
  cases: [],
  cosmetics: [],
  busy: false,
});

/** Результат действия: null — успех, иначе текст ошибки для пользователя. */
type ActionResult = string | null;

interface RawResult {
  available?: boolean;
  success?: boolean;
  error?: string;
  coins?: number;
}

/** Полный ответ /economy/me. */
interface MeResult extends RawResult {
  username?: string;
  account?: string;
  dailyIn?: number;
  dailyCoins?: number;
  inventory?: Record<string, number>;
  notices?: ServerNotice[];
}

/** null — ошибки нет, иначе текст ошибки для пользователя. */
function applyError(result: RawResult | null): string | null {
  if (!result || result.available === false) {
    return result?.error || "Сервер экономики недоступен.";
  }
  if (result.success === false) {
    return result.error || "Сервер отклонил операцию.";
  }
  return null;
}

/** Загрузить состояние экономики: профиль + кейсы + каталог косметики. */
export async function loadEconomy(): Promise<void> {
  if (economy.busy) return;
  economy.busy = true;
  try {
    const [me, cases, cosmetics] = await Promise.all([
      invoke<MeResult>("economy_me"),
      invoke<RawResult & { cases?: ServerCase[]; coins?: number }>("economy_cases"),
      invoke<RawResult & { items?: ServerCosmetic[]; coins?: number }>("economy_cosmetics"),
    ]);
    const error =
      applyError(me) ?? applyError(cases) ?? applyError(cosmetics);
    if (error) {
      economy.available = false;
      economy.error = error;
      economy.loaded = true;
      return;
    }
    economy.available = true;
    economy.error = "";
    economy.username = me.username ?? "";
    economy.account = me.account ?? "";
    economy.coins = me.coins ?? 0;
    economy.dailyIn = me.dailyIn ?? 0;
    economy.dailyCoins = me.dailyCoins ?? 250;
    economy.inventory = me.inventory ?? {};
    economy.notices = me.notices ?? [];
    economy.cases = cases.cases ?? [];
    economy.cosmetics = cosmetics.items ?? [];
    economy.loaded = true;
    journalInfo("economy", `Серверная экономика: баланс ${economy.coins} FT`);
  } catch (err) {
    economy.available = false;
    economy.error = err instanceof Error ? err.message : String(err);
    economy.loaded = true;
    journalWarn("economy", `Экономика недоступна: ${economy.error}`);
  } finally {
    economy.busy = false;
  }
}

/** Забрать ежедневный бонус. null — успех, иначе текст ошибки. */
export async function claimServerDaily(): Promise<ActionResult> {
  const result = await invoke<RawResult & { dailyCoins?: number }>("economy_daily");
  const error = applyError(result);
  if (error) return error;
  economy.coins = result.coins ?? economy.coins;
  economy.dailyIn = 24 * 3600;
  journalInfo("economy", `Ежедневный бонус получен: +${result.dailyCoins ?? 0} FT`);
  return null;
}

/** Результат активации промокода: выданный предмет (itemKey), новый баланс и начислено монет. */
export interface ServerPromoResult {
  itemKey: string | null;
  coins: number;
  coinsDelta: number;
}

/** Активировать промокод на сервере (награда — монеты или предмет). */
export async function redeemServerPromo(
  code: string,
): Promise<{ ok: true; result: ServerPromoResult } | { ok: false; error: string }> {
  // Дельта считается от актуального серверного баланса: без загруженной экономики coinsBefore=0.
  if (!economy.loaded) await loadEconomy();
  const coinsBefore = economy.coins;
  const result = await invoke<RawResult & { item?: string }>("economy_redeem", { code });
  const error = applyError(result);
  if (error) return { ok: false, error };
  const coinsAfter = result.coins ?? economy.coins;
  const coinsDelta = Math.max(0, coinsAfter - coinsBefore);
  economy.coins = coinsAfter;
  // UI и покупки читают локальный profile.coins — серверная награда должна сюда же.
  profile.coins += coinsDelta;
  journalInfo("economy", `Промокод ${code.toUpperCase()} активирован: +${coinsDelta} монет`);
  void loadEconomy();
  return { ok: true, result: { itemKey: result.item ?? null, coins: coinsAfter, coinsDelta } };
}

/** Результат открытия кейса. */
export interface OpenedCase {
  title: string;
  prize: CasePrize;
}

/** Открыть серверный кейс. */
export async function openServerCase(caseId: string): Promise<ActionResult | OpenedCase> {
  const result = await invoke<
    RawResult & { prize?: CasePrize; coins?: number }
  >("economy_open_case", { caseId });
  const error = applyError(result);
  if (error) return error;
  economy.coins = result.coins ?? economy.coins;
  const opened: OpenedCase = {
    title: caseId,
    prize: result.prize ?? { kind: "coins", amount: 0, itemKey: "", label: "" },
  };
  void loadEconomy();
  return opened;
}

/** Купить предмет косметики. */
export async function buyServerCosmetic(itemKey: string): Promise<ActionResult> {
  const result = await invoke<RawResult>("economy_buy", { itemKey });
  const error = applyError(result);
  if (error) return error;
  economy.coins = result.coins ?? economy.coins;
  journalInfo("economy", `Куплено: ${itemKey}`);
  void loadEconomy();
  return null;
}
