// Навигация по разделам лаунчера и оверлеи (аккаунт, монеты).

export type Section =
  | "play"
  | "builds"
  | "friends"
  | "clan"
  | "events"
  | "profile"
  | "journal"
  | "settings";

export const nav = $state({
  section: "play" as Section,
  accountOpen: false,
  coinsOpen: false,
  /** Окно авторизации первого запуска (открывается, пока профиль не авторизован). */
  firstAuthOpen: false,
  /** Окно предложения Telegram-2FA (после первого входа). */
  telegramPromptOpen: false,
  /** Окно обращения «Написать разработчику». */
  devContactOpen: false,
  /** Скрытый админ-кабинет (вход по паролю + 2FA; открывается 7 кликами по версии). */
  adminOpen: false,
});

export function go(section: Section): void {
  nav.section = section;
  nav.accountOpen = false;
  nav.coinsOpen = false;
}

export function openAccount(): void {
  nav.coinsOpen = false;
  nav.accountOpen = true;
}

export function setCoinsOpen(open: boolean): void {
  if (open) nav.accountOpen = false;
  nav.coinsOpen = open;
}

export function closeOverlays(): void {
  nav.accountOpen = false;
  nav.coinsOpen = false;
}
