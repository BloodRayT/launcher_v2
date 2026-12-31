<script lang="ts">
  // Верхняя навигация FenixCraft Launcher v2.
  // Макет: design/reference/01-main-screen.webp
  // Слева вкладки разделов, справа: монеты, соцсети «Мы в…», сайт, журнал,
  // настройки и кнопка аккаунта (открывает окно входа).
  import { onMount } from "svelte";
  import { go, nav, openAccount, setCoinsOpen, type Section } from "#lib/stores/nav.svelte.ts";
  import { launch } from "#lib/stores/launch.svelte.ts";
  import { initSettingsStore } from "#lib/stores/settings.svelte.ts";
  import { profile } from "#lib/stores/profile.svelte.ts";
  import { loadSocial, social } from "#lib/stores/social.svelte.ts";
  import { openExternal } from "#lib/utils/platform.ts";
  import { SOCIAL_LINKS, SITE_URL } from "#lib/data/social.ts";
  import { AVATARS } from "#lib/data/catalog.ts";

  const tabs: Array<{ id: Section; label: string }> = [
    { id: "play", label: "Играть" },
    { id: "builds", label: "Сборки" },
    { id: "friends", label: "Друзья" },
    { id: "clan", label: "Клан" },
    { id: "events", label: "Ивенты" },
    { id: "profile", label: "Профиль" },
  ];

  let socialOpen = $state(false);
  let socialEl: HTMLDivElement | undefined = $state();

  const nick = $derived(
    launch.accountMode === "microsoft"
      ? launch.msNick
      : launch.accountMode === "ely"
        ? launch.elyNick
        : launch.offlineNick,
  );
  const avatarLetter = $derived((nick.trim()[0] ?? "F").toUpperCase());
  /** Тег моего клана — префикс рядом с ником. */
  const clanTag = $derived(social.myClan?.tag ?? "");
  const avatar = $derived(AVATARS.find((a) => a.id === profile.avatarId) ?? AVATARS[0]);
  const iconBtn = "grid h-9 w-9 shrink-0 place-items-center rounded-full transition-colors";

  function toggleSocial() {
    socialOpen = !socialOpen;
  }

  function onWindowPointerDown(event: PointerEvent) {
    if (!socialOpen) return;
    if (socialEl && event.target instanceof Node && !socialEl.contains(event.target)) {
      socialOpen = false;
    }
  }

  function onWindowKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && socialOpen) socialOpen = false;
  }

  async function openLink(url: string) {
    socialOpen = false;
    await openExternal(url);
  }

  onMount(() => {
    void initSettingsStore();
    void loadSocial();
  });
</script>

<svelte:window onpointerdown={onWindowPointerDown} onkeydown={onWindowKeyDown} />

<header class="flex h-14 shrink-0 items-center gap-3 px-4 xl:gap-5 xl:px-5">
  <!-- Логотип -->
  <button type="button" class="flex shrink-0 items-center gap-2" onclick={() => go("play")} title="На главную">
    <img src="/img/phoenix.webp" alt="FenixCraft" class="h-8 w-8 object-contain" draggable="false" />
    <span
      class="font-display hidden bg-gradient-to-r from-ember-300 to-ember-500 bg-clip-text text-sm font-extrabold tracking-[0.18em] text-transparent sm:inline"
      >FENIXCRAFT</span
    >
    <span class="ember-glow-sm rounded-md bg-gradient-to-b from-ember-400 to-ember-500 px-1.5 py-0.5 text-[10px] font-bold text-white">
      v2
    </span>
  </button>

  <!-- Вкладки -->
  <nav class="flex items-center gap-3 xl:gap-5" aria-label="Разделы">
    {#each tabs as tab (tab.id)}
      <button
        type="button"
        onclick={() => go(tab.id)}
        aria-current={nav.section === tab.id ? "page" : undefined}
        class="relative py-1 text-sm whitespace-nowrap transition-colors {nav.section === tab.id
          ? 'font-semibold text-sand-50'
          : 'text-sand-500 hover:text-sand-300'}"
      >
        {tab.label}
        {#if nav.section === tab.id}
          <span class="absolute inset-x-0 -bottom-0.5 h-0.5 rounded bg-ember-400"></span>
        {/if}
      </button>
    {/each}
  </nav>

  <div class="flex-1"></div>

  <!-- FT coins: открываются только после авторизации -->
  <button
    type="button"
    onclick={() => (profile.authCompleted ? setCoinsOpen(true) : openAccount())}
    class="relative flex shrink-0 items-center gap-2 rounded-full border px-3 py-1.5 text-xs font-bold transition-colors {profile.authCompleted
      ? 'border-ember-400/40 bg-coal-800 text-ember-300 hover:border-ember-400/70 hover:bg-coal-700'
      : 'border-white/10 bg-coal-800/60 text-sand-500 hover:border-white/20 hover:text-sand-300'}"
    title={profile.authCompleted
      ? profile.dailyClaimedToday
        ? "FT coins и ежедневные награды"
        : "Доступна ежедневная награда!"
      : "FT coins откроются после авторизации"}
  >
    {#if profile.authCompleted}
      <span
        class="grid h-4 w-4 place-items-center rounded-full bg-gradient-to-br from-amber-200 to-amber-500 text-[9px] font-black text-amber-950 shadow-[0_0_8px_rgba(251,191,36,0.5)]"
        aria-hidden="true">F</span
      >
      <span class="tabular-nums">{profile.coins}</span>
      <span class="hidden text-[10px] font-semibold tracking-wide text-sand-500 xl:inline">FT coins</span>
      {#if !profile.dailyClaimedToday}
        <span
          class="absolute -top-0.5 -right-0.5 h-2.5 w-2.5 rounded-full bg-ember-400 ring-2 ring-coal-900"
          title="Ежедневная награда ждёт"
          aria-label="Доступна ежедневная награда"
        ></span>
      {/if}
    {:else}
      <svg class="h-3.5 w-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
        <rect x="3.5" y="7" width="9" height="6.5" rx="1.5" />
        <path d="M5.5 7V5.2a2.5 2.5 0 015 0V7" />
      </svg>
      <span class="tabular-nums">FT</span>
    {/if}
  </button>

  <!-- «Мы в…»: соцсети -->
  <div class="relative shrink-0" bind:this={socialEl}>
    <button
      type="button"
      onclick={toggleSocial}
      aria-expanded={socialOpen}
      aria-haspopup="menu"
      class="flex items-center gap-2 rounded-full bg-coal-700 px-3.5 py-1.5 text-xs font-semibold whitespace-nowrap text-sand-50 transition-colors hover:bg-coal-600 {socialOpen
        ? 'ring-1 ring-ember-400/70'
        : ''}"
    >
      Мы в…
      <svg class="h-3 w-3 transition-transform {socialOpen ? 'rotate-180' : ''}" viewBox="0 0 12 12" fill="none" aria-hidden="true">
        <path d="M3 4.5L6 7.5L9 4.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" />
      </svg>
    </button>

    {#if socialOpen}
      <div
        role="menu"
        class="glass absolute top-[calc(100%+10px)] right-0 z-50 w-60 rounded-2xl p-2 shadow-2xl"
      >
        <p class="px-3 pt-1.5 pb-1 text-[11px] font-semibold tracking-wider text-sand-500 uppercase">
          Мы в соцсетях
        </p>
        {#each SOCIAL_LINKS as link (link.id)}
          <button
            type="button"
            role="menuitem"
            onclick={() => openLink(link.url)}
            class="flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-sm font-medium text-sand-50 transition-colors hover:bg-white/5 hover:text-ember-300"
          >
            {link.label}
            <svg class="h-3.5 w-3.5 text-sand-500" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
              <path d="M6 3.5h6.5V10M12.5 3.5L4 12" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
          </button>
        {/each}
        <div class="my-1.5 h-px bg-white/10"></div>
        <button
          type="button"
          role="menuitem"
          onclick={() => {
            socialOpen = false;
            nav.devContactOpen = true;
          }}
          class="flex w-full items-center gap-2 rounded-xl px-3 py-2 text-left text-sm font-medium text-sand-300 transition-colors hover:bg-white/5 hover:text-sand-50"
        >
          <svg class="h-4 w-4 text-ember-400" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
            <path d="M8 2v8M5 7l3 3 3-3M3 13.5h10" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          Написать разработчику
        </button>
      </div>
    {/if}
  </div>

  <!-- Сайт -->
  <button
    type="button"
    onclick={() => openExternal(SITE_URL)}
    class="{iconBtn} bg-coal-800 text-sand-300 hover:bg-coal-700 hover:text-ember-300"
    aria-label="Открыть сайт FenixCraft"
    title="Сайт fenixcraft.ru"
  >
    <svg class="h-4 w-4" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true">
      <circle cx="8" cy="8" r="6.5" />
      <path d="M1.5 8h13M8 1.5c-4 2.5-4 10.5 0 13 4-2.5 4-10.5 0-13z" />
    </svg>
  </button>

  <!-- Журнал -->
  <button
    type="button"
    onclick={() => go("journal")}
    class="{iconBtn} {nav.section === 'journal'
      ? 'bg-coal-700 text-ember-300 ring-1 ring-ember-400/60'
      : 'bg-coal-800 text-sand-300 hover:bg-coal-700 hover:text-sand-50'}"
    aria-label="Журнал"
    title="Журнал"
    aria-current={nav.section === "journal" ? "page" : undefined}
  >
    <svg class="h-4 w-4" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true">
      <rect x="3" y="2" width="10" height="12" rx="1.5" />
      <path d="M5.5 5h5M5.5 8h5M5.5 11h3" stroke-linecap="round" />
    </svg>
  </button>

  <!-- Настройки -->
  <button
    type="button"
    onclick={() => go("settings")}
    class="{iconBtn} {nav.section === 'settings'
      ? 'bg-coal-700 text-ember-300 ring-1 ring-ember-400/60'
      : 'bg-coal-800 text-sand-300 hover:bg-coal-700 hover:text-sand-50'}"
    aria-label="Настройки"
    title="Настройки"
    aria-current={nav.section === "settings" ? "page" : undefined}
  >
    <svg class="h-4 w-4" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true">
      <circle cx="8" cy="8" r="2.2" />
      <path
        d="M8 1.8v1.7M8 12.5v1.7M14.2 8h-1.7M3.5 8H1.8M12.4 3.6l-1.2 1.2M4.8 11.2l-1.2 1.2M12.4 12.4l-1.2-1.2M4.8 4.8L3.6 3.6"
        stroke-linecap="round"
      />
    </svg>
  </button>

  <!-- Аккаунт: открывает окно входа -->
  <button
    type="button"
    onclick={() => openAccount()}
    aria-label="Аккаунт: {nick}"
    aria-haspopup="dialog"
    title="Аккаунт"
    class="flex shrink-0 items-center gap-2 rounded-full bg-coal-800 py-1 pr-3.5 pl-1 transition-colors hover:bg-coal-700 {nav.accountOpen
      ? 'ring-1 ring-ember-400/70'
      : ''}"
  >
    {#if avatar.image}
      <img src={avatar.image} alt="" class="h-7 w-7 [image-rendering:pixelated]" />
    {:else}
      <span
        class="grid h-7 w-7 place-items-center bg-gradient-to-br from-ember-400 to-ember-600 text-xs font-bold text-white"
        >{avatarLetter}</span
      >
    {/if}
    {#if clanTag}
      <span class="shrink-0 text-[10px] font-bold text-ember-300">[{clanTag}]</span>
    {/if}
    <span class="max-w-[110px] truncate text-sm font-semibold text-sand-50">{nick}</span>
    {#if launch.accountMode === "offline"}
      <span class="rounded bg-coal-600 px-1.5 py-0.5 text-[9px] font-bold tracking-wide text-sand-300 uppercase">офлайн</span>
    {/if}
  </button>
</header>
