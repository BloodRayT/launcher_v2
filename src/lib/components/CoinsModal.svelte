<script lang="ts">
  // Модалка «FT coins»: баланс, ежедневный вход (серия по дням), защита серии,
  // задания за FT coins, способы заработка и покупка монет.
  // Разблокируется только после авторизации (первый запуск).
  import { closeOverlays, go, openAccount } from "#lib/stores/nav.svelte.ts";
  import {
    buyStreakShield,
    claimDailyReward,
    claimTask,
    dailyDays,
    MAX_STREAK_SHIELDS,
    nextDailyAmount,
    profile,
    STREAK_SHIELD_PRICE,
    TASKS,
    taskProgress,
  } from "#lib/stores/profile.svelte.ts";
  import { journalInfo, journalWarn } from "#lib/stores/journal.svelte.ts";

  let notice = $state<{ kind: "ok" | "error"; text: string } | null>(null);
  /** Секция «Задания» — кнопка «Задания» в футере прокручивает модалку к ней. */
  let tasksEl = $state<HTMLDivElement | undefined>();

  const days = $derived(dailyDays());
  const nextAmount = $derived(nextDailyAmount());
  const taskItems = $derived(
    TASKS.map((task) => ({
      task,
      progress: taskProgress(task.id),
      claimed: profile.taskClaimed.includes(task.id),
      done: taskProgress(task.id) >= task.goal,
    })),
  );

  const COIN_PACKS = [
    { id: "pack-500", coins: 500, price: "99 ₽" },
    { id: "pack-1200", coins: 1200, price: "199 ₽" },
    { id: "pack-2500", coins: 2500, price: "399 ₽" },
  ];

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      closeOverlays();
    }
  }

  function claim() {
    const got = claimDailyReward();
    if (got !== null) {
      notice = { kind: "ok", text: `Начислено ${got} FT coins · баланс ${profile.coins}` };
    } else {
      notice = { kind: "error", text: "Ежедневная награда уже получена — заходите завтра" };
    }
  }

  function buyShield() {
    const err = buyStreakShield();
    if (err) {
      notice = { kind: "error", text: err };
      return;
    }
    notice = { kind: "ok", text: `Щит серии куплен: ${profile.streakShields} из ${MAX_STREAK_SHIELDS}` };
  }

  function claimTaskClick(id: string) {
    const res = claimTask(id);
    if (!res.ok) {
      notice = { kind: "error", text: res.error };
      return;
    }
    notice = { kind: "ok", text: `Награда за задание: +${res.amount} FT coins · баланс ${profile.coins}` };
  }

  function buyCoins(packId: string) {
    const pack = COIN_PACKS.find((p) => p.id === packId);
    if (!pack) return;
    notice = {
      kind: "error",
      text: `Покупка ${pack.coins} FT coins за ${pack.price} пока недоступна: платёжный провайдер не подключён. FT coins начисляются за ежедневный вход, задания и игру.`,
    };
    journalWarn("coins", `Покупка FT coins (${pack.coins} за ${pack.price}) недоступна: биллинг ещё не подключён`);
  }

  function openCases() {
    profile.tab = "cases";
    go("profile");
  }

  let tasksFlash = $state(false);
  let flashTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    return () => clearTimeout(flashTimer);
  });

  function openTasks() {
    tasksEl?.scrollIntoView({ behavior: "smooth", block: "start" });
    // Видимая реакция даже когда контент модалки помещается и скроллить нечего.
    tasksFlash = true;
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => (tasksFlash = false), 1200);
    journalInfo("coins", "Открыты задания за FT coins");
  }
</script>

<svelte:window onkeydown={onKeyDown} />

<div
  class="fixed inset-0 z-[70] flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm"
  role="presentation"
  onclick={(event) => {
    if (event.target === event.currentTarget) closeOverlays();
  }}
>
  <div
    role="dialog"
    aria-modal="true"
    aria-labelledby="coins-modal-title"
    class="glass thin-scroll max-h-[90vh] w-full max-w-3xl overflow-y-auto rounded-2xl p-6 shadow-2xl"
  >
    <div class="mb-4 flex items-center justify-between">
      <h2 id="coins-modal-title" class="text-xl font-bold text-sand-50">FT coins</h2>
      <button
        type="button"
        onclick={() => closeOverlays()}
        class="grid h-8 w-8 place-items-center rounded-full bg-coal-800 text-sand-300 hover:bg-coal-700 hover:text-sand-50"
        aria-label="Закрыть"
      >
        <svg class="h-4 w-4" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
          <path d="M4 4l8 8M12 4l-8 8" stroke-linecap="round" />
        </svg>
      </button>
    </div>

    {#if !profile.authCompleted}
      <!-- FT coins открываются только после авторизации -->
      <div class="rounded-2xl border border-white/10 bg-coal-800/70 px-5 py-10 text-center">
        <div class="text-4xl" aria-hidden="true">🔒</div>
        <p class="mt-3 text-sm font-bold text-sand-50">FT coins откроются после авторизации</p>
        <p class="mx-auto mt-1 max-w-sm text-xs leading-relaxed text-sand-500">
          Войдите через Ely.by или продолжите без входа — баланс, ежедневные награды, задания и магазин заработают сразу
          после этого.
        </p>
        <button
          type="button"
          onclick={() => openAccount()}
          class="ember-glow mt-4 rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-2.5 text-sm font-bold text-white transition hover:brightness-110"
        >
          Открыть вход
        </button>
      </div>
    {:else}

    <!-- Баланс -->
    <div
      class="mb-5 flex items-center justify-center gap-4 rounded-2xl border border-ember-400/30 px-5 py-5"
      style="background: radial-gradient(circle at 30% 20%, rgb(255 138 30 / 0.28), rgb(29 24 19 / 0.7) 60%);"
    >
      <span
        class="ember-glow flex h-16 w-16 items-center justify-center rounded-full bg-gradient-to-br from-amber-200 via-amber-400 to-amber-600 text-2xl font-black text-amber-950"
        aria-hidden="true">F</span
      >
      <div>
        <div class="font-display text-4xl leading-none font-extrabold text-sand-50 tabular-nums">{profile.coins}</div>
        <div class="mt-1 text-xs text-sand-300">FT coins на балансе</div>
      </div>
    </div>

    <!-- Ежедневный вход -->
    <div class="mb-2 flex items-baseline justify-between gap-3">
      <h3 class="text-sm font-bold text-sand-50">Ежедневный вход</h3>
      <span class="text-[11px] text-sand-500">Заходите в лаунчер каждый день · пропустите день — серия начнётся заново</span>
    </div>
    <div class="mb-3 grid grid-cols-7 gap-2">
      {#each days as day (day.i)}
        <div
          class="rounded-xl border px-1 py-2.5 text-center transition-colors {day.claimed
            ? 'border-online/40 bg-online/10'
            : day.current
              ? 'border-ember-400/70 bg-ember-500/15 shadow-[0_0_18px_rgba(244,89,10,0.22)]'
              : 'border-white/10 bg-coal-800/70'}"
        >
          <div class="text-[10px] font-medium text-sand-500">{day.i === days.length - 1 ? "День 7+" : `День ${day.i + 1}`}</div>
          <span
            class="mx-auto my-1.5 flex h-7 w-7 items-center justify-center rounded-full text-[11px] font-black {day.claimed
              ? 'bg-online/80 text-coal-950'
              : 'bg-gradient-to-br from-amber-200 to-amber-500 text-amber-950'}"
            aria-hidden="true"
          >
            {#if day.claimed}✓{:else}F{/if}
          </span>
          <div class="text-xs font-bold {day.claimed ? 'text-online' : day.current ? 'text-ember-300' : 'text-sand-300'}">
            {day.amount}
          </div>
        </div>
      {/each}
    </div>

    <div class="mb-5 flex items-center justify-between gap-3 rounded-xl border border-white/10 bg-coal-800/70 px-3.5 py-2.5">
      <div class="flex items-center gap-2.5">
        <span class="text-base" aria-hidden="true">❤️</span>
        <div>
          <div class="text-xs font-bold text-sand-50">Защита серии: {profile.streakShields} из {MAX_STREAK_SHIELDS}</div>
          <div class="text-[11px] text-sand-500">Пропустили один день — серия не сгорит</div>
        </div>
      </div>
      <button
        type="button"
        onclick={buyShield}
        disabled={profile.streakShields >= MAX_STREAK_SHIELDS}
        class="shrink-0 rounded-lg bg-coal-700 px-3 py-1.5 text-[11px] font-semibold text-sand-300 hover:bg-coal-600 hover:text-sand-50 disabled:cursor-not-allowed disabled:opacity-50"
      >
        {profile.streakShields >= MAX_STREAK_SHIELDS ? "Максимум" : `Купить за ${STREAK_SHIELD_PRICE}`}
      </button>
    </div>

    <!-- Задания за FT coins -->
    <div class="mb-2 flex items-baseline justify-between gap-3">
      <h3 class="text-sm font-bold text-sand-50">Задания</h3>
      <span class="text-[11px] text-sand-500">FT coins за активность в лаунчере</span>
    </div>
    <div
      bind:this={tasksEl}
      class="mb-4 grid scroll-mt-4 grid-cols-1 gap-2 rounded-2xl transition-shadow duration-300 sm:grid-cols-2 {tasksFlash
        ? 'shadow-[0_0_0_2px_rgb(255_138_30_/_0.55)]'
        : ''}"
    >
      {#each taskItems as item (item.task.id)}
        <div class="flex items-center gap-3 rounded-xl border border-white/10 bg-coal-800/70 px-3 py-2.5">
          <div class="min-w-0 flex-1">
            <div class="truncate text-xs font-bold text-sand-100">{item.task.title}</div>
            <div class="truncate text-[11px] text-sand-500">{item.task.description}</div>
            <div class="mt-1 text-[10px] text-sand-500">Прогресс: {item.progress} из {item.task.goal}</div>
          </div>
          {#if item.claimed}
            <span class="shrink-0 rounded-lg bg-coal-700 px-2.5 py-1.5 text-[11px] font-semibold text-online">Получено</span>
          {:else if item.done}
            <button
              type="button"
              onclick={() => claimTaskClick(item.task.id)}
              class="shrink-0 rounded-lg bg-gradient-to-b from-amber-300 to-amber-500 px-2.5 py-1.5 text-[11px] font-bold text-amber-950 transition hover:brightness-105"
            >
              +{item.task.reward}
            </button>
          {:else}
            <span class="shrink-0 rounded-lg bg-coal-900/70 px-2.5 py-1.5 text-[11px] font-semibold text-sand-500">
              {item.task.reward} FT coins
            </span>
          {/if}
        </div>
      {/each}
    </div>

    <!-- Как заработать ещё -->
    <h3 class="mb-2 text-sm font-bold text-sand-50">Как заработать ещё</h3>
    <div class="mb-4 grid grid-cols-3 gap-3">
      <div class="rounded-xl border border-white/10 bg-coal-800/70 px-3 py-3 text-center">
        <div class="text-lg" aria-hidden="true">🎮</div>
        <div class="mt-1 text-xs font-bold text-ember-300">Играй · 60 в час</div>
        <div class="text-[11px] text-sand-500">любая сборка</div>
      </div>
      <div class="rounded-xl border border-ember-400/40 bg-ember-500/10 px-3 py-3 text-center">
        <div class="text-lg" aria-hidden="true">❤️</div>
        <div class="mt-1 text-xs font-bold text-ember-300">Играй с другом · 120 в час</div>
        <div class="text-[11px] text-sand-500">в одном мире</div>
      </div>
      <div class="rounded-xl border border-white/10 bg-coal-800/70 px-3 py-3 text-center">
        <div class="text-lg" aria-hidden="true">👑</div>
        <div class="mt-1 text-xs font-bold text-ember-300">Побеждай</div>
        <div class="text-[11px] text-sand-500">приз ивента</div>
      </div>
    </div>

    <!-- Покупка FT coins -->
    <h3 class="mb-2 text-sm font-bold text-sand-50">Купить FT coins</h3>
    <div class="mb-4 grid grid-cols-3 gap-3">
      {#each COIN_PACKS as pack (pack.id)}
        <div class="flex flex-col items-center gap-2 rounded-xl border border-white/10 bg-coal-800/70 px-3 py-3 text-center">
          <span
            class="grid h-9 w-9 place-items-center rounded-full bg-gradient-to-br from-amber-200 via-amber-400 to-amber-600 text-sm font-black text-amber-950"
            aria-hidden="true">F</span
          >
          <div class="text-sm font-extrabold text-sand-50 tabular-nums">{pack.coins.toLocaleString("ru-RU")}</div>
          <button
            type="button"
            onclick={() => buyCoins(pack.id)}
            class="w-full rounded-lg bg-coal-700 px-2 py-1.5 text-[11px] font-semibold text-sand-100 transition-colors hover:bg-coal-600"
          >
            Купить · {pack.price}
          </button>
        </div>
      {/each}
    </div>

    {#if notice}
      <p
        class="mb-3 rounded-xl border px-3 py-2 text-xs font-medium {notice.kind === 'ok'
          ? 'border-online/30 bg-online/10 text-online'
          : 'border-offline/30 bg-offline/10 text-offline'}"
        role={notice.kind === "error" ? "alert" : "status"}
      >
        {notice.text}
      </p>
    {/if}

    <div class="flex flex-wrap items-center gap-2">
      <button
        type="button"
        onclick={claim}
        disabled={profile.dailyClaimedToday}
        class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-not-allowed disabled:opacity-50"
      >
        {profile.dailyClaimedToday ? "Награда получена" : `Забрать ${nextAmount}`}
      </button>
      <button
        type="button"
        onclick={openTasks}
        class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-200 hover:bg-coal-700 hover:text-sand-50"
        title="Прогресс заданий сохраняется автоматически"
      >
        Задания
      </button>
      <button
        type="button"
        onclick={openCases}
        class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-200 hover:bg-coal-700 hover:text-sand-50"
      >
        Открыть кейсы
      </button>
      <button
        type="button"
        onclick={() => closeOverlays()}
        class="ml-auto rounded-xl px-4 py-2.5 text-sm font-semibold text-sand-500 hover:text-sand-50"
      >
        Закрыть
      </button>
    </div>
    {/if}
  </div>
</div>
