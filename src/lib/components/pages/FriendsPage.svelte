<script lang="ts">
  // Раздел «Друзья»: добавление друзей по нику, реферальная карточка,
  // режим невидимки. Список друзей пока локальный (до подключения net::api).
  import {
    addFriend,
    blockFriend,
    profile,
    removeFriend,
    unblockPlayer,
  } from "#lib/stores/profile.svelte.ts";
  import { nav } from "#lib/stores/nav.svelte.ts";
  import { REFERRAL_URL } from "#lib/data/social.ts";
  import { copyText } from "#lib/utils/platform.ts";

  const BADGES = [2, 4, 6, 8, 10];

  let nick = $state("");
  let error = $state<string | null>(null);
  let copyStatus = $state<string | null>(null);
  let showBlocked = $state(false);

  // Друзья разблокируются только после Telegram-аутентификации.
  const telegramLocked = $derived(!profile.telegramLinked);

  const friendCount = $derived(profile.friends.length);
  const nextBadge = $derived(BADGES.find((threshold) => threshold > friendCount) ?? 10);
  const remaining = $derived(Math.max(0, nextBadge - friendCount));
  const badgeStates = $derived(
    BADGES.map((threshold, i) => ({ threshold, i, unlocked: friendCount >= threshold })),
  );

  function submitAdd() {
    const err = addFriend(nick);
    if (err) {
      error = err;
      return;
    }
    error = null;
    nick = "";
  }

  async function copyReferral() {
    const ok = await copyText(REFERRAL_URL);
    copyStatus = ok ? "Ссылка скопирована" : "Не удалось скопировать";
  }
</script>

<section class="flex min-h-0 flex-1 flex-col px-8 pt-2 pb-3">
  <div class="mb-4 flex shrink-0 items-center justify-between gap-3">
    <h1 class="text-3xl font-extrabold text-sand-50">Друзья</h1>
    <button
      type="button"
      onclick={() => (showBlocked = !showBlocked)}
      class="rounded-xl bg-coal-800 px-4 py-2 text-xs font-semibold text-sand-200 transition-colors hover:bg-coal-700 hover:text-sand-50"
    >
      Заблокированные ({profile.blocked.length})
    </button>
  </div>

  {#if telegramLocked}
    <!-- Гейт: друзья доступны после привязки Telegram -->
    <div class="glass mx-auto mt-10 max-w-md rounded-2xl p-8 text-center">
      <div class="mx-auto grid h-14 w-14 place-items-center rounded-2xl bg-gradient-to-br from-sky-400/30 to-sky-600/30 text-2xl">
        ✈️
      </div>
      <h2 class="mt-4 text-lg font-bold text-sand-50">Привяжите Telegram</h2>
      <p class="mt-2 text-sm leading-relaxed text-sand-400">
        Друзья и невидимка разблокируются после Telegram-аутентификации: бот выдаст код, а вы отправите его боту —
        это займёт минуту.
      </p>
      <button
        type="button"
        onclick={() => (nav.telegramPromptOpen = true)}
        class="mt-5 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-6 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105"
      >
        Привязать Telegram
      </button>
    </div>
  {:else}
  <form
    class="flex max-w-2xl shrink-0 flex-wrap items-center gap-2"
    onsubmit={(event) => {
      event.preventDefault();
      submitAdd();
    }}
  >
    <input
      bind:value={nick}
      maxlength="16"
      autocomplete="off"
      spellcheck="false"
      placeholder="Ник игрока в FenixCraft"
      class="glass-input min-w-0 flex-1 rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
    />
    <button
      type="submit"
      class="shrink-0 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105"
    >
      Добавить
    </button>
  </form>
  <p class="mt-2 shrink-0 text-xs text-sand-500">
    Чтобы позвать друга в свой мир, откройте его для сети в Minecraft (Пауза → Открыть для сети). Друзья увидят кнопку
    «Присоединиться».
  </p>
  {#if error}
    <p class="mt-2 shrink-0 text-xs font-medium text-offline" role="alert">{error}</p>
  {/if}

  {#if showBlocked}
    <div class="glass mt-3 max-w-2xl shrink-0 rounded-xl p-4">
      <h2 class="mb-2 text-sm font-bold text-sand-50">Заблокированные</h2>
      {#if profile.blocked.length === 0}
        <p class="text-xs text-sand-500">Заблокированных игроков нет.</p>
      {:else}
        <ul class="space-y-1.5">
          {#each profile.blocked as blockedNick (blockedNick)}
            <li class="flex items-center justify-between gap-3 text-sm text-sand-200">
              {blockedNick}
              <button
                type="button"
                onclick={() => unblockPlayer(blockedNick)}
                class="rounded-lg bg-coal-700 px-3 py-1 text-xs font-semibold text-sand-100 hover:bg-coal-600"
              >
                Разблокировать
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}

  <div class="mt-4 grid min-h-0 flex-1 grid-cols-[320px_1fr] gap-5">
    <!-- Значки за друзей -->
    <div class="glass h-fit rounded-2xl p-5">
      <div class="flex items-center justify-between">
        <h2 class="text-sm font-bold text-sand-50">Значки за друзей</h2>
        <span class="text-xs text-sand-500">{friendCount} из 10</span>
      </div>
      <div class="mt-4 flex items-end justify-between gap-1">
        {#each badgeStates as badge (badge.threshold)}
          <div class="flex flex-col items-center gap-1.5">
            <div
              class="grid h-11 w-11 place-items-center rounded-full border-2 text-[11px] font-bold {badge.unlocked
                ? 'border-amber-400/70 bg-gradient-to-br from-amber-400/40 to-ember-500/40 text-amber-200'
                : 'border-coal-600 bg-coal-800 text-coal-500'}"
              aria-hidden="true"
            >
              {#if badge.i === 0}✦{:else if badge.i === 1}★{:else if badge.i === 2}◆{:else if badge.i === 3}✹{:else}✵{/if}
            </div>
            <span class="text-[11px] text-sand-500">{badge.threshold}</span>
          </div>
        {/each}
      </div>
      <p class="mt-3 text-xs text-sand-400">
        {remaining === 0 ? "Все значки собраны — спасибо!" : `До значка: ещё ${remaining}`}
      </p>
      <div class="mt-3 flex items-center gap-2 rounded-xl border border-white/10 bg-coal-900/60 p-1 pl-3">
        <span class="min-w-0 flex-1 truncate text-xs text-sand-200">{REFERRAL_URL}</span>
        <button
          type="button"
          onclick={() => void copyReferral()}
          class="shrink-0 rounded-lg bg-gradient-to-b from-amber-300 to-amber-500 px-3 py-1.5 text-xs font-bold text-amber-950 hover:brightness-105"
        >
          Копировать
        </button>
      </div>
      {#if copyStatus}
        <p class="mt-1.5 text-[11px] text-sand-500">{copyStatus}</p>
      {/if}
      <p class="mt-2 text-[11px] leading-relaxed text-sand-500">
        Зачтём, когда друг зарегистрируется на сайте FenixCraft по вашей ссылке.
      </p>
    </div>

    <!-- Список друзей -->
    <div class="thin-scroll min-h-0 overflow-y-auto pr-1">
      <h2 class="mb-2 text-sm font-bold text-sand-50">Друзья ({friendCount})</h2>
      {#if friendCount === 0}
        <p class="text-sm text-sand-400">Пока никого. Добавьте друга по нику.</p>
      {:else}
        <div class="space-y-2">
          {#each profile.friends as friend (friend.nick)}
            <div class="glass flex items-center gap-3 rounded-xl px-4 py-3">
              <div class="grid h-9 w-9 shrink-0 place-items-center rounded-lg bg-gradient-to-br from-ember-400 to-ember-600 text-sm font-bold text-white">
                {friend.nick.slice(0, 1).toUpperCase()}
              </div>
              <div class="min-w-0 flex-1">
                <div class="truncate text-sm font-semibold text-sand-50">{friend.nick}</div>
                <div class="text-[11px] text-sand-500">{friend.online ? "в сети" : "не в сети"}</div>
              </div>
              <button
                type="button"
                onclick={() => blockFriend(friend.nick)}
                class="rounded-lg px-2.5 py-1 text-xs font-semibold text-sand-500 hover:bg-white/5 hover:text-warning"
              >
                Заблокировать
              </button>
              <button
                type="button"
                onclick={() => removeFriend(friend.nick)}
                class="rounded-lg bg-coal-800 px-2.5 py-1 text-xs font-semibold text-sand-200 hover:bg-coal-700 hover:text-sand-50"
              >
                Удалить
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <label class="mt-3 flex shrink-0 cursor-pointer items-center gap-2.5 text-xs text-sand-300">
    <input type="checkbox" bind:checked={profile.invisible} class="h-4 w-4 accent-ember-400" />
    Невидимка: друзья видят меня как «не в сети»
  </label>
  {/if}
</section>
