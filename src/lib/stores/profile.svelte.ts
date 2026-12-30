// Локальное состояние профиля и социалки: монеты, ежедневный вход (с датой
// последнего входа), задания, оформление, скины/плащи, друзья, кланы, промокоды.
// Хранится в localStorage до появления аккаунта на бэкенде fenixcraft.ru (net::api).

import {
  AVATARS,
  BACKGROUNDS,
  CLANS,
  FRAMES,
  ICONS,
  NICK_GRADIENTS,
  findShopItem,
  type CaseDef,
  type Clan,
} from "#lib/data/catalog.ts";
import { findPromoItem, PROMO_CASES, type PromoCaseId, type PromoItemKind } from "#lib/data/promo-cases.ts";
import type { PromoRedeemInfo } from "#lib/data/promo-cases.ts";
import { journalInfo } from "./journal.svelte";

export type ProfileTab = "design" | "cases" | "shop" | "skin";
export type SkinVariant = "steve" | "alex";
export type SkinSource = "catalog" | "custom" | "ely";
export type CaseRarityKey = "common" | "rare" | "epic" | "legendary";

export interface CaseRarityDef {
  key: CaseRarityKey;
  label: string;
  chance: number;
  /** Цвет полосы/подписи в таблице шансов. */
  color: string;
  /** Компенсация монетами, если все предметы уже собраны. */
  fallbackCoins: number;
}

export const CASE_RARITIES: CaseRarityDef[] = [
  { key: "common", label: "Обычные", chance: 55, color: "#cbd5e1", fallbackCoins: 100 },
  { key: "rare", label: "Редкие", chance: 28, color: "#38bdf8", fallbackCoins: 250 },
  { key: "epic", label: "Эпические", chance: 13, color: "#c084fc", fallbackCoins: 500 },
  { key: "legendary", label: "Легендарные", chance: 4, color: "#fbbf24", fallbackCoins: 1200 },
];

/** Стартовое количество вещей по редкостям (17 + 15 + 12 + 8 = 52). */
const INITIAL_RARITY_LEFT: Record<CaseRarityKey, number> = {
  common: 17,
  rare: 15,
  epic: 12,
  legendary: 8,
};

export const CASE_FREE_MINUTES = 60;
export const CASE_DUO_MINUTES = 30;
export const CASE_PAID_PRICE = 500;
export const MAX_FREE_CASES_PER_DAY = 5;

export interface Friend {
  nick: string;
  online: boolean;
  addedAt: number;
}

export interface ClanMessage {
  id: number;
  author: string;
  rank: string;
  time: string;
  text: string;
}

export interface TaskDef {
  id: string;
  title: string;
  description: string;
  reward: number;
  goal: number;
}

export interface CustomSkinState {
  name: string;
  dataUrl: string;
}

export interface ElySkinState {
  nick: string;
  skinDataUrl: string;
  cloakDataUrl: string | null;
}

export const DAILY_REWARDS = [100, 200, 300, 400, 500, 600, 700];
export const STREAK_SHIELD_PRICE = 300;
export const MAX_STREAK_SHIELDS = 2;
export const CLAN_CREATE_COST = 500;

export const TASKS: TaskDef[] = [
  {
    id: "launch",
    title: "Запустить игру",
    description: "Запустите любую сборку с главного экрана",
    reward: 150,
    goal: 1,
  },
  {
    id: "case",
    title: "Открыть кейс",
    description: "Откройте любой кейс в профиле или по промокоду",
    reward: 100,
    goal: 1,
  },
  {
    id: "friend",
    title: "Добавить друга",
    description: "Отправьте заявку в разделе «Друзья»",
    reward: 100,
    goal: 1,
  },
  {
    id: "promo",
    title: "Активировать промокод",
    description: "Введите промокод на вкладке «Кейсы» в профиле",
    reward: 200,
    goal: 1,
  },
];

const PROFILE_KEY = "fenixcraft.profile.v1";

export const profile = $state({
  coins: 0,
  /** Пользователь завершил авторизацию первого запуска (окно не показывать снова). */
  authCompleted: false,
  /** Способ входа: "ely" | "offline" | null — не входил. */
  authMode: null as "ely" | "offline" | null,
  /** Ник текущего аккаунта (для FT coins и профиля). */
  accountNick: null as string | null,
  /** Telegram привязан (друзья и уведомления открываются после привязки). */
  telegramLinked: false,
  /** Сколько дней подряд уже забрано в текущей серии (0..7). */
  dailyDay: 0,
  /** Дата последнего полученного ежедневного входа (YYYY-MM-DD). */
  lastClaimDate: null as string | null,
  dailyClaimedToday: false,
  /** Щиты защиты серии: пропускают пропущенные дни. */
  streakShields: 0,
  /** Активная вкладка страницы «Профиль». */
  tab: "design" as ProfileTab,
  frameId: "frame-basic",
  /** Выбранная аватарка из каталога AVATARS. */
  avatarId: "avatar-1",
  backgroundId: "bg-fields",
  gradientId: null as string | null,
  /** Скин: из каталога бэкенда, свой файл или с Ely.by. null — ещё не выбран. */
  skinSource: null as SkinSource | null,
  skinId: "steve",
  customSkin: null as CustomSkinState | null,
  elySkin: null as ElySkinState | null,
  /** Выбранный плащ из каталога бэкенда. */
  cloakId: null as string | null,
  /** Прогресс бесплатного кейса за игру (минуты, 60 — кейс готов). */
  caseMinutes: 0,
  /** Сколько бесплатных кейсов получено за игру сегодня (до 5). */
  casesToday: 0,
  /** Дата, к которой относится счётчик casesToday (YYYY-MM-DD). */
  casesDay: null as string | null,
  /** Сколько вещей ещё не открыто по редкостям. */
  rarityLeft: { ...INITIAL_RARITY_LEFT } as Record<CaseRarityKey, number>,
  ownedFrames: ["frame-basic"] as string[],
  ownedAvatars: ["avatar-1"] as string[],
  ownedBackgrounds: ["bg-fields"] as string[],
  ownedGradients: [] as string[],
  ownedBadges: [] as string[],
  /** Надетые значки профиля (до трёх), ids из ICONS. */
  equippedBadges: [] as string[],
  friends: [] as Friend[],
  blocked: [] as string[],
  invisible: false,
  clanId: null as string | null,
  /** Кланы, созданные игроком за золотые монеты. */
  createdClans: [] as Clan[],
  messages: [
    { id: 1, author: "Fenix_Ash", rank: "Глава клана", time: "22:14", text: "Всем привет! Собираемся на спавне в 21:00." },
    { id: 2, author: "SnowKeeper", rank: "Участник", time: "22:16", text: "Я за, только докрафчу кирку." },
    { id: 3, author: "DawnWatch", rank: "Участник", time: "22:18", text: "Возьму с собой зелья на огнестойкость." },
  ] as ClanMessage[],
  nextMessageId: 4,
  /** Прогресс заданий: id задания → выполнено шагов. */
  taskProgress: {} as Record<string, number>,
  taskClaimed: [] as string[],
  /** Погашенные промокоды (в Tauri дополнительно проверяются в Rust). */
  usedPromoCodes: [] as string[],
});

// --- Даты и ежедневный вход ---

function dateKey(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

function parseDateKey(value: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!m) return null;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return Number.isNaN(d.getTime()) ? null : d;
}

/** Сколько календарных дней прошло между двумя датами (b - a). */
function daysBetween(a: string, b: string): number | null {
  const da = parseDateKey(a);
  const db = parseDateKey(b);
  if (!da || !db) return null;
  return Math.round((db.getTime() - da.getTime()) / 86_400_000);
}

/** Пересчитать доступность и серию ежедневного входа по текущей дате. */
export function refreshDailyState(): void {
  const today = dateKey(new Date());
  const last = profile.lastClaimDate;
  if (!last) {
    profile.dailyClaimedToday = false;
    return;
  }
  if (last === today) {
    profile.dailyClaimedToday = true;
    return;
  }
  profile.dailyClaimedToday = false;
  const diff = daysBetween(last, today);
  if (diff === null || diff <= 1) return; // вчера — серия продолжается
  // Пропущено diff - 1 дней: щиты серии покрывают пропуски, остальное — сброс.
  const missed = diff - 1;
  if (profile.streakShields >= missed) {
    profile.streakShields -= missed;
  } else if (profile.streakShields > 0) {
    profile.streakShields = 0;
    profile.dailyDay = 0;
  } else {
    profile.dailyDay = 0;
  }
}

/** Сбросить дневной счётчик бесплатных кейсов при смене даты. */
export function refreshCaseDay(): void {
  const today = dateKey(new Date());
  if (profile.casesDay !== today) {
    profile.casesDay = today;
    profile.casesToday = 0;
  }
}

export interface DailyDayView {
  i: number;
  amount: number;
  claimed: boolean;
  current: boolean;
}

/** Разметка 7 дней ежедневного входа для UI. */
export function dailyDays(): DailyDayView[] {
  const currentIndex = Math.min(profile.dailyDay, DAILY_REWARDS.length - 1);
  const claimedCount = profile.dailyClaimedToday
    ? Math.min(profile.dailyDay, DAILY_REWARDS.length)
    : currentIndex;
  return DAILY_REWARDS.map((amount, i) => ({
    i,
    amount,
    claimed: i < claimedCount,
    current: !profile.dailyClaimedToday && i === currentIndex,
  }));
}

export function nextDailyAmount(): number {
  return DAILY_REWARDS[Math.min(profile.dailyDay, DAILY_REWARDS.length - 1)];
}

/** Забрать ежедневную награду. Возвращает сумму или null, если уже забрано. */
export function claimDailyReward(): number | null {
  refreshDailyState();
  if (profile.dailyClaimedToday) return null;
  const index = Math.min(profile.dailyDay, DAILY_REWARDS.length - 1);
  const amount = DAILY_REWARDS[index];
  profile.coins += amount;
  profile.dailyDay = Math.min(profile.dailyDay + 1, DAILY_REWARDS.length);
  profile.lastClaimDate = dateKey(new Date());
  profile.dailyClaimedToday = true;
  journalInfo("coins", `Получена ежедневная награда: ${amount} монет (баланс ${profile.coins})`);
  return amount;
}

/** Купить щит защиты серии за монеты. */
export function buyStreakShield(): string | null {
  if (profile.streakShields >= MAX_STREAK_SHIELDS) {
    return `Уже куплено максимум щитов: ${MAX_STREAK_SHIELDS} из ${MAX_STREAK_SHIELDS}`;
  }
  if (profile.coins < STREAK_SHIELD_PRICE) {
    return `Не хватает монет: нужно ${STREAK_SHIELD_PRICE}, у вас ${profile.coins}`;
  }
  profile.coins -= STREAK_SHIELD_PRICE;
  profile.streakShields += 1;
  journalInfo("coins", `Куплен щит серии ежедневного входа (${profile.streakShields}/${MAX_STREAK_SHIELDS})`);
  return null;
}

// --- Задания ---

export function taskProgress(id: string): number {
  return Math.min(TASKS.find((t) => t.id === id)?.goal ?? 0, profile.taskProgress[id] ?? 0);
}

export function bumpTask(id: string): void {
  const def = TASKS.find((t) => t.id === id);
  if (!def) return;
  const current = profile.taskProgress[id] ?? 0;
  if (current >= def.goal) return;
  profile.taskProgress[id] = current + 1;
  if (current + 1 >= def.goal) {
    journalInfo("tasks", `Задание выполнено: «${def.title}» — награда ${def.reward} монет ждёт получения`);
  }
}

/** Получить награду за выполненное задание. Возвращает сумму или текст ошибки. */
export function claimTask(id: string): { ok: true; amount: number } | { ok: false; error: string } {
  const def = TASKS.find((t) => t.id === id);
  if (!def) return { ok: false, error: "Задание не найдено" };
  if (profile.taskClaimed.includes(id)) return { ok: false, error: "Награда за задание уже получена" };
  if (taskProgress(id) < def.goal) return { ok: false, error: "Задание ещё не выполнено" };
  profile.taskClaimed.push(id);
  profile.coins += def.reward;
  journalInfo("tasks", `Получена награда за задание «${def.title}»: ${def.reward} монет (баланс ${profile.coins})`);
  return { ok: true, amount: def.reward };
}

export function noteGameLaunched(): void {
  bumpTask("launch");
}

export function noteCaseOpened(): void {
  bumpTask("case");
}

// --- Друзья ---

const NICK_RE = /^[A-Za-z0-9_]{3,16}$/;

/** Добавить друга по нику. Возвращает текст ошибки или null при успехе. */
export function addFriend(rawNick: string): string | null {
  const nick = rawNick.trim();
  if (!NICK_RE.test(nick)) return "Ник: 3–16 символов — латиница, цифры и _";
  const lower = nick.toLowerCase();
  if (profile.friends.some((f) => f.nick.toLowerCase() === lower)) return "Этот игрок уже в друзьях";
  if (profile.blocked.some((b) => b.toLowerCase() === lower)) return "Игрок находится в заблокированных";
  profile.friends.push({ nick, online: false, addedAt: Date.now() });
  bumpTask("friend");
  journalInfo("friends", `Заявка в друзья отправлена: ${nick}`);
  return null;
}

export function removeFriend(nick: string): void {
  profile.friends = profile.friends.filter((f) => f.nick !== nick);
  journalInfo("friends", `Игрок удалён из друзей: ${nick}`);
}

export function blockFriend(nick: string): void {
  profile.friends = profile.friends.filter((f) => f.nick !== nick);
  if (!profile.blocked.includes(nick)) profile.blocked.push(nick);
  journalInfo("friends", `Игрок заблокирован: ${nick}`);
}

export function unblockPlayer(nick: string): void {
  profile.blocked = profile.blocked.filter((b) => b !== nick);
}

// --- Кланы ---

export function allClans(): Clan[] {
  return [...CLANS, ...profile.createdClans];
}

export function postClanMessage(text: string, author: string): void {
  const clean = text.trim();
  if (!clean) return;
  const now = new Date();
  const time = `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
  profile.messages.push({ id: profile.nextMessageId++, author, rank: "Участник", time, text: clean });
}

export function joinClan(clanId: string): void {
  const clan = allClans().find((c) => c.id === clanId);
  if (!clan) return;
  profile.clanId = clan.id;
  journalInfo("clan", `Вступление в клан: ${clan.name}`);
}

export function leaveClan(): void {
  const current = allClans().find((c) => c.id === profile.clanId);
  profile.clanId = null;
  if (current) journalInfo("clan", `Выход из клана: ${current.name}`);
}

/** Создать клан за золотые монеты. Возвращает текст ошибки или null. */
export function createClan(rawName: string, rawTag: string, leader: string): string | null {
  const name = rawName.trim();
  const tag = rawTag.trim();
  if (name.length < 3 || name.length > 24) return "Название клана: от 3 до 24 символов";
  if (!/^[A-Za-zА-Яа-яЁё0-9]{1,3}$/.test(tag)) return "Метка клана: 1–3 буквы или цифры";
  const lower = name.toLowerCase();
  if (allClans().some((c) => c.name.toLowerCase() === lower)) return "Клан с таким названием уже существует";
  if (profile.clanId) return "Сначала выйдите из текущего клана";
  if (profile.coins < CLAN_CREATE_COST) {
    return `Не хватает золотых монет: создание клана стоит ${CLAN_CREATE_COST}, у вас ${profile.coins}`;
  }
  profile.coins -= CLAN_CREATE_COST;
  const clan: Clan = {
    id: `clan-${Date.now()}`,
    name,
    badge: tag.toUpperCase(),
    leader,
    createdBy: leader,
    rank: "Дерево I",
    members: 1,
    maxMembers: 100,
    wins: 0,
    points: 0,
  };
  profile.createdClans.push(clan);
  profile.clanId = clan.id;
  journalInfo("clan", `Создан клан «${name}» за ${CLAN_CREATE_COST} золотых монет (баланс ${profile.coins})`);
  return null;
}

/**
 * Удалить клан. Id клана крепится за создателем: удалить может только создатель
 * (или админ, если роль будет подключена к бэкенду). Возвращает текст ошибки или null.
 */
export function deleteClan(clanId: string, actor: string, isAdmin = false): string | null {
  const clan = profile.createdClans.find((c) => c.id === clanId);
  if (!clan) return "Клан не найден";
  if (!isAdmin && clan.createdBy !== actor) return "Клан может удалить только его создатель";
  profile.createdClans = profile.createdClans.filter((c) => c.id !== clanId);
  if (profile.clanId === clanId) profile.clanId = null;
  journalInfo("clan", `Клан «${clan.name}» удалён`);
  return null;
}

// --- Магазин, оформление, кейсы ---

export type ShopKind = "frame" | "avatar" | "background" | "gradient" | "badge";

/** Купить предмет магазина за монеты (рамка/аватарка/фон/градиент/значок). Возвращает текст ошибки или null. */
export function buyShopItem(kind: ShopKind, id: string, price: number, name: string): string | null {
  const owned =
    kind === "frame"
      ? profile.ownedFrames
      : kind === "avatar"
        ? profile.ownedAvatars
        : kind === "background"
          ? profile.ownedBackgrounds
          : kind === "badge"
            ? profile.ownedBadges
            : profile.ownedGradients;
  if (owned.includes(id)) return null;
  if (profile.coins < price) return `Не хватает монет: нужно ${price}, у вас ${profile.coins}`;
  profile.coins -= price;
  owned.push(id);
  journalInfo("shop", `Куплено оформление «${name}» за ${price} монет`);
  return null;
}

export function equipFrame(id: string): void {
  profile.frameId = id;
}

export function equipAvatar(id: string): void {
  profile.avatarId = id;
}

export function equipBackground(id: string): void {
  profile.backgroundId = id;
}

export function equipGradient(id: string | null): void {
  profile.gradientId = id;
}

export function ownsItem(kind: ShopKind, id: string): boolean {
  const owned =
    kind === "frame"
      ? profile.ownedFrames
      : kind === "avatar"
        ? profile.ownedAvatars
        : kind === "background"
          ? profile.ownedBackgrounds
          : kind === "badge"
            ? profile.ownedBadges
            : profile.ownedGradients;
  return owned.includes(id);
}

/** Надеть/снять значок профиля (не больше трёх одновременно). Возвращает текст ошибки или null. */
export function toggleBadge(id: string): string | null {
  if (!profile.ownedBadges.includes(id)) return "Значок ещё не куплен";
  const idx = profile.equippedBadges.indexOf(id);
  if (idx >= 0) {
    profile.equippedBadges.splice(idx, 1);
    return null;
  }
  if (profile.equippedBadges.length >= MAX_EQUIPPED_BADGES) {
    return `Можно надеть не больше трёх значков (сейчас ${MAX_EQUIPPED_BADGES})`;
  }
  profile.equippedBadges.push(id);
  return null;
}

export const MAX_EQUIPPED_BADGES = 3;

export type OpenCaseResult =
  | { ok: true; id: string; name: string }
  | { ok: false; error: string };

/** Открыть кейс за монеты: случайная награда из пула, которой ещё нет. */
export function openCase(def: CaseDef): OpenCaseResult {
  if (profile.coins < def.price) {
    return { ok: false, error: `Не хватает монет: нужно ${def.price}, у вас ${profile.coins}` };
  }
  const available = def.pool.filter((id) => !ownsItem(def.rewardKind, id));
  if (available.length === 0) {
    return { ok: false, error: "Все награды этого кейса уже открыты" };
  }
  const id = available[Math.floor(Math.random() * available.length)];
  const item = findShopItem(def.rewardKind, id);
  if (!item) return { ok: false, error: "Награда кейса не найдена" };
  profile.coins -= def.price;
  if (def.rewardKind === "frame") profile.ownedFrames.push(id);
  else if (def.rewardKind === "background") profile.ownedBackgrounds.push(id);
  else profile.ownedGradients.push(id);
  noteCaseOpened();
  journalInfo("cases", `Открыт «${def.name}» за ${def.price} монет: получено «${item.name}»`);
  return { ok: true, id, name: item.name };
}

// --- Кейсы за промокоды (5 уровней) ---

export type PromoReward =
  | { kind: "item"; itemKind: PromoItemKind; itemId: string; itemName: string; itemStyle: string; itemImage?: string }
  | { kind: "coins"; amount: number };

export interface PromoOpenResult {
  code: string;
  caseId: PromoCaseId;
  caseName: string;
  tierLabel: string;
  tierStyle: string;
  description: string;
  reward: PromoReward;
  bonusCoins: number;
}

/** Открыть кейс уровня из промокода и выдать случайную награду. */
export function openPromoCase(redeem: PromoRedeemInfo): { ok: true; result: PromoOpenResult } | { ok: false; error: string } {
  const def = PROMO_CASES[redeem.caseId];
  if (!def) return { ok: false, error: "Неизвестный уровень кейса" };

  if (!profile.usedPromoCodes.includes(redeem.code)) profile.usedPromoCodes.push(redeem.code);

  const available = def.pool.filter((entry) => !ownsItem(entry.kind, entry.id));
  let reward: PromoReward;
  if (available.length > 0) {
    const pick = available[Math.floor(Math.random() * available.length)];
    const item = findPromoItem(pick.kind, pick.id);
    if (!item) return { ok: false, error: "Награда кейса не найдена в каталоге" };
    if (pick.kind === "frame") profile.ownedFrames.push(pick.id);
    else if (pick.kind === "avatar") profile.ownedAvatars.push(pick.id);
    else if (pick.kind === "background") profile.ownedBackgrounds.push(pick.id);
    else profile.ownedGradients.push(pick.id);
    reward = {
      kind: "item",
      itemKind: pick.kind,
      itemId: pick.id,
      itemName: item.name,
      itemStyle: item.style,
      itemImage: item.image,
    };
  } else {
    const amount = def.fallbackCoins;
    profile.coins += amount;
    reward = { kind: "coins", amount };
  }

  if (def.bonusCoins > 0) profile.coins += def.bonusCoins;

  bumpTask("promo");
  noteCaseOpened();

  const caseName = redeem.caseName || def.name;
  const rewardLabel = reward.kind === "coins" ? `${reward.amount} монет` : `«${reward.itemName}»`;
  journalInfo(
    "cases",
    `Промокод ${redeem.code} активирован: «${caseName}» (уровень ${def.tier}) — выпало ${rewardLabel}` +
      (def.bonusCoins > 0 ? ` + ${def.bonusCoins} бонусных монет` : ""),
  );
  return {
    ok: true,
    result: {
      code: redeem.code,
      caseId: def.id,
      caseName,
      tierLabel: def.label,
      tierStyle: def.style,
      description: redeem.description,
      reward,
      bonusCoins: def.bonusCoins,
    },
  };
}

// --- Скин и плащ ---

export function equipCatalogSkin(id: string): void {
  profile.skinSource = "catalog";
  profile.skinId = id;
}

export function equipCustomSkin(skin: CustomSkinState): void {
  profile.customSkin = skin;
  profile.skinSource = "custom";
}

export function equipElySkin(skin: ElySkinState): void {
  profile.elySkin = skin;
  profile.skinSource = "ely";
}

export function setCloak(id: string | null): void {
  profile.cloakId = id;
}

// --- Кейсы за игру ---

export interface MysteryCaseReward {
  rarity: CaseRarityKey;
  rarityLabel: string;
  rarityColor: string;
  itemKind?: PromoItemKind;
  itemId?: string;
  itemName?: string;
  itemStyle?: string;
  itemImage?: string;
  coins: number;
  free: boolean;
}

export type OpenMysteryResult =
  | { ok: true; reward: MysteryCaseReward }
  | { ok: false; error: string };

/** Накопить минуты к бесплатному кейсу (вдвоём в одном мире — вдвое быстрее). */
export function advanceCaseProgress(minutes: number, duo = false): void {
  refreshCaseDay();
  if (profile.casesToday >= MAX_FREE_CASES_PER_DAY) return;
  if (profile.caseMinutes >= CASE_FREE_MINUTES) return;
  const step = duo ? minutes * 2 : minutes;
  profile.caseMinutes = Math.min(CASE_FREE_MINUTES, profile.caseMinutes + Math.max(0, step));
}

function pickWeightedRarity(): CaseRarityDef | null {
  const available = CASE_RARITIES.filter((r) => profile.rarityLeft[r.key] > 0);
  if (available.length === 0) return null;
  const total = available.reduce((sum, r) => sum + r.chance, 0);
  let roll = Math.random() * total;
  for (const rarity of available) {
    roll -= rarity.chance;
    if (roll <= 0) return rarity;
  }
  return available[available.length - 1] ?? null;
}

/** Открыть кейс: бесплатный (за 60 минут игры) или за 500 монет. */
export function openMysteryCase(free: boolean): OpenMysteryResult {
  refreshCaseDay();
  if (free) {
    if (profile.casesToday >= MAX_FREE_CASES_PER_DAY) {
      return { ok: false, error: "На сегодня бесплатные кейсы закончились — приходите завтра" };
    }
    if (profile.caseMinutes < CASE_FREE_MINUTES) {
      return { ok: false, error: "Кейс ещё не готов: играйте, чтобы накопить 60 минут" };
    }
  } else if (profile.coins < CASE_PAID_PRICE) {
    return {
      ok: false,
      error: `Не хватает монет: нужно ${CASE_PAID_PRICE}, у вас ${profile.coins}`,
    };
  }

  const rarity = pickWeightedRarity();
  if (!rarity) return { ok: false, error: "Все вещи из кейсов уже открыты" };

  if (free) {
    profile.caseMinutes = 0;
    profile.casesToday += 1;
  } else {
    profile.coins -= CASE_PAID_PRICE;
  }
  profile.rarityLeft[rarity.key] = Math.max(0, profile.rarityLeft[rarity.key] - 1);

  const candidates: Array<{ kind: PromoItemKind; id: string }> = [];
  for (const item of FRAMES) if (item.price > 0 && !ownsItem("frame", item.id)) candidates.push({ kind: "frame", id: item.id });
  for (const item of AVATARS) {
    if (item.price > 0 && !ownsItem("avatar", item.id)) candidates.push({ kind: "avatar", id: item.id });
  }
  for (const item of BACKGROUNDS) {
    if (item.price > 0 && !ownsItem("background", item.id)) candidates.push({ kind: "background", id: item.id });
  }
  for (const item of NICK_GRADIENTS) if (!ownsItem("gradient", item.id)) candidates.push({ kind: "gradient", id: item.id });

  let reward: MysteryCaseReward;
  if (candidates.length > 0) {
    const pick = candidates[Math.floor(Math.random() * candidates.length)];
    const item = findPromoItem(pick.kind, pick.id);
    if (!item) return { ok: false, error: "Награда кейса не найдена в каталоге" };
    if (pick.kind === "frame") profile.ownedFrames.push(pick.id);
    else if (pick.kind === "avatar") profile.ownedAvatars.push(pick.id);
    else if (pick.kind === "background") profile.ownedBackgrounds.push(pick.id);
    else profile.ownedGradients.push(pick.id);
    reward = {
      rarity: rarity.key,
      rarityLabel: rarity.label,
      rarityColor: rarity.color,
      itemKind: pick.kind,
      itemId: pick.id,
      itemName: item.name,
      itemStyle: item.style,
      itemImage: item.image,
      coins: 0,
      free,
    };
  } else {
    profile.coins += rarity.fallbackCoins;
    reward = {
      rarity: rarity.key,
      rarityLabel: rarity.label,
      rarityColor: rarity.color,
      coins: rarity.fallbackCoins,
      free,
    };
  }

  noteCaseOpened();
  const rewardLabel = reward.itemName ? `«${reward.itemName}»` : `${reward.coins} монет`;
  journalInfo(
    "cases",
    `${free ? "Бесплатный кейс за игру" : `Куплен кейс за ${CASE_PAID_PRICE} монет`}: ` +
      `${rarity.label.toLowerCase()} — ${rewardLabel}`,
  );
  return { ok: true, reward };
}

// --- Авторизация (первый запуск, FT coins, Telegram-2FA) ---

/** Отметить вход завершённым: окно авторизации первого запуска больше не показывается. */
export function finishAuth(mode: "ely" | "offline", nick: string): void {
  profile.authMode = mode;
  profile.accountNick = nick.trim() || null;
  profile.authCompleted = true;
}

/** Отметить привязку Telegram (друзья и FT coins открываются после неё). */
export function setTelegramLinked(linked: boolean): void {
  profile.telegramLinked = linked;
}

/** Выйти из аккаунта: сброс авторизации и привязки Telegram. */
export function resetAuth(): void {
  profile.authMode = null;
  profile.accountNick = null;
  profile.telegramLinked = false;
  profile.authCompleted = false;
}

// --- Персистентность (localStorage) ---

interface PersistedProfile {
  coins: number;
  authCompleted: boolean;
  authMode: "ely" | "offline" | null;
  accountNick: string | null;
  telegramLinked: boolean;
  dailyDay: number;
  lastClaimDate: string | null;
  streakShields: number;
  frameId: string;
  avatarId: string;
  backgroundId: string;
  gradientId: string | null;
  skinSource: SkinSource | null;
  skinId: string;
  customSkin: CustomSkinState | null;
  elySkin: ElySkinState | null;
  cloakId: string | null;
  caseMinutes: number;
  casesToday: number;
  casesDay: string | null;
  rarityLeft: Record<CaseRarityKey, number>;
  ownedFrames: string[];
  ownedAvatars: string[];
  ownedBackgrounds: string[];
  ownedGradients: string[];
  ownedBadges: string[];
  equippedBadges: string[];
  friends: Friend[];
  blocked: string[];
  invisible: boolean;
  clanId: string | null;
  createdClans: Clan[];
  taskProgress: Record<string, number>;
  taskClaimed: string[];
  usedPromoCodes: string[];
}

function persistedSnapshot(): PersistedProfile {
  return {
    coins: profile.coins,
    authCompleted: profile.authCompleted,
    authMode: profile.authMode,
    accountNick: profile.accountNick,
    telegramLinked: profile.telegramLinked,
    dailyDay: profile.dailyDay,
    lastClaimDate: profile.lastClaimDate,
    streakShields: profile.streakShields,
    frameId: profile.frameId,
    avatarId: profile.avatarId,
    backgroundId: profile.backgroundId,
    gradientId: profile.gradientId,
    skinSource: profile.skinSource,
    skinId: profile.skinId,
    customSkin: profile.customSkin,
    elySkin: profile.elySkin,
    cloakId: profile.cloakId,
    caseMinutes: profile.caseMinutes,
    casesToday: profile.casesToday,
    casesDay: profile.casesDay,
    rarityLeft: { ...profile.rarityLeft },
    ownedFrames: [...profile.ownedFrames],
    ownedAvatars: [...profile.ownedAvatars],
    ownedBackgrounds: [...profile.ownedBackgrounds],
    ownedGradients: [...profile.ownedGradients],
    ownedBadges: [...profile.ownedBadges],
    equippedBadges: [...profile.equippedBadges],
    friends: profile.friends.map((f) => ({ ...f })),
    blocked: [...profile.blocked],
    invisible: profile.invisible,
    clanId: profile.clanId,
    createdClans: profile.createdClans.map((c) => ({ ...c })),
    taskProgress: { ...profile.taskProgress },
    taskClaimed: [...profile.taskClaimed],
    usedPromoCodes: [...profile.usedPromoCodes],
  };
}

function asStringArray(value: unknown, fallback: string[]): string[] {
  return Array.isArray(value) ? value.filter((x): x is string => typeof x === "string") : fallback;
}

function loadPersistedProfile(): void {
  if (typeof localStorage === "undefined") return;
  let raw: string | null = null;
  try {
    raw = localStorage.getItem(PROFILE_KEY);
  } catch {
    return;
  }
  if (!raw) return;
  try {
    const saved = JSON.parse(raw) as Partial<PersistedProfile>;
    if (typeof saved.coins === "number" && Number.isFinite(saved.coins)) profile.coins = Math.max(0, Math.floor(saved.coins));
    if (typeof saved.authCompleted === "boolean") profile.authCompleted = saved.authCompleted;
    if (saved.authMode === "ely" || saved.authMode === "offline") profile.authMode = saved.authMode;
    else if (saved.authMode === null) profile.authMode = null;
    if (typeof saved.accountNick === "string") profile.accountNick = saved.accountNick;
    else if (saved.accountNick === null) profile.accountNick = null;
    if (typeof saved.telegramLinked === "boolean") profile.telegramLinked = saved.telegramLinked;
    if (typeof saved.dailyDay === "number" && Number.isFinite(saved.dailyDay)) {
      profile.dailyDay = Math.min(DAILY_REWARDS.length, Math.max(0, Math.floor(saved.dailyDay)));
    }
    if (typeof saved.lastClaimDate === "string") profile.lastClaimDate = saved.lastClaimDate;
    if (typeof saved.streakShields === "number") {
      profile.streakShields = Math.min(MAX_STREAK_SHIELDS, Math.max(0, Math.floor(saved.streakShields)));
    }
    if (typeof saved.frameId === "string") profile.frameId = saved.frameId;
    if (typeof saved.avatarId === "string") profile.avatarId = saved.avatarId;
    if (typeof saved.backgroundId === "string") profile.backgroundId = saved.backgroundId;
    if (saved.gradientId === null || typeof saved.gradientId === "string") profile.gradientId = saved.gradientId;
    if (saved.skinSource === "catalog" || saved.skinSource === "custom" || saved.skinSource === "ely") {
      profile.skinSource = saved.skinSource;
    } else if (saved.skinSource === null) {
      profile.skinSource = null;
    }
    if (typeof saved.skinId === "string") profile.skinId = saved.skinId;
    if (saved.customSkin && typeof saved.customSkin.name === "string" && typeof saved.customSkin.dataUrl === "string") {
      profile.customSkin = { name: saved.customSkin.name, dataUrl: saved.customSkin.dataUrl };
    }
    if (saved.elySkin && typeof saved.elySkin.nick === "string" && typeof saved.elySkin.skinDataUrl === "string") {
      profile.elySkin = {
        nick: saved.elySkin.nick,
        skinDataUrl: saved.elySkin.skinDataUrl,
        cloakDataUrl: typeof saved.elySkin.cloakDataUrl === "string" ? saved.elySkin.cloakDataUrl : null,
      };
    }
    if (saved.cloakId === null || typeof saved.cloakId === "string") profile.cloakId = saved.cloakId;
    if (typeof saved.caseMinutes === "number" && Number.isFinite(saved.caseMinutes)) {
      profile.caseMinutes = Math.min(CASE_FREE_MINUTES, Math.max(0, saved.caseMinutes));
    }
    if (typeof saved.casesToday === "number" && Number.isFinite(saved.casesToday)) {
      profile.casesToday = Math.min(MAX_FREE_CASES_PER_DAY, Math.max(0, Math.floor(saved.casesToday)));
    }
    if (saved.casesDay === null || typeof saved.casesDay === "string") profile.casesDay = saved.casesDay;
    if (saved.rarityLeft && typeof saved.rarityLeft === "object") {
      const left = { ...INITIAL_RARITY_LEFT };
      for (const rarity of CASE_RARITIES) {
        const value = (saved.rarityLeft as Partial<Record<CaseRarityKey, unknown>>)[rarity.key];
        if (typeof value === "number" && Number.isFinite(value)) left[rarity.key] = Math.max(0, Math.floor(value));
      }
      profile.rarityLeft = left;
    }
    profile.ownedFrames = asStringArray(saved.ownedFrames, profile.ownedFrames);
    profile.ownedAvatars = asStringArray(saved.ownedAvatars, profile.ownedAvatars);
    profile.ownedBackgrounds = asStringArray(saved.ownedBackgrounds, profile.ownedBackgrounds);
    profile.ownedGradients = asStringArray(saved.ownedGradients, profile.ownedGradients);
    profile.ownedBadges = asStringArray(saved.ownedBadges, []).filter((id) => ICONS.some((i) => i.id === id));
    profile.equippedBadges = asStringArray(saved.equippedBadges, [])
      .filter((id) => ICONS.some((i) => i.id === id))
      .slice(0, MAX_EQUIPPED_BADGES);
    if (Array.isArray(saved.friends)) {
      profile.friends = saved.friends.filter(
        (f): f is Friend => !!f && typeof f.nick === "string" && typeof f.online === "boolean" && typeof f.addedAt === "number",
      );
    }
    profile.blocked = asStringArray(saved.blocked, []);
    if (typeof saved.invisible === "boolean") profile.invisible = saved.invisible;
    if (saved.clanId === null || typeof saved.clanId === "string") profile.clanId = saved.clanId;
    if (Array.isArray(saved.createdClans)) {
      profile.createdClans = saved.createdClans.filter(
        (c): c is Clan => !!c && typeof c.id === "string" && typeof c.name === "string" && typeof c.badge === "string",
      );
    }
    if (saved.taskProgress && typeof saved.taskProgress === "object") {
      const out: Record<string, number> = {};
      for (const [key, value] of Object.entries(saved.taskProgress)) {
        if (typeof value === "number" && Number.isFinite(value)) out[key] = value;
      }
      profile.taskProgress = out;
    }
    profile.taskClaimed = asStringArray(saved.taskClaimed, []);
    profile.usedPromoCodes = asStringArray(saved.usedPromoCodes, []);
  } catch {
    // битые данные — начинаем с чистового профиля
  }
}

let initPromise: Promise<void> | null = null;

/** Загрузить профиль из localStorage, проверить ежедневную серию и включить автосохранение. */
export function initProfileStore(): Promise<void> {
  if (initPromise) return initPromise;
  initPromise = (async () => {
    loadPersistedProfile();
    refreshDailyState();
    refreshCaseDay();
    if (typeof window === "undefined") return;
    $effect.root(() => {
      $effect(() => {
        const json = JSON.stringify(persistedSnapshot());
        try {
          localStorage.setItem(PROFILE_KEY, json);
        } catch {
          // переполнение или приватный режим — просто не сохраняем
        }
      });
    });
  })();
  return initPromise;
}
