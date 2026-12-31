<script lang="ts">
  // Раздел «Друзья»: серверные друзья (бэкенд social.py): заявки в обе стороны,
  // блокировка. Идентичность (Ely.by или пиратский ник) Rust-команды подставляют
  // сами — привязка Telegram для доступа больше не нужна.
  import { onMount } from "svelte";
  import {
    acceptFriend,
    blockPlayer,
    declineFriend,
    loadSocial,
    removeFriend,
    sendFriendRequest,
    social,
    unblockPlayer,
  } from "#lib/stores/social.svelte.ts";
  import { REFERRAL_URL } from "#lib/data/social.ts";
  import { copyText } from "#lib/utils/platform.ts";

  const BADGES = [2, 4, 6, 8, 10];

  let nick = $state("");
  let error = $state<string | null>(null);
  let copyStatus = $state<string | null>(null);
  let showBlocked = $state(false);
  let busy = $state(false);

  const friendCount = $derived(social.friends.length);
  const nextBadge = $derived(BADGES.find((threshold) => threshold > friendCount) ?? 10);
  const remaining = $derived(Math.max(0, nextBadge - friendCount));
  const badgeStates = $derived(
    BADGES.map((threshold, i) => ({ threshold, i, unlocked: friendCount >= threshold })),
  );

  onMount(() => {
    void loadSocial();
  });

  /** Выполнить действие и показать ошибку в общей строке под формой. */
  async function act(fn: () => Promise<string | null>): Promise<void> {
    if (busy) return;
    busy = true;
    const err = await fn();
    busy = false;
    error = err;
  }

  async function submitAdd() {
    if (busy) return;
    busy = true;
    const err = await sendFriendRequest(nick);
    busy = false;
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
      Заблокированные ({social.blocked.length})
    </button>
  </div>

  {#if !social.available && social.loaded}
    <p class="mb-3 shrink-0 rounded-xl border border-offline/30 bg-offline/10 px-4 py-2.5 text-xs text-offline" role="alert">
      Социалка недоступна: {social.error}
    </p>
  {/if}

  <form
    class="flex max-w-2xl shrink-0 flex-wrap items-center gap-2"
    onsubmit={(event) => {
      event.preventDefault();
      void submitAdd();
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
      disabled={busy}
      class="shrink-0 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-not-allowed disabled:opacity-50"
    >
      Добавить
    </button>
  </form>
  <p class="mt-2 shrink-0 text-xs text-sand-500">
    Заявка уйдёт игроку с этим ником на сервере. Чтобы позвать друга в свой мир, откройте его для сети в
    Minecraft (Пауза → Открыть для сети).
  </p>
  {#if error}
    <p class="mt-2 shrink-0 text-xs font-medium text-offline" role="alert">{error}</p>
  {/if}

  {#if showBlocked}
    <div class="glass mt-3 max-w-2xl shrink-0 rounded-xl p-4">
      <h2 class="mb-2 text-sm font-bold text-sand-50">Заблокированные</h2>
      {#if social.blocked.length === 0}
        <p class="text-xs text-sand-500">Заблокированных игроков нет.</p>
      {:else}
        <ul class="space-y-1.5">
          {#each social.blocked as blocked (blocked.elyId)}
            <li class="flex items-center justify-between gap-3 text-sm text-sand-200">
              {blocked.username}
              <button
                type="button"
                onclick={() => void act(() => unblockPlayer(blocked.elyId))}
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

    <!-- Друзья и заявки -->
    <div class="thin-scroll min-h-0 space-y-4 overflow-y-auto pr-1">
      {#if social.incoming.length > 0}
        <section>
          <h2 class="mb-2 text-sm font-bold text-sand-50">Входящие заявки ({social.incoming.length})</h2>
          <div class="space-y-2">
            {#each social.incoming as request (request.elyId)}
              <div class="glass flex items-center gap-3 rounded-xl px-4 py-3">
                <div class="grid h-9 w-9 shrink-0 place-items-center rounded-lg bg-gradient-to-br from-ember-400 to-ember-600 text-sm font-bold text-white">
                  {(request.username ?? "?").slice(0, 1).toUpperCase()}
                </div>
                <div class="min-w-0 flex-1 truncate text-sm font-semibold text-sand-50">
                  {request.username ?? request.elyId}
                </div>
                <button
                  type="button"
                  onclick={() => void act(() => acceptFriend(request.elyId))}
                  class="rounded-lg bg-gradient-to-b from-amber-300 to-amber-500 px-3 py-1.5 text-xs font-bold text-amber-950 hover:brightness-105"
                >
                  Принять
                </button>
                <button
                  type="button"
                  onclick={() => void act(() => declineFriend(request.elyId))}
                  class="rounded-lg bg-coal-800 px-3 py-1.5 text-xs font-semibold text-sand-200 hover:bg-coal-700 hover:text-sand-50"
                >
                  Отклонить
                </button>
              </div>
            {/each}
          </div>
        </section>
      {/if}

      {#if social.outgoing.length > 0}
        <section>
          <h2 class="mb-2 text-sm font-bold text-sand-50">Отправленные заявки ({social.outgoing.length})</h2>
          <div class="space-y-2">
            {#each social.outgoing as request (request.elyId)}
              <div class="glass flex items-center gap-3 rounded-xl px-4 py-3">
                <div class="grid h-9 w-9 shrink-0 place-items-center rounded-lg bg-coal-700 text-sm font-bold text-sand-300">
                  {(request.username ?? "?").slice(0, 1).toUpperCase()}
                </div>
                <div class="min-w-0 flex-1 truncate text-sm font-semibold text-sand-200">
                  {request.username ?? request.elyId}
                </div>
                <span class="text-[11px] text-sand-500">ожидает</span>
                <button
                  type="button"
                  onclick={() => void act(() => removeFriend(request.elyId))}
                  class="rounded-lg bg-coal-800 px-3 py-1.5 text-xs font-semibold text-sand-200 hover:bg-coal-700 hover:text-sand-50"
                >
                  Отменить
                </button>
              </div>
            {/each}
          </div>
        </section>
      {/if}

      <section>
        <h2 class="mb-2 text-sm font-bold text-sand-50">Друзья ({friendCount})</h2>
        {#if friendCount === 0}
          <p class="text-sm text-sand-400">Пока никого. Добавьте друга по нику.</p>
        {:else}
          <div class="space-y-2">
            {#each social.friends as friend (friend.elyId)}
              <div class="glass flex items-center gap-3 rounded-xl px-4 py-3">
                <div class="grid h-9 w-9 shrink-0 place-items-center rounded-lg bg-gradient-to-br from-ember-400 to-ember-600 text-sm font-bold text-white">
                  {friend.username.slice(0, 1).toUpperCase()}
                </div>
                <div class="min-w-0 flex-1">
                  <div class="truncate text-sm font-semibold text-sand-50">{friend.username}</div>
                  <div class="text-[11px] text-sand-500">
                    {friend.lastSeen ? `был(а) в сети ${new Date(friend.lastSeen * 1000).toLocaleDateString()}` : "онлайн-статус неизвестен"}
                  </div>
                </div>
                <button
                  type="button"
                  onclick={() => void act(() => blockPlayer(friend.username))}
                  class="rounded-lg px-2.5 py-1 text-xs font-semibold text-sand-500 hover:bg-white/5 hover:text-warning"
                >
                  Заблокировать
                </button>
                <button
                  type="button"
                  onclick={() => void act(() => removeFriend(friend.elyId))}
                  class="rounded-lg bg-coal-800 px-2.5 py-1 text-xs font-semibold text-sand-200 hover:bg-coal-700 hover:text-sand-50"
                >
                  Удалить
                </button>
              </div>
            {/each}
          </div>
        {/if}
      </section>
    </div>
  </div>
</section>