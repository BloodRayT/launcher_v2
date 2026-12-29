// Кейсы за промокоды: 5 уровней от простого до платинового.
// Промокод ищется в promocodes.yaml (Rust core::promo в Tauri,
// встроенная копия YAML в браузерном предпросмотре) и открывает кейс своего уровня.

import { AVATARS, BACKGROUNDS, FRAMES, NICK_GRADIENTS, type ShopItem } from "./catalog";

export type PromoCaseId = "simple" | "uncommon" | "rare" | "epic" | "platinum";
export type PromoItemKind = "frame" | "background" | "gradient" | "avatar";

export interface PromoPoolEntry {
  kind: PromoItemKind;
  id: string;
}

export interface PromoCaseTier {
  id: PromoCaseId;
  /** Название по умолчанию (если в YAML не указано иное). */
  name: string;
  /** Уровень 1..5: от простого к платиновому. */
  tier: number;
  /** CSS-фон превью кейса. */
  style: string;
  /** Подпись уровня. */
  label: string;
  /** Бонусные монеты сверх предмета. */
  bonusCoins: number;
  /** Компенсация монетами, если все предметы пула уже собраны. */
  fallbackCoins: number;
  pool: PromoPoolEntry[];
}

const paidFrames = FRAMES.filter((f) => f.price > 0);
const paidBackgrounds = BACKGROUNDS.filter((b) => b.price > 0);
const paidAvatars = AVATARS.filter((a) => a.price > 0);

export const PROMO_CASES: Record<PromoCaseId, PromoCaseTier> = {
  simple: {
    id: "simple",
    name: "Простой кейс",
    tier: 1,
    label: "Простой",
    style: "linear-gradient(135deg,#64748b,#334155 55%,#cbd5e1)",
    bonusCoins: 0,
    fallbackCoins: 200,
    pool: NICK_GRADIENTS.map((g) => ({ kind: "gradient" as const, id: g.id })),
  },
  uncommon: {
    id: "uncommon",
    name: "Необычный кейс",
    tier: 2,
    label: "Необычный",
    style: "linear-gradient(135deg,#16a34a,#065f46 55%,#86efac)",
    bonusCoins: 0,
    fallbackCoins: 400,
    pool: paidBackgrounds.map((b) => ({ kind: "background" as const, id: b.id })),
  },
  rare: {
    id: "rare",
    name: "Редкий кейс",
    tier: 3,
    label: "Редкий",
    style: "linear-gradient(135deg,#2563eb,#1e3a8a 55%,#93c5fd)",
    bonusCoins: 0,
    fallbackCoins: 600,
    pool: paidFrames.map((f) => ({ kind: "frame" as const, id: f.id })),
  },
  epic: {
    id: "epic",
    name: "Эпический кейс",
    tier: 4,
    label: "Эпический",
    style: "linear-gradient(135deg,#7c3aed,#4c1d95 55%,#f0abfc)",
    bonusCoins: 200,
    fallbackCoins: 900,
    pool: [
      ...paidFrames.map((f) => ({ kind: "frame" as const, id: f.id })),
      ...paidBackgrounds.map((b) => ({ kind: "background" as const, id: b.id })),
      ...paidAvatars.map((a) => ({ kind: "avatar" as const, id: a.id })),
    ],
  },
  platinum: {
    id: "platinum",
    name: "Платиновый кейс",
    tier: 5,
    label: "Платиновый",
    style: "linear-gradient(135deg,#e2e8f0,#94a3b8 40%,#fbbf24 75%,#fff7d6)",
    bonusCoins: 500,
    fallbackCoins: 1500,
    pool: [
      ...paidFrames.map((f) => ({ kind: "frame" as const, id: f.id })),
      ...paidBackgrounds.map((b) => ({ kind: "background" as const, id: b.id })),
      ...paidAvatars.map((a) => ({ kind: "avatar" as const, id: a.id })),
    ],
  },
};

export const PROMO_CASE_ORDER: PromoCaseId[] = ["simple", "uncommon", "rare", "epic", "platinum"];

export function isPromoCaseId(value: string): value is PromoCaseId {
  return (PROMO_CASE_ORDER as string[]).includes(value);
}

/** Найти предмет магазина по виду и id (для превью награды). */
export function findPromoItem(kind: PromoItemKind, id: string): ShopItem | undefined {
  const list =
    kind === "frame"
      ? FRAMES
      : kind === "background"
        ? BACKGROUNDS
        : kind === "avatar"
          ? AVATARS
          : NICK_GRADIENTS;
  return list.find((item) => item.id === id);
}

export interface PromoRedeemInfo {
  code: string;
  caseId: PromoCaseId;
  caseName: string;
  tier: number;
  description: string;
}
