<script lang="ts">
  import { onMount } from "svelte";
  import {
    BUILDS,
    currentBuild,
    initLaunchStore,
    isLaunchBusy,
    launch,
    selectBuild,
    startLaunch,
    stopGame,
  } from "#lib/stores/launch.svelte.ts";

  // Split-кнопка «Играть»:
  //  — левая часть запускает выбранный профиль (invoke launch_profile → события launch-progress);
  //  — правая ▾ открывает попап параметров: сборка и режим запуска (сервер сборки / одиночная игра).
  // Java, адрес сервера и синхронизация модов — всё автоматически: лаунчер сам находит
  // и скачивает Java, сервер определяется по сборке, файлы подгружаются при запуске.

  let rootEl: HTMLDivElement | undefined = $state();
  let menuBtnEl: HTMLButtonElement | undefined = $state();
  let menuOpen = $state(false);

  const busy = $derived(isLaunchBusy());
  const locked = $derived(busy || launch.status === "running");
  const build = $derived(currentBuild());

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

      <!-- Отмена запуска / остановка игры -->
      {#if busy || launch.status === "running"}
        <button
          type="button"
          onclick={() => void stopGame()}
          class="glass glass-hover grid h-16 place-items-center rounded-2xl px-4 text-sm font-semibold text-sand-200 transition-colors hover:text-offline"
          title={launch.status === "running" ? "Остановить игру" : "Отменить запуск"}
        >
          {launch.status === "running" ? "Остановить" : "Отмена"}
        </button>
      {/if}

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
              onclick={() => selectBuild(option.id)}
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

        <!-- Режим запуска -->
        <p class="mb-1.5 mt-3.5 text-[10px] font-bold tracking-[0.14em] text-sand-500 uppercase">Режим запуска</p>
        <div class="grid grid-cols-2 gap-1.5" role="radiogroup" aria-label="Режим запуска">
          <button
            type="button"
            role="radio"
            aria-checked={launch.playMode === "build"}
            onclick={() => (launch.playMode = "build")}
            class="rounded-xl border px-2.5 py-2 text-left transition-colors {launch.playMode === 'build'
              ? 'border-ember-400/55 bg-ember-500/12'
              : 'border-white/5 bg-coal-950/35 hover:border-white/15 hover:bg-coal-950/55'}"
            title="Запустить и сразу подключиться к серверу выбранной сборки"
          >
            <span
              class="block text-xs font-semibold {launch.playMode === 'build' ? 'text-sand-50' : 'text-sand-300'}"
              >Сервер сборки</span
            >
            <span class="mt-0.5 block truncate text-[10px] text-sand-500">{build.name}</span>
          </button>
          <button
            type="button"
            role="radio"
            aria-checked={launch.playMode === "solo"}
            onclick={() => (launch.playMode = "solo")}
            class="rounded-xl border px-2.5 py-2 text-left transition-colors {launch.playMode === 'solo'
              ? 'border-ember-400/55 bg-ember-500/12'
              : 'border-white/5 bg-coal-950/35 hover:border-white/15 hover:bg-coal-950/55'}"
            title="Запустить мир без подключения к серверу"
          >
            <span
              class="block text-xs font-semibold {launch.playMode === 'solo' ? 'text-sand-50' : 'text-sand-300'}"
              >Одиночная игра</span
            >
            <span class="mt-0.5 block truncate text-[10px] text-sand-500">Без подключения к серверу</span>
          </button>
        </div>
        <p class="mt-2 text-[11px] leading-snug text-sand-500">
          Java, сервер и моды подгружаются автоматически при запуске.
        </p>
      </div>
    {/if}
  </div>
</div>

