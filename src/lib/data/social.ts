// Ссылки FenixCraft: сайт, соцсети, разработчик.

export const SITE_URL = "https://fenixcraft.ru";

export interface SocialLink {
  id: string;
  label: string;
  url: string;
}

export const SOCIAL_LINKS: SocialLink[] = [
  { id: "twitch", label: "Twitch", url: "https://www.twitch.tv/bloodrayt" },
  { id: "telegram", label: "Telegram", url: "https://t.me/+DSzUqrt-hl1iYTcy" },
  { id: "vk", label: "ВКонтакте", url: "https://vk.ru/fenixcraft" },
  { id: "discord", label: "Discord", url: "https://discord.gg/uEUBTrYNUJ" },
];

/** «Написать разработчику» — ведёт в Telegram-чат проекта. */
export const DEVELOPER_URL = "https://t.me/+DSzUqrt-hl1iYTcy";

/** Реферальная ссылка для приглашения друзей (пока ведёт на главную сайта). */
export const REFERRAL_URL = "https://fenixcraft.ru/?ref=launcher";
