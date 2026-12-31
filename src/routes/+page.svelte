<script lang="ts">
  // Главный экран: герой-блок запуска + лента новостей ВК + разделы.
  // Новости тянет Rust-команда get_news (бекенд fenixcraft.ru агрегирует стену ВК);
  // вне Tauri или при ошибке — встроенный запасной набор.
  // Первый запуск: если авторизация не завершена — открывается окно AccountModal (forced),
  // после входа через Ely.by — предложение привязать Telegram (друзья без него закрыты).
  import { onMount } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import BackgroundLayer from "#lib/components/BackgroundLayer.svelte";
  import TopNav from "#lib/components/TopNav.svelte";
  import LaunchControl from "#lib/components/LaunchControl.svelte";
  import NewsCard, { type NewsItem } from "#lib/components/NewsCard.svelte";
  import StatusBar from "#lib/components/StatusBar.svelte";
  import AccountModal from "#lib/components/AccountModal.svelte";
  import CoinsModal from "#lib/components/CoinsModal.svelte";
  import TelegramLinkModal from "#lib/components/TelegramLinkModal.svelte";
  import DeveloperContactModal from "#lib/components/DeveloperContactModal.svelte";
  import AdminReplyModal from "#lib/components/AdminReplyModal.svelte";
  import UpdateModal from "#lib/components/UpdateModal.svelte";
  import BanModal from "#lib/components/BanModal.svelte";
  import AdminCabinet from "#lib/components/AdminCabinet.svelte";
  import BuildsPage from "#lib/components/pages/BuildsPage.svelte";
  import FriendsPage from "#lib/components/pages/FriendsPage.svelte";
  import ClanPage from "#lib/components/pages/ClanPage.svelte";
  import EventsPage from "#lib/components/pages/EventsPage.svelte";
  import ProfilePage from "#lib/components/pages/ProfilePage.svelte";
  import JournalPage from "#lib/components/pages/JournalPage.svelte";
  import SettingsPage from "#lib/components/pages/SettingsPage.svelte";
  import { nav, openAccount } from "#lib/stores/nav.svelte.ts";
  import { initProfileStore, finishAuth, profile } from "#lib/stores/profile.svelte.ts";
  import { ban, checkBan } from "#lib/stores/ban.svelte.ts";
  import { launch } from "#lib/stores/launch.svelte.ts";
  import { journalInfo } from "#lib/stores/journal.svelte.ts";
  import { loadEconomy } from "#lib/stores/economy.svelte.ts";
  import { errorText } from "#lib/utils/platform.ts";

  interface NewsFeed {
    source: string;
    posts: NewsItem[];
  }

  let news = $state<NewsItem[]>([]);
  let newsSource = $state<"backend" | "offline" | "loading">("loading");

  /** Запасной набор новостей для браузера (вне Tauri Rust-команды нет). */
  const BROWSER_FALLBACK: NewsItem[] = [
    {
      tag: "обновление",
      title: "FenixCraft 1.21.1: NeoForge + Iris",
      text: "Официальная сборка с шейдерами и оптимизацией уже в лаунчере. Выберите её во вкладке «Сборки».",
      date: "",
      image: "",
      url: "https://fenixcraft.ru",
    },
    {
      tag: "ивент",
      title: "Ежедневные кейсы за игру",
      text: "Играйте на сервере и получайте бесплатные кейсы: один — за 60 минут, с другом — за 30. До пяти в день.",
      date: "",
      image: "",
      url: "https://fenixcraft.ru",
    },
    {
      tag: "новость",
      title: "Лаунчер v2 уже в разработке",
      text: "Новый лаунчер: FT coins, Clan-система, кейсы, синхронизация модов и автоподбор Java.",
      date: "",
      image: "",
      url: "https://github.com/BloodRayT/launcher_v2",
    },
  ];

  async function loadNews(): Promise<void> {
    if (!isTauri()) {
      news = BROWSER_FALLBACK;
      newsSource = "offline";
      return;
    }
    try {
      const feed = await invoke<NewsFeed>("get_news");
      news = feed.posts;
      newsSource = feed.source === "backend" ? "backend" : "offline";
      journalInfo("news", `Загружена лента новостей (${feed.posts.length}, источник: ${feed.source})`);
    } catch (err) {
      news = BROWSER_FALLBACK;
      newsSource = "offline";
      journalInfo("news", `Новости недоступны, показан запасной набор: ${errorText(err, "ошибка")}`);
    }
  }

  /** Первый запуск: есть сохранённая сессия Ely.by или аккаунт Microsoft — авторизация завершена. */
  async function initFirstRun(): Promise<void> {
    if (!isTauri()) return;
    try {
      const session = await invoke<{ username: string } | null>("get_ely_session");
      if (session?.username) {
        launch.accountMode = "ely";
        launch.elyNick = session.username;
        if (!profile.authCompleted) finishAuth("ely", session.username);
      }
    } catch {
      // сессии нет — пользователь войдёт в окне первого запуска
    }
    try {
      const cfg = await invoke<{ accountMode: string; msUsername: string }>("load_config");
      if (cfg.accountMode === "microsoft" && cfg.msUsername) {
        launch.accountMode = "microsoft";
        launch.msNick = cfg.msUsername;
        if (!profile.authCompleted) finishAuth("microsoft", cfg.msUsername);
      }
    } catch {
      // конфига нет — окно первого запуска покажет формы входа
    }
  }

  onMount(() => {
    void (async () => {
      await initProfileStore();
      await initFirstRun();
      // Проверка бана на сервере: заблокированный игрок видит только окно блокировки.
      await checkBan();
      if (!profile.authCompleted && !ban.blocked) {
        // Первое окно — авторизация/регистрация; закрытие только выбором входа.
        nav.firstAuthOpen = true;
      }
      void loadNews();
      // Серверный баланс нужен для корректной дельты промокода и будущих операций экономики.
      void loadEconomy();
    })();
  });
</script>

<svelte:head>
  <title>FenixCraft Launcher v2</title>
</svelte:head>

<!-- Фон лежит под всем окном; контент — отдельным слоем поверх -->
<div class="relative h-screen overflow-hidden bg-coal-950">
  <BackgroundLayer />

  <div class="relative z-10 flex h-full flex-col">
    <TopNav />

    {#if nav.section === "play"}
      <main class="grid min-h-0 flex-1 grid-cols-[1fr_430px]">
        <!-- Герой-блок слева: заголовок и кнопка «Играть» -->
        <section class="relative flex min-h-0 flex-col justify-center px-10">
          <h1
            class="max-w-xl font-display text-[54px] leading-[1.08] font-extrabold text-white drop-shadow-lg"
          >
            Создайте свою первую версию
          </h1>
          <p class="mt-4 max-w-md text-sm leading-relaxed text-sand-300">
            Версия: отдельный Minecraft со своими модами, мирами и настройками.
          </p>

          <!-- Split-кнопка «Играть» + попап параметров запуска -->
          <LaunchControl />
        </section>

        <!-- Колонка новостей: лёгкое затемнение поверх фона -->
        <section class="flex min-h-0 flex-col bg-coal-950/45 px-5 py-4">
          <div class="mb-3 flex items-center justify-between">
            <h2 class="text-lg font-bold text-sand-50">Новости</h2>
          </div>

          {#if newsSource === "loading"}
            <div class="flex min-h-0 flex-1 flex-col gap-3">
              {#each [1, 2, 3] as i (i)}
                <div class="h-44 animate-pulse rounded-xl border border-white/5 bg-coal-800"></div>
              {/each}
            </div>
          {:else if newsSource === "offline"}
            <p class="mb-2 rounded-lg border border-white/10 bg-coal-800/70 px-3 py-1.5 text-[11px] text-sand-500">
              Сервер новостей недоступен — показан запасной набор
            </p>
          {/if}

          <div class="thin-scroll flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto pr-1">
            {#each news as item (item.url + item.title)}
              <NewsCard {item} />
            {/each}
          </div>
        </section>
      </main>
    {:else if nav.section === "builds"}
      <BuildsPage />
    {:else if nav.section === "friends"}
      <FriendsPage />
    {:else if nav.section === "clan"}
      <ClanPage />
    {:else if nav.section === "events"}
      <EventsPage />
    {:else if nav.section === "profile"}
      <ProfilePage />
    {:else if nav.section === "journal"}
      <JournalPage />
    {:else if nav.section === "settings"}
      <SettingsPage />
    {/if}

    <StatusBar />
  </div>

  {#if ban.blocked}
    <BanModal />
  {:else if nav.firstAuthOpen}
    <AccountModal forced />
  {:else if nav.accountOpen}
    <AccountModal />
  {/if}
  {#if nav.coinsOpen}
    <CoinsModal />
  {/if}
  {#if nav.telegramPromptOpen}
    <TelegramLinkModal />
  {/if}
  {#if nav.devContactOpen}
    <DeveloperContactModal />
  {/if}
  {#if !ban.blocked}
    <AdminReplyModal />
    <UpdateModal />
  {/if}
  {#if nav.adminOpen}
    <AdminCabinet />
  {/if}
</div>