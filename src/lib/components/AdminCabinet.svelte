<script lang="ts">
  // Скрытый админ-кабинет FenixCraft: вход по паролю (+2FA, если включена) и
  // управление сервером через Rust-прокси panel_request (Bearer-токен).
  // Открытие: 7 кликов по номеру версии в нижней панели (StatusBar.svelte).
  // Полный CRUD кейсов/косметики — в веб-панели (fenixcraft.ru/api/launcher/panel/ui);
  // здесь — обзор, игроки, монеты, промокоды, кейсы/косметика (просмотр),
  // новости/объявления и обращения.
  import { onMount } from "svelte";
  import { nav } from "#lib/stores/nav.svelte.ts";
  import {
    admin,
    adminLogin,
    adminLogout,
    panelRequest,
    storedToken,
  } from "#lib/stores/admin.svelte.ts";
  import { journalInfo } from "#lib/stores/journal.svelte.ts";

  type Tab =
    | "overview"
    | "players"
    | "coins"
    | "promo"
    | "cases"
    | "cosmetics"
    | "news"
    | "events"
    | "feedback";

  const TAB_LABELS: Record<Tab, string> = {
    overview: "Обзор",
    players: "Игроки",
    coins: "Монеты",
    promo: "Промокоды",
    cases: "Кейсы",
    cosmetics: "Косметика",
    news: "Новости",
    events: "Ивенты",
    feedback: "Обращения",
  };

  // --- Состояние входа ---
  let password = $state("");
  let code = $state("");
  let booting = $state(true);

  // --- Состояние кабинета ---
  let tab = $state<Tab>("overview");
  let busy = $state(false);
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);

  interface Stats {
    players: number;
    coinsTotal: number;
    banned: number;
    online: number;
    newToday: number;
    dau: number;
    wau: number;
    mau: number;
    transactionsToday: number;
    coinsToday: number;
    feedbackOpen: number;
    versions: Array<{ version: string; count: number }>;
    generatedAt: number;
  }
  interface PlayerRow {
    ely_id: string;
    username: string;
    account: string;
    coins: number;
    banned: boolean;
    ban_reason: string;
    ban_expires: number;
    roles: string[];
    launcher_version: string;
    last_seen: number;
    launcher_id: string;
    last_ip: string;
  }
  interface OnlinePlayer {
    name: string;
    account: string;
    version: string;
    lastSeen: number;
  }
  interface Transaction {
    id: number;
    created: number;
    kind: string;
    amount: number;
    reason: string;
    actor: string;
    player_name?: string;
    ely_id?: string;
  }
  interface Promo {
    code: string;
    reward_kind: string;
    reward_amount: number;
    item_key: string;
    uses: number;
    max_uses: number;
    per_account: boolean;
    expires: number;
    active: boolean;
  }
  interface NewsItem {
    id: number;
    kind: string;
    title: string;
    text: string;
    updated: number;
    /** Имя файла баннера (пусто — стандартная картинка в ленте). */
    image: string;
  }
  interface Notice {
    id: number;
    scope: string;
    message: string;
    expires: number;
  }
  interface FeedbackItem {
    id: number;
    kind: string;
    text: string;
    created: number;
    done: boolean;
    reply: string;
    username: string;
    contact: string;
  }
  /** Ивент (ответ /admin/events; поля — колонки SQLite + imageUrl). */
  interface AdminEvent {
    id: number;
    title: string;
    subtitle: string;
    text: string;
    image: string;
    imageUrl: string;
    prize_coins: number;
    prize_item: string;
    prize_qty: number;
    active: boolean;
    participants: number;
  }
  /** Участник ивента (ответ /admin/events/{id}/participants). */
  interface EventParticipant {
    elyId: string;
    username: string;
    joined: boolean;
    granted: boolean;
    coinsGiven: boolean;
    itemGiven: boolean;
    created: number;
  }

  let stats = $state<Stats | null>(null);
  let online = $state<OnlinePlayer[]>([]);
  let players = $state<PlayerRow[]>([]);
  let playersTotal = $state(0);
  let playersQuery = $state("");
  let playersOffset = $state(0);
  let playerCard = $state<{ player: PlayerRow; transactions: Transaction[]; inventory: Array<{ itemKey: string; qty: number }> } | null>(null);
  let transactions = $state<Transaction[]>([]);
  let txQuery = $state("");
  let promos = $state<Promo[]>([]);
  let cases = $state<Array<{ id: string; title: string; desc: string; cost: number; prizes: Array<{ kind: string; amount: number; itemKey: string; label: string; weight: number }> }>>([]);
  let cosmetics = $state<Array<{ id: string; itemKey: string; kind: string; title: string; price: number; rarity: string; imageUrl: string; owned: boolean }>>([]);
  let news = $state<NewsItem[]>([]);
  let notices = $state<Notice[]>([]);
  let feedback = $state<FeedbackItem[]>([]);
  let fbFilter = $state<"" | "?done=0" | "?done=1">("");

  // Формы действий
  let cardDelta = $state("");
  let cardReason = $state("");
  let cardBanReason = $state("");
  let cardBanHours = $state("24");
  let cardGiftKind = $state<"coins" | "item">("coins");
  let cardGiftAmount = $state("100");
  let cardGiftKey = $state("");
  let cardGiftQty = $state("1");
  let cardRoles = $state<string[]>([]);
  const ROLE_OPTIONS = ["helper", "builder", "modder", "tester", "creator", "admin"];

  let promoCode = $state("");
  let promoKind = $state<"coins" | "item">("coins");
  let promoAmount = $state("100");
  let promoItem = $state("");
  let promoMax = $state("0");
  let promoHours = $state("0");
  let promoPer = $state(true);

  let newsKind = $state("launcher");
  let newsTitle = $state("");
  let newsText = $state("");
  /** Выбранный баннер для новой новости (загружается после публикации). */
  let newsBannerFile = $state<File | null>(null);
  let noticeScope = $state("all");
  let noticeMessage = $state("");
  let noticeHours = $state("24");

  // --- Ивенты ---
  let adminEvents = $state<AdminEvent[]>([]);
  let evEditId = $state<number | null>(null);
  let evTitle = $state("");
  let evSubtitle = $state("");
  let evText = $state("");
  let evCoins = $state("0");
  let evItem = $state("");
  let evQty = $state("1");
  let evActive = $state(true);
  /** Раскрытый список участников (id ивента) или null. */
  let evOpen = $state<number | null>(null);
  let evParticipants = $state<Record<number, EventParticipant[]>>({});

  let replyText = $state<Record<number, string>>({});
  let show2fa = $state(false);
  let twoFaPassword = $state("");
  let twoFaCode = $state("");

  function fmtTime(ts: number): string {
    if (!ts) return "—";
    return new Date(ts * 1000).toLocaleString("ru-RU", {
      day: "2-digit", month: "2-digit", year: "2-digit", hour: "2-digit", minute: "2-digit",
    });
  }

  function close(): void {
    nav.adminOpen = false;
    password = "";
    code = "";
  }

  function onKeyDown(event: KeyboardEvent): void {
    if (event.key === "Escape" && admin.loggedIn) close();
  }

  // --- Загрузка вкладок ---

  async function run<T>(fn: () => Promise<T>): Promise<T | null> {
    busy = true;
    error = null;
    notice = null;
    try {
      return await fn();
    } catch (err) {
      error = err instanceof Error ? err.message : String((err as { detail?: string })?.detail ?? err);
      return null;
    } finally {
      busy = false;
    }
  }

  async function loadTab(): Promise<void> {
    await run(async () => {
      switch (tab) {
        case "overview": {
          const [s, o] = await Promise.all([
            panelRequest<Stats>("GET", "/panel/stats"),
            panelRequest<{ players: OnlinePlayer[] }>("GET", "/admin/online").catch(() => ({ players: [] })),
          ]);
          stats = s;
          online = o.players ?? [];
          break;
        }
        case "players": {
          const data = await panelRequest<{ players: PlayerRow[]; total: number }>(
            "GET",
            `/panel/players?q=${encodeURIComponent(playersQuery)}&limit=50&offset=${playersOffset}`,
          );
          players = data.players ?? [];
          playersTotal = data.total ?? 0;
          break;
        }
        case "coins": {
          const data = await panelRequest<{ transactions: Transaction[] }>(
            "GET",
            `/panel/transactions?q=${encodeURIComponent(txQuery)}&limit=100`,
          );
          transactions = data.transactions ?? [];
          break;
        }
        case "promo": {
          const data = await panelRequest<{ promos: Promo[] }>("GET", "/panel/promo");
          promos = data.promos ?? [];
          break;
        }
        case "cases": {
          const data = await panelRequest<{ cases: typeof cases }>("GET", "/panel/cases");
          cases = data.cases ?? [];
          break;
        }
        case "cosmetics": {
          const data = await panelRequest<{ items: typeof cosmetics }>("GET", "/panel/cosmetics");
          cosmetics = data.items ?? [];
          break;
        }
        case "news": {
          const [n, t] = await Promise.all([
            panelRequest<{ news: NewsItem[] }>("GET", "/admin/news"),
            panelRequest<{ notices: Notice[] }>("GET", "/admin/notices"),
          ]);
          news = n.news ?? [];
          notices = t.notices ?? [];
          break;
        }
        case "events": {
          const data = await panelRequest<{ events: AdminEvent[] }>("GET", "/admin/events");
          adminEvents = data.events ?? [];
          break;
        }
        case "feedback": {
          const data = await panelRequest<{ feedback: FeedbackItem[] }>("GET", `/panel/feedback${fbFilter}`);
          feedback = data.feedback ?? [];
          break;
        }
      }
      return true;
    });
  }

  function switchTab(next: Tab): void {
    tab = next;
    void loadTab();
  }

  // --- Действия над игроком ---

  async function openPlayer(elyId: string): Promise<void> {
    const data = await run(() =>
      panelRequest<typeof playerCard & { promos: unknown[] }>("GET", `/panel/players/${encodeURIComponent(elyId)}`),
    );
    if (!data) return;
    playerCard = data;
    cardRoles = [...(data.player.roles ?? [])];
    cardDelta = "";
    cardReason = "";
    cardBanReason = data.player.ban_reason ?? "";
  }

  async function applyBalance(): Promise<void> {
    const card = playerCard;
    if (!card) return;
    const delta = Number.parseInt(cardDelta, 10);
    if (!delta || cardReason.trim().length < 3) {
      error = "Укажите число и причину (от 3 символов).";
      return;
    }
    const result = await run(() =>
      panelRequest<{ coins: number }>("POST", `/panel/players/${encodeURIComponent(card.player.ely_id)}/balance`, {
        delta,
        reason: cardReason.trim(),
      }),
    );
    if (result) {
      notice = `Баланс обновлён: ${result.coins} FT`;
      void openPlayer(card.player.ely_id);
    }
  }

  async function applyBan(banned: boolean): Promise<void> {
    const card = playerCard;
    if (!card) return;
    const hours = Number.parseInt(cardBanHours, 10) || 0;
    const result = await run(() =>
      panelRequest<unknown>("POST", `/panel/players/${encodeURIComponent(card.player.ely_id)}/ban`, {
        banned,
        reason: cardBanReason.trim(),
        hours,
      }),
    );
    if (result !== null) {
      notice = banned ? "Игрок заблокирован." : "Игрок разблокирован.";
      void openPlayer(card.player.ely_id);
    }
  }

  async function applyGift(): Promise<void> {
    const card = playerCard;
    if (!card) return;
    const body =
      cardGiftKind === "coins"
        ? { kind: "coins", amount: Number.parseInt(cardGiftAmount, 10) || 0, message: cardReason.trim() }
        : {
            kind: "item",
            itemKey: cardGiftKey.trim(),
            qty: Number.parseInt(cardGiftQty, 10) || 1,
            message: cardReason.trim(),
          };
    const result = await run(() =>
      panelRequest<unknown>("POST", `/panel/players/${encodeURIComponent(card.player.ely_id)}/gift`, body),
    );
    if (result !== null) {
      notice = "Подарок отправлен.";
      void openPlayer(card.player.ely_id);
    }
  }

  async function applyRoles(): Promise<void> {
    const card = playerCard;
    if (!card) return;
    const result = await run(() =>
      panelRequest<unknown>("POST", "/panel/roles", {
        name: card.player.username,
        roles: cardRoles,
      }),
    );
    if (result !== null) notice = "Роли сохранены.";
  }

  // --- Промокоды ---

  async function createPromo(): Promise<void> {
    const result = await run(() =>
      panelRequest<unknown>("POST", "/panel/promo", {
        code: promoCode.trim(),
        rewardKind: promoKind,
        rewardAmount: Number.parseInt(promoAmount, 10) || 0,
        itemKey: promoItem.trim(),
        maxUses: Number.parseInt(promoMax, 10) || 0,
        perAccount: promoPer,
        expiresHours: Number.parseInt(promoHours, 10) || 0,
        active: true,
      }),
    );
    if (result !== null) {
      notice = `Промокод ${promoCode.trim().toUpperCase()} создан.`;
      promoCode = "";
      void loadTab();
    }
  }

  async function deletePromo(code: string): Promise<void> {
    const result = await run(() => panelRequest<unknown>("DELETE", `/panel/promo/${encodeURIComponent(code)}`));
    if (result !== null) void loadTab();
  }

  // --- Новости и объявления ---

  /** Файл картинки → base64 → POST по адресу; true при успехе. */
  async function postImageFile(url: string, file: File): Promise<boolean> {
    if (file.size > 4_000_000) {
      error = "Картинка больше 4 МБ — уменьшите файл.";
      return false;
    }
    const result = await run(async () => {
      const data = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result));
        reader.onerror = () => reject(new Error("Не удалось прочитать файл."));
        reader.readAsDataURL(file);
      });
      return panelRequest<unknown>("POST", url, { data });
    });
    return result !== null;
  }

  /** Баннер новости: файл → base64 → бэкенд. */
  async function uploadNewsBanner(id: number, file: File): Promise<void> {
    if (await postImageFile(`/admin/news/${id}/image`, file)) {
      notice = "Баннер загружен.";
      void loadTab();
    }
  }

  async function createNews(): Promise<void> {
    const result = await run(() =>
      panelRequest<{ id?: number }>("POST", "/admin/news", {
        id: null,
        kind: newsKind.trim() || "launcher",
        title: newsTitle.trim(),
        text: newsText,
      }),
    );
    if (result !== null) {
      // Баннер прикрепляется к уже созданной новости (нужен её id).
      if (result.id && newsBannerFile) {
        await uploadNewsBanner(result.id, newsBannerFile);
      }
      notice = "Новость опубликована.";
      newsTitle = "";
      newsText = "";
      newsBannerFile = null;
      void loadTab();
    }
  }

  async function deleteNews(id: number): Promise<void> {
    const result = await run(() => panelRequest<unknown>("DELETE", `/admin/news/${id}`));
    if (result !== null) void loadTab();
  }

  async function createNotice(): Promise<void> {
    const result = await run(() =>
      panelRequest<unknown>("POST", "/admin/notices", {
        scope: noticeScope,
        message: noticeMessage.trim(),
        hours: Number.parseInt(noticeHours, 10) || 0,
      }),
    );
    if (result !== null) {
      notice = "Объявление опубликовано.";
      noticeMessage = "";
      void loadTab();
    }
  }

  async function deleteNotice(id: number): Promise<void> {
    const result = await run(() => panelRequest<unknown>("DELETE", `/admin/notices/${id}`));
    if (result !== null) void loadTab();
  }

  // --- Ивенты ---

  function resetEventForm(): void {
    evEditId = null;
    evTitle = "";
    evSubtitle = "";
    evText = "";
    evCoins = "0";
    evItem = "";
    evQty = "1";
    evActive = true;
  }

  function editEvent(event: AdminEvent): void {
    evEditId = event.id;
    evTitle = event.title;
    evSubtitle = event.subtitle;
    evText = event.text;
    evCoins = String(event.prize_coins);
    evItem = event.prize_item;
    evQty = String(event.prize_qty);
    evActive = event.active;
  }

  /** Создать или обновить ивент (id в теле переключает режим). */
  async function saveEvent(): Promise<void> {
    const result = await run(() =>
      panelRequest<{ id: number }>("POST", "/admin/events", {
        id: evEditId,
        title: evTitle.trim(),
        subtitle: evSubtitle.trim(),
        text: evText,
        prizeCoins: Number.parseInt(evCoins, 10) || 0,
        prizeItem: evItem.trim(),
        prizeQty: Number.parseInt(evQty, 10) || 0,
        active: evActive,
      }),
    );
    if (result) {
      notice = evEditId !== null
        ? "Ивент обновлён."
        : `Ивент создан (id ${result.id}). Загрузите картинку кнопкой «Картинка».`;
      resetEventForm();
      void loadTab();
    }
  }

  async function deleteEvent(id: number): Promise<void> {
    const result = await run(() => panelRequest<unknown>("DELETE", `/admin/events/${id}`));
    if (result !== null) {
      notice = "Ивент удалён.";
      if (evEditId === id) resetEventForm();
      void loadTab();
    }
  }

  /** Загрузить картинку ивента (файл → base64 → бэкенд). */
  async function uploadEventImage(id: number, file: File): Promise<void> {
    if (await postImageFile(`/admin/events/${id}/image`, file)) {
      notice = "Картинка загружена.";
      void loadTab();
    }
  }

  async function loadParticipants(id: number): Promise<void> {
    const result = await run(() =>
      panelRequest<{ participants: EventParticipant[] }>("GET", `/admin/events/${id}/participants`),
    );
    if (result) evParticipants[id] = result.participants ?? [];
  }

  async function toggleParticipants(id: number): Promise<void> {
    if (evOpen === id) {
      evOpen = null;
      return;
    }
    await loadParticipants(id);
    evOpen = id;
  }

  /** Выдать приз участнику: монеты сразу, предмет — в очередь моста на VDS. */
  async function grantPrize(eventId: number, elyId: string): Promise<void> {
    const result = await run(() =>
      panelRequest<{ coins: number; itemQueued: boolean }>("POST", `/admin/events/${eventId}/prize`, {
        elyId,
      }),
    );
    if (result) {
      notice = result.itemQueued
        ? `Приз выдан: ${result.coins} монет, предмет — в очереди моста (доставим, когда игрок зайдёт на сервер).`
        : `Приз выдан: ${result.coins} монет.`;
      void loadParticipants(eventId);
    }
  }

  // --- Обращения ---

  async function updateFeedback(id: number, body: { done?: boolean; reply?: string }): Promise<void> {
    const result = await run(() => panelRequest<unknown>("POST", `/panel/feedback/${id}`, body));
    if (result !== null) void loadTab();
  }

  // --- 2FA ---

  async function disable2fa(): Promise<void> {
    const result = await run(() =>
      panelRequest<{ enabled: boolean }>("POST", "/panel/2fa/disable", {
        password: twoFaPassword,
        code: twoFaCode,
      }),
    );
    if (result) {
      admin.twoFaEnabled = false;
      show2fa = false;
      notice = "2FA выключена.";
    }
  }

  onMount(() => {
    void (async () => {
      // Есть сохранённый токен — пробуем войти автоматически.
      if (storedToken()) {
        const ok = await run(async () => {
          const status = await panelRequest<{ enabled: boolean }>("GET", "/panel/2fa/status");
          admin.twoFaEnabled = status.enabled;
          admin.loggedIn = true;
          return true;
        });
        if (!ok) adminLogout();
      }
      booting = false;
      if (admin.loggedIn) void loadTab();
    })();
  });
</script>

<svelte:window onkeydown={onKeyDown} />

<div
  class="fixed inset-0 z-[90] flex items-center justify-center bg-coal-950/95 p-4 backdrop-blur-md"
  role="dialog"
  aria-modal="true"
  aria-label="Админ-кабинет FenixCraft"
>
  {#if !admin.loggedIn}
    <!-- ===== Экран входа ===== -->
    <div class="w-full max-w-sm rounded-2xl border border-white/10 bg-coal-900 p-8 text-center shadow-2xl">
      <div class="text-3xl" aria-hidden="true">🔐</div>
      <h1 class="mt-2 text-lg font-extrabold text-white">Админ-кабинет</h1>
      <p class="mt-1 text-xs text-sand-500">FenixCraft — только для разработчика и команды</p>
      {#if booting}
        <p class="mt-6 text-xs text-sand-400">Проверяю сохранённую сессию…</p>
      {:else}
        <form
          class="mt-5 flex flex-col gap-2.5"
          onsubmit={(event) => {
            event.preventDefault();
            void adminLogin(password, code);
          }}
        >
          <input
            type="password"
            bind:value={password}
            placeholder="Пароль"
            class="rounded-xl border border-white/10 bg-coal-800 px-4 py-2.5 text-center text-sm text-sand-50 outline-none focus:border-ember-500"
            autocomplete="off"
          />
          {#if admin.needCode}
            <input
              type="text"
              bind:value={code}
              inputmode="numeric"
              maxlength="6"
              placeholder="Код из приложения-аутентификатора"
              class="rounded-xl border border-white/10 bg-coal-800 px-4 py-2.5 text-center text-sm text-sand-50 outline-none focus:border-ember-500"
              autocomplete="off"
            />
          {/if}
          {#if admin.error}
            <p class="text-xs font-medium text-offline" role="alert">{admin.error}</p>
          {/if}
          <button
            type="submit"
            disabled={admin.loggingIn || !password}
            class="ember-glow mt-1 rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-2.5 text-sm font-bold text-white transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-50"
          >
            {admin.loggingIn ? "Вхожу…" : "Войти"}
          </button>
        </form>
        <button
          type="button"
          onclick={close}
          class="mt-3 text-xs text-sand-500 hover:text-sand-300"
        >
          Закрыть
        </button>
      {/if}
    </div>
  {:else}
    <!-- ===== Кабинет ===== -->
    <div class="glass flex h-full max-h-[92vh] w-full max-w-6xl flex-col overflow-hidden rounded-2xl shadow-2xl">
      <!-- Шапка -->
      <div class="flex items-center gap-3 border-b border-white/10 px-5 py-3">
        <span class="text-lg" aria-hidden="true">🔥</span>
        <h1 class="text-sm font-extrabold text-white">FenixCraft · админ-кабинет</h1>
        <span class="rounded-full border border-white/10 bg-coal-800 px-2 py-0.5 text-[10px] text-sand-400">
          {admin.twoFaEnabled ? "2FA включена" : "2FA выключена"}
        </span>
        <div class="flex-1"></div>
        <button
          type="button"
          onclick={() => void loadTab()}
          class="rounded-lg bg-coal-800 px-3 py-1.5 text-xs font-semibold text-sand-300 hover:text-sand-50"
        >
          ↻ Обновить
        </button>
        <button
          type="button"
          onclick={() => (show2fa = !show2fa)}
          class="rounded-lg bg-coal-800 px-3 py-1.5 text-xs font-semibold text-sand-300 hover:text-sand-50"
        >
          2FA
        </button>
        <button
          type="button"
          onclick={() => {
            adminLogout();
            journalInfo("admin", "Сессия админ-кабинета завершена");
          }}
          class="rounded-lg bg-coal-800 px-3 py-1.5 text-xs font-semibold text-sand-300 hover:text-offline"
        >
          Выйти
        </button>
        <button
          type="button"
          onclick={close}
          class="grid h-7 w-7 place-items-center rounded-full bg-coal-800 text-sand-300 hover:text-sand-50"
          aria-label="Закрыть"
        >
          <svg class="h-3.5 w-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
            <path d="M4 4l8 8M12 4l-8 8" stroke-linecap="round" />
          </svg>
        </button>
      </div>

      <!-- Вкладки -->
      <div class="flex gap-1 overflow-x-auto border-b border-white/10 px-3 py-2">
        {#each Object.keys(TAB_LABELS) as key (key)}
          <button
            type="button"
            onclick={() => switchTab(key as Tab)}
            class="shrink-0 rounded-lg px-3 py-1.5 text-xs font-semibold transition-colors {tab === key
              ? 'bg-ember-500/20 text-ember-300 ring-1 ring-ember-400/40'
              : 'text-sand-400 hover:bg-white/5 hover:text-sand-100'}"
          >
            {TAB_LABELS[key as Tab]}
          </button>
        {/each}
      </div>

      <!-- Уведомления -->
      <div class="px-5">
        {#if error}
          <p class="mt-2 rounded-lg border border-offline/30 bg-offline/10 px-3 py-1.5 text-xs text-offline" role="alert">
            {error}
          </p>
        {/if}
        {#if notice}
          <p class="mt-2 rounded-lg border border-online/30 bg-online/10 px-3 py-1.5 text-xs text-online" role="status">
            {notice}
          </p>
        {/if}
      </div>

      <!-- Контент -->
      <div class="thin-scroll min-h-0 flex-1 overflow-y-auto px-5 py-4">
        {#if busy && !stats && tab === "overview"}
          <p class="text-xs text-sand-500">Загрузка…</p>
        {:else}
          {#if tab === "overview" && stats}
            <div class="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-5">
              {#each [
                ["Игроков", stats.players],
                ["Онлайн", stats.online],
                ["Новых сегодня", stats.newToday],
                ["Забанено", stats.banned],
                ["DAU/WAU/MAU", `${stats.dau}/${stats.wau}/${stats.mau}`],
                ["Монет у игроков", stats.coinsTotal],
                ["Транзакций сегодня", stats.transactionsToday],
                ["Начислено сегодня", stats.coinsToday],
                ["Обращений открыто", stats.feedbackOpen],
                ["Версий", stats.versions.length],
              ] as [label, value]}
                <div class="rounded-xl border border-white/10 bg-coal-800/70 px-3 py-2.5">
                  <div class="text-lg font-extrabold text-sand-50 tabular-nums">{value}</div>
                  <div class="text-[10px] text-sand-500">{label}</div>
                </div>
              {/each}
            </div>
            <h3 class="mt-4 mb-2 text-xs font-bold text-sand-100">Онлайн (10 минут)</h3>
            <div class="rounded-xl border border-white/10">
              {#each online as p (p.name + p.lastSeen)}
                <div class="flex items-center gap-3 border-b border-white/5 px-3 py-1.5 text-xs last:border-0">
                  <b class="text-sand-50">{p.name}</b>
                  <span class="text-sand-500">{p.account === "offline" ? "пиратка" : "Ely.by"}</span>
                  <span class="text-sand-500">{p.version || "—"}</span>
                  <div class="flex-1"></div>
                  <span class="text-sand-500">{fmtTime(p.lastSeen)}</span>
                </div>
              {:else}
                <p class="px-3 py-2 text-xs text-sand-500">Никого нет</p>
              {/each}
            </div>
          {/if}

          {#if tab === "players"}
            <form
              class="mb-3 flex gap-2"
              onsubmit={(event) => {
                event.preventDefault();
                playersOffset = 0;
                void loadTab();
              }}
            >
              <input
                bind:value={playersQuery}
                placeholder="Поиск по нику или ely_id…"
                class="flex-1 rounded-lg border border-white/10 bg-coal-800 px-3 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500"
              />
              <button type="submit" class="rounded-lg bg-coal-700 px-3 py-1.5 text-xs font-semibold text-sand-100">
                Найти
              </button>
              <span class="self-center text-[11px] text-sand-500">Всего: {playersTotal}</span>
            </form>
            <div class="rounded-xl border border-white/10">
              {#each players as p (p.ely_id)}
                <button
                  type="button"
                  onclick={() => void openPlayer(p.ely_id)}
                  class="flex w-full items-center gap-3 border-b border-white/5 px-3 py-2 text-left text-xs last:border-0 hover:bg-white/5"
                >
                  <b class="text-sand-50">{p.username || "?"}</b>
                  {#if p.banned}<span class="rounded bg-red-500/20 px-1.5 py-0.5 text-[10px] text-red-300">бан</span>{/if}
                  <span class="text-sand-500">{p.account === "offline" ? "пиратка" : "Ely.by"}</span>
                  <span class="text-amber-300">{p.coins} FT</span>
                  {#if p.roles.length}<span class="text-ember-300">{p.roles.join(", ")}</span>{/if}
                  <div class="flex-1"></div>
                  <span class="text-sand-500">{fmtTime(p.last_seen)}</span>
                </button>
              {:else}
                <p class="px-3 py-2 text-xs text-sand-500">Никого не нашлось</p>
              {/each}
            </div>
            {#if playersTotal > 50}
              <div class="mt-2 flex gap-2">
                <button
                  type="button"
                  disabled={playersOffset === 0}
                  onclick={() => {
                    playersOffset = Math.max(0, playersOffset - 50);
                    void loadTab();
                  }}
                  class="rounded-lg bg-coal-800 px-3 py-1 text-xs text-sand-300 disabled:opacity-40"
                >←</button>
                <button
                  type="button"
                  disabled={playersOffset + 50 >= playersTotal}
                  onclick={() => {
                    playersOffset += 50;
                    void loadTab();
                  }}
                  class="rounded-lg bg-coal-800 px-3 py-1 text-xs text-sand-300 disabled:opacity-40"
                >→</button>
              </div>
            {/if}
          {/if}

          {#if tab === "coins"}
            <form
              class="mb-3 flex gap-2"
              onsubmit={(event) => {
                event.preventDefault();
                void loadTab();
              }}
            >
              <input
                bind:value={txQuery}
                placeholder="Поиск по нику или причине…"
                class="flex-1 rounded-lg border border-white/10 bg-coal-800 px-3 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500"
              />
              <button type="submit" class="rounded-lg bg-coal-700 px-3 py-1.5 text-xs font-semibold text-sand-100">Найти</button>
            </form>
            <div class="rounded-xl border border-white/10">
              {#each transactions as t (t.id)}
                <div class="flex items-center gap-3 border-b border-white/5 px-3 py-1.5 text-xs last:border-0">
                  <span class="text-sand-500">{fmtTime(t.created)}</span>
                  <b class="text-sand-50">{t.player_name || t.ely_id || "—"}</b>
                  <span class="text-sand-400">{t.kind}</span>
                  <span class={t.amount >= 0 ? "text-online" : "text-offline"}>
                    {t.amount > 0 ? "+" : ""}{t.amount}
                  </span>
                  <span class="flex-1 truncate text-sand-500">{t.reason}</span>
                  <span class="text-sand-500">{t.actor || "—"}</span>
                </div>
              {:else}
                <p class="px-3 py-2 text-xs text-sand-500">Транзакций нет</p>
              {/each}
            </div>
          {/if}

          {#if tab === "promo"}
            <form
              class="mb-3 grid grid-cols-2 gap-2 rounded-xl border border-white/10 bg-coal-800/50 p-3 sm:grid-cols-4"
              onsubmit={(event) => {
                event.preventDefault();
                void createPromo();
              }}
            >
              <input bind:value={promoCode} placeholder="КОД" required
                class="rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 uppercase outline-none focus:border-ember-500" />
              <select bind:value={promoKind} class="rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-100">
                <option value="coins">монеты</option>
                <option value="item">предмет</option>
              </select>
              {#if promoKind === "coins"}
                <input bind:value={promoAmount} type="number" min="0" placeholder="Монет"
                  class="rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
              {:else}
                <input bind:value={promoItem} placeholder="avatar:id"
                  class="rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
              {/if}
              <input bind:value={promoMax} type="number" min="0" title="Макс. использований (0 = ∞)"
                class="rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
              <input bind:value={promoHours} type="number" min="0" title="Срок, часов (0 = ∞)"
                class="rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
              <label class="flex items-center gap-1.5 text-[11px] text-sand-400">
                <input type="checkbox" bind:checked={promoPer} /> 1 раз на аккаунт
              </label>
              <button type="submit" class="rounded-lg bg-gradient-to-b from-ember-400 to-ember-500 px-3 py-1.5 text-xs font-bold text-white">
                Создать
              </button>
            </form>
            <div class="rounded-xl border border-white/10">
              {#each promos as p (p.code)}
                <div class="flex items-center gap-3 border-b border-white/5 px-3 py-2 text-xs last:border-0">
                  <b class="font-mono text-sand-50">{p.code}</b>
                  <span class="text-sand-300">
                    {p.reward_kind === "coins" ? `${p.reward_amount} FT` : p.item_key}
                  </span>
                  <span class="text-sand-500">{p.uses}{p.max_uses ? "/" + p.max_uses : ""}</span>
                  <span class="text-sand-500">{p.expires ? "до " + fmtTime(p.expires) : "бессрочно"}</span>
                  {#if !p.active}<span class="text-sand-500">выключен</span>{/if}
                  <div class="flex-1"></div>
                  <button
                    type="button"
                    onclick={() => void deletePromo(p.code)}
                    class="rounded bg-red-500/15 px-2 py-1 text-[10px] text-red-300 hover:bg-red-500/25"
                  >
                    Удалить
                  </button>
                </div>
              {:else}
                <p class="px-3 py-2 text-xs text-sand-500">Промокодов нет</p>
              {/each}
            </div>
          {/if}

          {#if tab === "cases"}
            <p class="mb-2 text-[11px] text-sand-500">
              Просмотр серверных кейсов. Создание и редактирование — в веб-панели (fenixcraft.ru → /api/launcher/panel/ui).
            </p>
            {#each cases as c (c.id)}
              <div class="mb-2 rounded-xl border border-white/10 bg-coal-800/50 p-3">
                <div class="flex items-center gap-2 text-xs">
                  <b class="text-sand-50">{c.title}</b>
                  <span class="font-mono text-sand-500">{c.id}</span>
                  <span class="text-amber-300">{c.cost} FT</span>
                </div>
                {#if c.desc}<p class="mt-1 text-[11px] text-sand-400">{c.desc}</p>{/if}
                <div class="mt-2 flex flex-wrap gap-1.5">
                  {#each c.prizes as prize, i}
                    <span class="rounded-lg bg-coal-700 px-2 py-1 text-[10px] text-sand-200">
                      {prize.label || (prize.kind === "coins" ? `${prize.amount} FT` : prize.itemKey)} · вес {prize.weight}
                    </span>
                  {/each}
                </div>
              </div>
            {:else}
              <p class="text-xs text-sand-500">Кейсов нет</p>
            {/each}
          {/if}

          {#if tab === "cosmetics"}
            <p class="mb-2 text-[11px] text-sand-500">
              Каталог косметики сервера. Загрузка картинок и CRUD — в веб-панели.
            </p>
            <div class="grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-6">
              {#each cosmetics as item (item.itemKey)}
                <div class="rounded-xl border border-white/10 bg-coal-800/50 p-2 text-center">
                  {#if item.imageUrl}
                    <img src={item.imageUrl} alt={item.title} loading="lazy" class="mx-auto h-16 w-16 rounded-lg object-cover" />
                  {:else}
                    <div class="mx-auto grid h-16 w-16 place-items-center rounded-lg bg-coal-700 text-xl">🖼</div>
                  {/if}
                  <div class="mt-1 truncate text-[11px] font-semibold text-sand-100">{item.title}</div>
                  <div class="text-[10px] text-sand-500">{item.kind} · {item.rarity}</div>
                  <div class="text-[10px] text-amber-300">{item.price} FT</div>
                </div>
              {:else}
                <p class="col-span-full text-xs text-sand-500">Каталог пуст</p>
              {/each}
            </div>
          {/if}

          {#if tab === "news"}
            <form
              class="mb-3 grid gap-2 rounded-xl border border-white/10 bg-coal-800/50 p-3"
              onsubmit={(event) => {
                event.preventDefault();
                void createNews();
              }}
            >
              <div class="flex gap-2">
                <input bind:value={newsKind} placeholder="тип" class="w-28 rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                <input bind:value={newsTitle} placeholder="Заголовок" required maxlength="120"
                  class="flex-1 rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                <button type="submit" class="rounded-lg bg-gradient-to-b from-ember-400 to-ember-500 px-3 py-1.5 text-xs font-bold text-white">
                  Опубликовать
                </button>
              </div>
              <textarea bind:value={newsText} rows="3" required maxlength="4000" placeholder="Текст новости"
                class="rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500"></textarea>
              <label class="cursor-pointer rounded-lg border border-dashed border-white/15 px-2.5 py-1.5 text-[11px] text-sand-300 hover:border-ember-500">
                {newsBannerFile ? `Баннер: ${newsBannerFile.name}` : "Баннер-картинка (необязательно)"}
                <input
                  type="file"
                  accept="image/*"
                  class="hidden"
                  onchange={(event) => {
                    newsBannerFile = (event.currentTarget as HTMLInputElement).files?.[0] ?? null;
                  }}
                />
              </label>
            </form>
            <div class="mb-4 space-y-2">
              {#each news as n (n.id)}
                <div class="rounded-xl border border-white/10 p-3">
                  <div class="flex items-center gap-2 text-xs">
                    <span class="rounded bg-ember-500/20 px-1.5 py-0.5 text-[10px] text-ember-300">{n.kind}</span>
                    {#if n.image}
                      <span class="rounded bg-coal-700 px-1.5 py-0.5 text-[10px] text-sand-300">баннер</span>
                    {/if}
                    <b class="text-sand-50">{n.title}</b>
                    <span class="text-sand-500">{fmtTime(n.updated)}</span>
                    <div class="flex-1"></div>
                    <label class="cursor-pointer rounded bg-coal-700 px-2 py-1 text-[10px] text-sand-200 hover:bg-coal-600">
                      Баннер
                      <input
                        type="file"
                        accept="image/*"
                        class="hidden"
                        onchange={(event) => {
                          const file = (event.currentTarget as HTMLInputElement).files?.[0];
                          if (file) void uploadNewsBanner(n.id, file);
                        }}
                      />
                    </label>
                    <button
                      type="button"
                      onclick={() => void deleteNews(n.id)}
                      class="rounded bg-red-500/15 px-2 py-1 text-[10px] text-red-300 hover:bg-red-500/25"
                    >✕</button>
                  </div>
                  <p class="mt-1 text-[11px] whitespace-pre-wrap text-sand-400">{n.text}</p>
                </div>
              {:else}
                <p class="text-xs text-sand-500">Новостей нет</p>
              {/each}
            </div>
            <h3 class="mb-2 text-xs font-bold text-sand-100">Объявления в лаунчере</h3>
            <form
              class="mb-2 flex gap-2"
              onsubmit={(event) => {
                event.preventDefault();
                void createNotice();
              }}
            >
              <select bind:value={noticeScope} class="rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-100">
                <option value="all">всем</option>
                <option value="banned">забаненным</option>
              </select>
              <input bind:value={noticeMessage} placeholder="Текст объявления" required maxlength="500"
                class="flex-1 rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
              <input bind:value={noticeHours} type="number" min="0" title="Часов"
                class="w-16 rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
              <button type="submit" class="rounded-lg bg-coal-700 px-3 py-1.5 text-xs font-semibold text-sand-100">Публиковать</button>
            </form>
            <div class="rounded-xl border border-white/10">
              {#each notices as n (n.id)}
                <div class="flex items-center gap-3 border-b border-white/5 px-3 py-1.5 text-xs last:border-0">
                  <span class="rounded bg-coal-700 px-1.5 py-0.5 text-[10px] text-sand-300">{n.scope}</span>
                  <span class="flex-1 text-sand-200">{n.message}</span>
                  <span class="text-sand-500">{n.expires ? "до " + fmtTime(n.expires) : "бессрочно"}</span>
                  <button
                    type="button"
                    onclick={() => void deleteNotice(n.id)}
                    class="rounded bg-red-500/15 px-2 py-1 text-[10px] text-red-300 hover:bg-red-500/25"
                  >✕</button>
                </div>
              {:else}
                <p class="px-3 py-2 text-xs text-sand-500">Объявлений нет</p>
              {/each}
            </div>
          {/if}

          {#if tab === "events"}
            <!-- Создание/редактирование ивента -->
            <form
              class="mb-3 grid gap-2 rounded-xl border border-white/10 bg-coal-800/50 p-3"
              onsubmit={(event) => {
                event.preventDefault();
                void saveEvent();
              }}
            >
              <div class="flex gap-2">
                <input bind:value={evTitle} placeholder="Название ивента" required maxlength="120"
                  class="flex-1 rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                <input bind:value={evSubtitle} placeholder="Бейдж (напр. «Зимний ивент»)" maxlength="200"
                  class="w-48 rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
              </div>
              <textarea bind:value={evText} rows="3" maxlength="4000" placeholder="Описание ивента: что делать, когда финиш, как получить приз"
                class="rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500"></textarea>
              <div class="flex flex-wrap items-center gap-2 text-xs text-sand-300">
                <label class="flex items-center gap-1.5">Монеты
                  <input bind:value={evCoins} type="number" min="0" max="10000000"
                    class="w-24 rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                </label>
                <label class="flex items-center gap-1.5">Предмет
                  <input bind:value={evItem} placeholder="minecraft:diamond" maxlength="64"
                    class="w-44 rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                </label>
                <label class="flex items-center gap-1.5">Кол-во
                  <input bind:value={evQty} type="number" min="0" max="64"
                    class="w-16 rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                </label>
                <label class="flex items-center gap-1.5">
                  <input type="checkbox" bind:checked={evActive} /> Активный
                </label>
                <div class="flex-1"></div>
                {#if evEditId !== null}
                  <button type="button" onclick={resetEventForm}
                    class="rounded-lg bg-coal-700 px-3 py-1.5 text-xs font-semibold text-sand-100">Отмена</button>
                {/if}
                <button type="submit" class="rounded-lg bg-gradient-to-b from-ember-400 to-ember-500 px-3 py-1.5 text-xs font-bold text-white">
                  {evEditId !== null ? "Сохранить" : "Создать ивент"}
                </button>
              </div>
            </form>

            <!-- Список ивентов -->
            <div class="space-y-2">
              {#each adminEvents as e (e.id)}
                <div class="rounded-xl border border-white/10 p-3">
                  <div class="flex flex-wrap items-center gap-2 text-xs">
                    <span class="rounded px-1.5 py-0.5 text-[10px] {e.active ? 'bg-online/15 text-online' : 'bg-coal-700 text-sand-400'}">
                      {e.active ? "активный" : "выключен"}
                    </span>
                    <b class="text-sand-50">{e.title}</b>
                    <span class="text-sand-500">участников: {e.participants}</span>
                    <div class="flex-1"></div>
                    <button type="button" onclick={() => editEvent(e)}
                      class="rounded bg-coal-700 px-2 py-1 text-[10px] text-sand-200 hover:bg-coal-600">Редактировать</button>
                    <label class="cursor-pointer rounded bg-coal-700 px-2 py-1 text-[10px] text-sand-200 hover:bg-coal-600">
                      Картинка
                      <input
                        type="file"
                        accept="image/*"
                        class="hidden"
                        onchange={(event) => {
                          const file = (event.currentTarget as HTMLInputElement).files?.[0];
                          if (file) void uploadEventImage(e.id, file);
                        }}
                      />
                    </label>
                    <button type="button" onclick={() => void toggleParticipants(e.id)}
                      class="rounded bg-coal-700 px-2 py-1 text-[10px] text-sand-200 hover:bg-coal-600">Участники</button>
                    <button type="button" onclick={() => void deleteEvent(e.id)}
                      class="rounded bg-red-500/15 px-2 py-1 text-[10px] text-red-300 hover:bg-red-500/25">✕</button>
                  </div>
                  {#if e.text}
                    <p class="mt-1 line-clamp-2 text-[11px] whitespace-pre-wrap text-sand-400">{e.text}</p>
                  {/if}
                  {#if e.prize_coins > 0 || e.prize_item}
                    <p class="mt-1 text-[11px] text-amber-300">
                      Приз: {e.prize_coins > 0 ? `${e.prize_coins} монет` : ""}{e.prize_item ? `${e.prize_coins > 0 ? " + " : ""}${e.prize_item} ×${e.prize_qty}` : ""}
                    </p>
                  {/if}
                  {#if evOpen === e.id}
                    <div class="mt-2 rounded-lg border border-white/10">
                      {#each evParticipants[e.id] ?? [] as p (p.elyId)}
                        <div class="flex items-center gap-2 border-b border-white/5 px-2.5 py-1.5 text-[11px] last:border-0">
                          <b class="text-sand-50">{p.username || p.elyId}</b>
                          {#if !p.joined}
                            <span class="text-sand-500">(вышел)</span>
                          {/if}
                          <div class="flex-1"></div>
                          {#if p.granted}
                            <span class="text-online">
                              приз выдан{p.itemGiven ? " · предмет доставлен" : ""}
                            </span>
                          {:else if p.joined}
                            <button type="button" onclick={() => void grantPrize(e.id, p.elyId)}
                              class="rounded bg-ember-500/20 px-2 py-0.5 text-[10px] text-ember-300 hover:bg-ember-500/30">
                              Выдать приз
                            </button>
                          {/if}
                        </div>
                      {:else}
                        <p class="px-2.5 py-2 text-[11px] text-sand-500">Участников нет</p>
                      {/each}
                    </div>
                  {/if}
                </div>
              {:else}
                <p class="text-xs text-sand-500">Ивентов нет — создайте первый выше</p>
              {/each}
            </div>
          {/if}

          {#if tab === "feedback"}
            <div class="mb-3 flex gap-2">
              {#each [[  "", "Все"], ["?done=0", "Открытые"], ["?done=1", "Закрытые"]] as [value, label]}
                <button
                  type="button"
                  onclick={() => {
                    fbFilter = value as typeof fbFilter;
                    void loadTab();
                  }}
                  class="rounded-lg px-3 py-1 text-xs font-semibold {fbFilter === value
                    ? 'bg-ember-500/20 text-ember-300'
                    : 'bg-coal-800 text-sand-400 hover:text-sand-100'}"
                >
                  {label}
                </button>
              {/each}
            </div>
            <div class="space-y-2">
              {#each feedback as f (f.id)}
                <div class="rounded-xl border border-white/10 p-3">
                  <div class="flex flex-wrap items-center gap-2 text-xs">
                    <span class="rounded px-1.5 py-0.5 text-[10px] {f.done ? 'bg-online/15 text-online' : 'bg-warning/15 text-warning'}">
                      {f.done ? "закрыто" : "открыто"}
                    </span>
                    <b class="text-sand-50">{f.username || "аноним"}</b>
                    <span class="rounded bg-coal-700 px-1.5 py-0.5 text-[10px] text-sand-300">{f.kind}</span>
                    <span class="text-sand-500">{fmtTime(f.created)}</span>
                    {#if f.contact}<span class="text-sand-500">контакт: {f.contact}</span>{/if}
                  </div>
                  <p class="mt-1.5 text-xs whitespace-pre-wrap text-sand-200">{f.text}</p>
                  {#if f.reply}
                    <p class="mt-1 text-[11px] text-ember-200">Ответ: {f.reply}</p>
                  {/if}
                  <form
                    class="mt-2 flex gap-2"
                    onsubmit={(event) => {
                      event.preventDefault();
                      void updateFeedback(f.id, { reply: replyText[f.id] ?? f.reply });
                    }}
                  >
                    <input
                      bind:value={replyText[f.id]}
                      placeholder="Ответ игроку…"
                      maxlength="4000"
                      class="flex-1 rounded-lg border border-white/10 bg-coal-800 px-2.5 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500"
                    />
                    <button type="submit" class="rounded-lg bg-coal-700 px-3 py-1.5 text-xs font-semibold text-sand-100">
                      Ответить
                    </button>
                    <button
                      type="button"
                      onclick={() => void updateFeedback(f.id, { done: !f.done })}
                      class="rounded-lg bg-coal-700 px-3 py-1.5 text-xs font-semibold text-sand-100"
                    >
                      {f.done ? "Открыть" : "Закрыть"}
                    </button>
                  </form>
                </div>
              {:else}
                <p class="text-xs text-sand-500">Обращений нет</p>
              {/each}
            </div>
          {/if}
        {/if}
      </div>

      <!-- Карточка игрока -->
      {#if playerCard}
        <div
          class="absolute inset-0 z-10 flex items-start justify-center overflow-y-auto bg-black/60 p-6 backdrop-blur-sm"
          role="presentation"
          onclick={(event) => {
            if (event.target === event.currentTarget) playerCard = null;
          }}
        >
          <div class="w-full max-w-2xl rounded-2xl border border-white/10 bg-coal-900 p-5 shadow-2xl">
            <div class="flex items-center gap-2">
              <h2 class="text-base font-extrabold text-white">{playerCard.player.username || "?"}</h2>
              {#if playerCard.player.banned}
                <span class="rounded bg-red-500/20 px-2 py-0.5 text-[10px] text-red-300">
                  бан{playerCard.player.ban_reason ? ": " + playerCard.player.ban_reason : ""}
                  {playerCard.player.ban_expires ? "до " + fmtTime(playerCard.player.ban_expires) : "(срок не ограничен)"}
                </span>
              {:else}
                <span class="rounded bg-online/15 px-2 py-0.5 text-[10px] text-online">активен</span>
              {/if}
              <div class="flex-1"></div>
              <button
                type="button"
                onclick={() => (playerCard = null)}
                class="grid h-7 w-7 place-items-center rounded-full bg-coal-800 text-sand-300 hover:text-sand-50"
                aria-label="Закрыть"
              >
                <svg class="h-3.5 w-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
                  <path d="M4 4l8 8M12 4l-8 8" stroke-linecap="round" />
                </svg>
              </button>
            </div>
            <p class="mt-1 text-[11px] text-sand-500">
              <span class="font-mono">{playerCard.player.ely_id}</span> ·
              {playerCard.player.account === "offline" ? "пиратка" : "Ely.by"} ·
              {playerCard.player.coins} FT ·
              ID установки: <span class="font-mono">{playerCard.player.launcher_id || "—"}</span> ·
              IP: {playerCard.player.last_ip || "—"}
            </p>

            <div class="mt-3 grid gap-3 sm:grid-cols-2">
              <!-- Баланс -->
              <div class="rounded-xl border border-white/10 p-3">
                <h3 class="text-xs font-bold text-sand-100">Баланс</h3>
                <div class="mt-2 flex gap-2">
                  <input bind:value={cardDelta} type="number" placeholder="±монет"
                    class="w-24 rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                  <input bind:value={cardReason} placeholder="причина"
                    class="flex-1 rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                  <button type="button" onclick={() => void applyBalance()}
                    class="rounded-lg bg-coal-700 px-3 py-1.5 text-xs font-semibold text-sand-100">Применить</button>
                </div>
              </div>
              <!-- Подарок -->
              <div class="rounded-xl border border-white/10 p-3">
                <h3 class="text-xs font-bold text-sand-100">Подарок</h3>
                <div class="mt-2 flex flex-wrap gap-2">
                  <select bind:value={cardGiftKind} class="rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-100">
                    <option value="coins">монеты</option>
                    <option value="item">предмет</option>
                  </select>
                  {#if cardGiftKind === "coins"}
                    <input bind:value={cardGiftAmount} type="number" placeholder="кол-во"
                      class="w-20 rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                  {:else}
                    <input bind:value={cardGiftKey} placeholder="avatar:id"
                      class="w-28 rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                    <input bind:value={cardGiftQty} type="number" min="1" max="99" placeholder="×"
                      class="w-14 rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                  {/if}
                  <button type="button" onclick={() => void applyGift()}
                    class="rounded-lg bg-coal-700 px-3 py-1.5 text-xs font-semibold text-sand-100">Подарить</button>
                </div>
              </div>
              <!-- Бан -->
              <div class="rounded-xl border border-white/10 p-3">
                <h3 class="text-xs font-bold text-sand-100">Бан</h3>
                <div class="mt-2 flex flex-wrap gap-2">
                  <input bind:value={cardBanReason} placeholder="причина"
                    class="flex-1 rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-50 outline-none focus:border-ember-500" />
                  <select bind:value={cardBanHours} class="rounded-lg border border-white/10 bg-coal-800 px-2 py-1.5 text-xs text-sand-100">
                    <option value="0">навсегда</option>
                    <option value="1">1 час</option>
                    <option value="24">1 день</option>
                    <option value="168">7 дней</option>
                    <option value="720">30 дней</option>
                    <option value="8760">1 год</option>
                  </select>
                  <button type="button" onclick={() => void applyBan(!playerCard!.player.banned)}
                    class="rounded-lg {playerCard!.player.banned ? 'bg-online/20 text-online' : 'bg-red-500/20 text-red-300'} px-3 py-1.5 text-xs font-semibold">
                    {playerCard!.player.banned ? "Разблокировать" : "Заблокировать"}
                  </button>
                </div>
              </div>
              <!-- Роли -->
              <div class="rounded-xl border border-white/10 p-3">
                <h3 class="text-xs font-bold text-sand-100">Роли</h3>
                <div class="mt-2 flex flex-wrap gap-2">
                  {#each ROLE_OPTIONS as role}
                    <label class="flex items-center gap-1 text-[11px] text-sand-300">
                      <input
                        type="checkbox"
                        checked={cardRoles.includes(role)}
                        onchange={() => {
                          cardRoles = cardRoles.includes(role)
                            ? cardRoles.filter((r) => r !== role)
                            : [...cardRoles, role];
                        }}
                      />
                      {role}
                    </label>
                  {/each}
                  <button type="button" onclick={() => void applyRoles()}
                    class="rounded-lg bg-coal-700 px-3 py-1 text-xs font-semibold text-sand-100">Сохранить</button>
                </div>
              </div>
            </div>

            {#if playerCard.inventory.length}
              <div class="mt-3">
                <h3 class="text-xs font-bold text-sand-100">Инвентарь</h3>
                <div class="mt-1 flex flex-wrap gap-1.5">
                  {#each playerCard.inventory as item (item.itemKey)}
                    <span class="rounded-lg bg-coal-700 px-2 py-1 text-[10px] text-sand-200">
                      {item.itemKey} ×{item.qty}
                    </span>
                  {/each}
                </div>
              </div>
            {/if}
            {#if playerCard.transactions.length}
              <div class="mt-3">
                <h3 class="text-xs font-bold text-sand-100">Последние транзакции</h3>
                <div class="mt-1 rounded-xl border border-white/10">
                  {#each playerCard.transactions as t (t.id)}
                    <div class="flex items-center gap-3 border-b border-white/5 px-3 py-1.5 text-[11px] last:border-0">
                      <span class="text-sand-500">{fmtTime(t.created)}</span>
                      <span class="text-sand-400">{t.kind}</span>
                      <span class={t.amount >= 0 ? "text-online" : "text-offline"}>{t.amount > 0 ? "+" : ""}{t.amount}</span>
                      <span class="flex-1 truncate text-sand-500">{t.reason}</span>
                      <span class="text-sand-500">{t.actor || "—"}</span>
                    </div>
                  {/each}
                </div>
              </div>
            {/if}
          </div>
        </div>
      {/if}

      <!-- Панель 2FA -->
      {#if show2fa}
        <div
          class="absolute inset-0 z-10 flex items-center justify-center bg-black/60 p-6 backdrop-blur-sm"
          role="presentation"
          onclick={(event) => {
            if (event.target === event.currentTarget) show2fa = false;
          }}
        >
          <div class="w-full max-w-sm rounded-2xl border border-white/10 bg-coal-900 p-5 shadow-2xl">
            <h2 class="text-sm font-extrabold text-white">🔐 Двухфакторная аутентификация</h2>
            {#if admin.twoFaEnabled}
              <p class="mt-2 text-xs text-sand-400">
                2FA включена. Выключить можно, имея пароль и действующий код.
                Включить/перепривязать приложение — в веб-панели.
              </p>
              <div class="mt-3 flex flex-col gap-2">
                <input bind:value={twoFaPassword} type="password" placeholder="Пароль"
                  class="rounded-lg border border-white/10 bg-coal-800 px-3 py-2 text-xs text-sand-50 outline-none focus:border-ember-500" />
                <input bind:value={twoFaCode} inputmode="numeric" maxlength="6" placeholder="Код из приложения"
                  class="rounded-lg border border-white/10 bg-coal-800 px-3 py-2 text-xs text-sand-50 outline-none focus:border-ember-500" />
                <button type="button" onclick={() => void disable2fa()}
                  class="rounded-lg bg-red-500/20 px-3 py-2 text-xs font-bold text-red-300 hover:bg-red-500/30">
                  Выключить 2FA
                </button>
              </div>
            {:else}
              <p class="mt-2 text-xs text-sand-400">
                2FA выключена. Включите её в веб-панели (fenixcraft.ru → /api/launcher/panel/ui → кнопка 2FA):
                отсканируйте QR-код приложением-аутентификатором — и вход в панель/кабинет потребует код.
              </p>
            {/if}
            <button type="button" onclick={() => (show2fa = false)}
              class="mt-3 text-xs text-sand-500 hover:text-sand-300">Закрыть</button>
          </div>
        </div>
      {/if}
    </div>
  {/if}
</div>
