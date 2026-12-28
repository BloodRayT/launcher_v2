<script lang="ts">
  import { onMount } from "svelte";
  import {
    BUILDS,
    DEFAULT_JVM_ARGS,
    SERVERS,
    checkBuildJava,
    currentBuild,
    currentServer,
    initLaunchStore,
    isLaunchBusy,
    launch,
    startLaunch,
    syncBuild,
    type JavaCheckResult,
  } from "#lib/stores/launch.svelte.ts";
  import { openExternal } from "#lib/utils/platform.ts";

  // Split-кнопка «Играть»:
  //  — левая часть запускает выбранный профиль (invoke launch_profile → события launch-progress);
  //  — правая ▾ открывает попап параметров: сборка, сервер, JVM-аргументы, профиль (Ely.by / офлайн).

  let rootEl: HTMLDivElement | undefined = $state();
  let menuBtnEl: HTMLButtonElement | undefined = $state();
  let menuOpen = $state(false);

  const busy = $derived(isLaunchBusy());
  const locked = $derived(busy || launch.status === "running");
  const build = $derived(currentBuild());
  const server = $derived(currentServer());

  const playLabel = $derived.by(() => {
    switch (launch.status) {
      case "preparing":
        return "Подготовка…";
      case "downloading":
        return `Загрузка ${Math.round(launch.progress)}%`;
      case "launching":
        return "Запуск…";
      case "running":
        return "В игре";
      case "error":
        return "Повторить";
      default:
        return "Играть";
    }
  });

  function closeMenu(restoreFocus = false) {
    if (!menuOpen) return;
    menuOpen = false;
    if (restoreFocus) menuBtnEl?.focus();
  }

  // --- Индикатор Java и синхронизация выбранной сборки ---
  let javaChecking = $state(false);
  let javaCheck = $state<JavaCheckResult | null>(null);
  let syncing = $state(false);
  let syncNote = $state<string | null>(null);

  async function refreshJavaCheck(buildId: string) {
    javaChecking = true;
    javaCheck = null;
    try {
      javaCheck = await checkBuildJava(buildId);
    } finally {
      javaChecking = false;
    }
  }

  async function handleSync() {
    if (syncing) return;
    syncing = true;
    syncNote = null;
    try {
      const report = await syncBuild(build.id);
      if (!report) {
        syncNote = "Синхронизация недоступна вне приложения (браузерный режим).";
      } else if (report.outcome === "unavailable") {
        syncNote = "Сервер сборок недоступен и кэш пуст — попробуйте позже.";
      } else {
        syncNote = report.message;
      }
    } finally {
      syncing = false;
    }
  }

  $effect(() => {
    // При открытии попапа и при смене сборки обновляем индикатор Java.
    const open = menuOpen;
    const buildId = launch.buildId;
    javaCheck = null;
    syncNote = null;
    if (open) void refreshJavaCheck(buildId);
  });

  async function handlePlay() {
    menuOpen = false;
    await startLaunch();
  }

  function onWindowPointerDown(event: PointerEvent) {
    if (!menuOpen) return;
    const target = event.target;
    if (rootEl && target instanceof Node && !rootEl.contains(target)) {
      menuOpen = false;
    }
  }

  function onWindowKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && menuOpen) {
      event.preventDefault();
      closeMenu(true);
    }
  }

  onMount(() => {
    void initLaunchStore();
    window.addEventListener("pointerdown", onWindowPointerDown);
    window.addEventListener("keydown", onWindowKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onWindowPointerDown);
      window.removeEventListener("keydown", onWindowKeyDown);
    };
  });
</script>

<div class="relative mt-8">
  <div bind:this={rootEl} class="relative inline-flex">
    <div class="flex items-stretch gap-2.5">
      <!-- Основная часть: запуск -->
      <button
        type="button"
        onclick={handlePlay}
        disabled={locked}
        aria-busy={busy}
        aria-label={playLabel}
        class="ember-glow flex h-16 min-w-[236px] items-center justify-center gap-3 rounded-2xl bg-gradient-to-b from-ember-400 to-ember-500 px-8 text-xl font-extrabold tracking-wide text-white transition duration-200 hover:-translate-y-0.5 hover:brightness-[1.06] active:translate-y-0 active:scale-[0.99] disabled:cursor-progress disabled:hover:translate-y-0 disabled:hover:brightness-100"
      >
        {#if launch.status === "running"}
          <span class="relative flex h-3 w-3">
            <span class="absolute inline-flex h-full w-full animate-ping rounded-full bg-white/70"></span>
            <span class="relative inline-flex h-3 w-3 rounded-full bg-white"></span>
          </span>
        {:else if busy}
          <svg class="h-5 w-5 animate-spin" viewBox="0 0 20 20" fill="none" aria-hidden="true">
            <circle cx="10" cy="10" r="7.5" stroke="currentColor" stroke-opacity="0.3" stroke-width="2.5" />
            <path
              d="M17.5 10a7.5 7.5 0 00-7.5-7.5"
              stroke="currentColor"
              stroke-width="2.5"
              stroke-linecap="round"
            />
          </svg>
        {:else if launch.status === "error"}
          <svg
            class="h-5 w-5 drop-shadow"
            viewBox="0 0 20 20"
            fill="none"
            stroke="currentColor"
            stroke-width="2.2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M16 10a6 6 0 11-1.76-4.24M16 4v4h-4" />
          </svg>
        {:else}
          <svg class="h-5 w-5 drop-shadow" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
            <path d="M6 4.5v11a1 1 0 001.53.85l9-5.5a1 1 0 000-1.7l-9-5.5A1 1 0 006 4.5z" />
          </svg>
        {/if}
        <span>{playLabel}</span>
      </button>

      <!-- Правая часть: параметры запуска -->
      <button
        bind:this={menuBtnEl}
        type="button"
        onclick={() => (menuOpen = !menuOpen)}
        aria-haspopup="dialog"
        aria-expanded={menuOpen}
        aria-controls="launch-options"
        aria-label="Параметры запуска"
        title="Параметры запуска"
        class="glass glass-hover ember-frame grid h-16 w-16 place-items-center rounded-2xl text-sand-50 {menuOpen
          ? 'glass-active'
          : ''}"
      >
        <svg
          class="h-5 w-5 transition-transform duration-200 {menuOpen ? 'rotate-180' : ''}"
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          stroke-width="2.2"
          aria-hidden="true"
        >
          <path d="M5 8l5 5 5-5" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </button>
    </div>

    {#if menuOpen}
      <div
        id="launch-options"
        role="dialog"
        aria-label="Параметры запуска"
        class="glass launch-panel thin-scroll absolute top-1/2 left-[calc(100%+14px)] z-30 max-h-[calc(100vh-150px)] w-[368px] overflow-y-auto rounded-2xl p-4"
      >
        <div class="mb-3 flex items-start justify-between gap-3">
          <div>
            <h2 class="font-display text-sm font-bold text-sand-50">Параметры запуска</h2>
            <p class="mt-0.5 text-[11px] text-sand-500">Применяются к следующему запуску</p>
          </div>
          <span class="mt-0.5 shrink-0 rounded-md bg-coal-950/60 px-2 py-1 text-[10px] font-semibold text-sand-500">
            {build.loader}
          </span>
        </div>

        <!-- Сборка -->
        <p class="mb-1.5 text-[10px] font-bold tracking-[0.14em] text-sand-500 uppercase">Сборка</p>
        <div class="grid gap-1.5" role="radiogroup" aria-label="Сборка">
          {#each BUILDS as option (option.id)}
            <button
              type="button"
              role="radio"
              aria-checked={launch.buildId === option.id}
              onclick={() => (launch.buildId = option.id)}
              class="flex w-full items-center gap-2.5 rounded-xl border px-2.5 py-2 text-left transition-colors {launch.buildId ===
              option.id
                ? 'border-ember-400/55 bg-ember-500/12'
                : 'border-white/5 bg-coal-950/35 hover:border-white/15 hover:bg-coal-950/55'}"
            >
              <span
                class="grid h-4 w-4 shrink-0 place-items-center rounded-full border {launch.buildId === option.id
                  ? 'border-ember-400'
                  : 'border-sand-500/60'}"
              >
                {#if launch.buildId === option.id}
                  <span class="h-2 w-2 rounded-full bg-ember-400"></span>
                {/if}
              </span>
              <span class="min-w-0 flex-1">
                <span
                  class="block truncate text-[13px] font-semibold {launch.buildId === option.id
                    ? 'text-sand-50'
                    : 'text-sand-300'}"
                >
                  {option.name}
                </span>
                <span class="block truncate text-[11px] text-sand-500">
                  {option.loader} · {option.minecraft}
                </span>
              </span>
              {#if option.installed}
                <span class="shrink-0 rounded-md bg-online/15 px-1.5 py-0.5 text-[10px] font-semibold text-online">
                  установлена
                </span>
              {:else}
                <span class="shrink-0 rounded-md bg-coal-700/80 px-1.5 py-0.5 text-[10px] font-medium text-sand-500">
                  скачать
                </span>
              {/if}
            </button>
          {/each}
        </div>

        <!-- Java и синхронизация выбранной сборки -->
        <div class="mt-2 flex items-center gap-2 rounded-xl border border-white/5 bg-coal-950/35 px-2.5 py-2">
          {#if javaChecking}
            <span class="flex items-center gap-1.5 text-[11px] text-sand-400">
              <span class="h-3 w-3 animate-spin rounded-full border-2 border-sand-500/40 border-t-sand-300"></span>
              Проверяем Java…
            </span>
          {:else if javaCheck?.recommended}
            <span class="flex min-w-0 flex-1 items-center gap-1.5 text-[11px] text-online">
              <svg class="h-3.5 w-3.5 shrink-0" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                <path fill-rule="evenodd" d="M10 18a8 8 0 100-16 8 8 0 000 16zm3.7-9.3a1 1 0 00-1.4-1.4L9 10.6 7.7 9.3a1 1 0 00-1.4 1.4l2 2a1 1 0 001.4 0l4-4z" clip-rule="evenodd" />
              </svg>
              <span class="truncate">Java {javaCheck.recommended.version} ({javaCheck.recommended.vendor})</span>
            </span>
          {:else if javaCheck}
            <span class="flex min-w-0 flex-1 items-center gap-1.5 text-[11px] text-amber-300">
              <svg class="h-3.5 w-3.5 shrink-0" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                <path fill-rule="evenodd" d="M8.26 3.1a2 2 0 013.48 0l6.5 11.5A2 2 0 0116.5 17.5h-13a2 2 0 01-1.74-3l6.5-11.4zM10 7a1 1 0 00-1 1v3a1 1 0 102 0V8a1 1 0 00-1-1zm0 8a1 1 0 100-2 1 1 0 000 2z" clip-rule="evenodd" />
              </svg>
              <span class="truncate">Нужна Java {javaCheck.required} — не найдена</span>
            </span>
            {#if javaCheck.downloadUrl}
              <button
                type="button"
                onclick={() => void openExternal(javaCheck!.downloadUrl!)}
                class="shrink-0 rounded-lg bg-amber-400/15 px-2 py-1 text-[10px] font-semibold text-amber-300 transition-colors hover:bg-amber-400/25"
              >
                Скачать
              </button>
            {/if}
          {/if}
          <button
            type="button"
            onclick={() => void handleSync()}
            disabled={syncing}
            class="ml-auto shrink-0 rounded-lg bg-coal-700/80 px-2 py-1 text-[10px] font-semibold text-sand-300 transition-colors hover:bg-coal-600 hover:text-sand-50 disabled:cursor-progress disabled:opacity-60"
            title="Скачать моды, конфиги, ресурс-паки и шейдеры сборки с сервера"
          >
            {syncing ? "Синхронизация…" : "Синхронизировать"}
          </button>
        </div>
        {#if syncNote}
          <p class="mt-1.5 text-[11px] leading-snug text-sand-500">{syncNote}</p>
        {/if}

        <!-- Сервер -->
        <p class="mb-1.5 mt-3.5 text-[10px] font-bold tracking-[0.14em] text-sand-500 uppercase">Сервер</p>
        <div class="grid grid-cols-3 gap-1.5" role="radiogroup" aria-label="Сервер">
          {#each SERVERS as option (option.id)}
            <button
              type="button"
              role="radio"
              aria-checked={launch.serverId === option.id}
              onclick={() => (launch.serverId = option.id)}
              class="truncate rounded-xl border px-2 py-2 text-xs font-semibold transition-colors {launch.serverId ===
              option.id
                ? 'border-ember-400/55 bg-ember-500/12 text-sand-50'
                : 'border-white/5 bg-coal-950/35 text-sand-300 hover:border-white/15 hover:text-sand-50'}"
            >
              {option.name}
            </button>
          {/each}
        </div>
        <p class="mt-1.5 truncate text-[11px] text-sand-500">
          {#if server.address}
            Адрес: <span class="font-mono text-sand-300">{server.address}</span>
          {:else}
            Одиночный мир — без подключения к серверу
          {/if}
        </p>

        <!-- JVM-аргументы -->
        <div class="mb-1.5 mt-3.5 flex items-center justify-between">
          <label for="launch-jvm-args" class="text-[10px] font-bold tracking-[0.14em] text-sand-500 uppercase">
            JVM-аргументы
          </label>
          <button
            type="button"
            onclick={() => (launch.jvmArgs = DEFAULT_JVM_ARGS)}
            class="text-[10px] font-semibold text-sand-500 transition-colors hover:text-ember-300"
          >
            Сбросить
          </button>
        </div>
        <input
          id="launch-jvm-args"
          type="text"
          bind:value={launch.jvmArgs}
          spellcheck="false"
          autocomplete="off"
          placeholder={DEFAULT_JVM_ARGS}
          class="glass-input w-full rounded-xl px-3 py-2 font-mono text-[11px] leading-5 text-sand-50 placeholder:text-sand-500/60"
        />

        <!-- Профиль -->
        <p class="mb-1.5 mt-3.5 text-[10px] font-bold tracking-[0.14em] text-sand-500 uppercase">Профиль</p>
        <div
          class="grid grid-cols-2 gap-1 rounded-xl border border-white/5 bg-coal-950/50 p-1"
          role="radiogroup"
          aria-label="Тип аккаунта"
        >
          <button
            type="button"
            role="radio"
            aria-checked={launch.accountMode === "ely"}
            onclick={() => (launch.accountMode = "ely")}
            class="rounded-lg px-2 py-1.5 text-xs font-semibold transition-colors {launch.accountMode === 'ely'
              ? 'bg-ember-500/20 text-sand-50 shadow-[inset_0_0_0_1px_rgb(255_138_30_/_0.4)]'
              : 'text-sand-500 hover:text-sand-300'}"
          >
            Ely.by
          </button>
          <button
            type="button"
            role="radio"
            aria-checked={launch.accountMode === "offline"}
            onclick={() => (launch.accountMode = "offline")}
            class="rounded-lg px-2 py-1.5 text-xs font-semibold transition-colors {launch.accountMode === 'offline'
              ? 'bg-ember-500/20 text-sand-50 shadow-[inset_0_0_0_1px_rgb(255_138_30_/_0.4)]'
              : 'text-sand-500 hover:text-sand-300'}"
          >
            Офлайн
          </button>
        </div>

        {#if launch.accountMode === "ely"}
          <div class="mt-2 flex items-center gap-2.5 rounded-xl border border-white/5 bg-coal-950/35 px-2.5 py-2">
            <div
              class="grid h-8 w-8 shrink-0 place-items-center rounded-lg bg-gradient-to-br from-ember-400 to-ember-600 text-xs font-bold text-white"
            >
              {launch.elyNick.slice(0, 1).toUpperCase()}
            </div>
            <div class="min-w-0 flex-1">
              <p class="truncate text-[13px] font-semibold text-sand-50">{launch.elyNick}</p>
              <p class="truncate text-[11px] text-sand-500">Аккаунт Ely.by · скин и плащ</p>
            </div>
            <span class="flex shrink-0 items-center gap-1 text-[10px] font-semibold text-online">
              <span class="h-1.5 w-1.5 rounded-full bg-online"></span>
              вход
            </span>
          </div>
        {:else}
          <div class="mt-2">
            <input
              type="text"
              bind:value={launch.offlineNick}
              maxlength="16"
              spellcheck="false"
              autocomplete="off"
              placeholder="Ник (3–16 символов)"
              aria-label="Ник для офлайн-профиля"
              class="glass-input w-full rounded-xl px-3 py-2 text-xs text-sand-50 placeholder:text-sand-500/60"
            />
            <p class="mt-1.5 text-[11px] leading-snug text-sand-500">
              Пиратский профиль: ник и скин хранятся локально, без входа в аккаунт.
            </p>
          </div>
        {/if}
      </div>
    {/if}
  </div>
</div>

