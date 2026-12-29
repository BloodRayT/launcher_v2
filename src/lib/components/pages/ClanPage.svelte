<script lang="ts">
  // Раздел «Клан»: мой клан + чат, все кланы, награды.
  import { onMount } from "svelte";
  import { CLAN_REWARDS } from "#lib/data/catalog.ts";
  import {
    CLAN_CREATE_COST,
    allClans,
    createClan,
    deleteClan,
    joinClan,
    leaveClan,
    postClanMessage,
    profile,
  } from "#lib/stores/profile.svelte.ts";
  import { launch } from "#lib/stores/launch.svelte.ts";
  import { setCoinsOpen } from "#lib/stores/nav.svelte.ts";
  import { REFERRAL_URL } from "#lib/data/social.ts";
  import { copyText } from "#lib/utils/platform.ts";

  let tab = $state<"my" | "all" | "rewards">("my");
  let query = $state("");
  let message = $state("");
  let copyStatus = $state<string | null>(null);
  let chatEl: HTMLDivElement | undefined = $state();
  let clanName = $state("");
  let clanTag = $state("");
  let createError = $state<string | null>(null);
  let createNotice = $state<string | null>(null);

  const all = $derived(allClans());
  const myClan = $derived(all.find((c) => c.id === profile.clanId) ?? null);
  const author = $derived(launch.accountMode === "ely" ? launch.elyNick : launch.offlineNick);
  const missingCoins = $derived(Math.max(0, CLAN_CREATE_COST - profile.coins));
  const filteredClans = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return all
      .filter((c) => !q || c.name.toLowerCase().includes(q) || c.leader.toLowerCase().includes(q))
      .map((clan) => ({ ...clan, joined: profile.clanId === clan.id }));
  });

  const tabClass = (active: boolean) =>
    `rounded-xl border px-4 py-2 text-sm font-semibold transition-colors ${
      active
        ? "glass-active border-ember-400/60 bg-coal-700 text-sand-50"
        : "border-white/10 bg-coal-800 text-sand-300 hover:border-white/20 hover:text-sand-50"
    }`;

  function sendMessage() {
    if (!message.trim()) return;
    postClanMessage(message, author);
    message = "";
    queueMicrotask(() => {
      if (chatEl) chatEl.scrollTop = chatEl.scrollHeight;
    });
  }

  async function copyReferral() {
    const ok = await copyText(REFERRAL_URL);
    copyStatus = ok ? "Скопировано" : "Не удалось скопировать";
  }

  function submitCreateClan() {
    createError = null;
    createNotice = null;
    const err = createClan(clanName, clanTag, author);
    if (err) {
      createError = err;
      return;
    }
    createNotice = `Клан «${clanName.trim()}» создан!`;
    clanName = "";
    clanTag = "";
    tab = "my";
  }

  onMount(() => {
    if (chatEl) chatEl.scrollTop = chatEl.scrollHeight;
  });
</script>

<section class="flex min-h-0 flex-1 flex-col px-8 pt-2 pb-3">
  <div class="mb-3 flex shrink-0 flex-wrap items-center gap-3">
    <h1 class="text-3xl font-extrabold text-sand-50">Клан</h1>
    <div class="flex items-center gap-2">
      <button type="button" class={tabClass(tab === "my")} onclick={() => (tab = "my")}>Мой клан</button>
      <button type="button" class={tabClass(tab === "all")} onclick={() => (tab = "all")}>Все кланы</button>
      <button type="button" class={tabClass(tab === "rewards")} onclick={() => (tab = "rewards")}>Награды</button>
    </div>
  </div>

  {#if tab === "my"}
    <div class="grid min-h-0 flex-1 grid-cols-[300px_1fr] gap-4">
      <!-- Левая карточка: мой клан или создание -->
      <div class="glass thin-scroll min-h-0 overflow-y-auto rounded-2xl p-5">
        {#if myClan}
          <div class="flex items-center gap-3">
            <div class="grid h-12 w-12 place-items-center rounded-xl bg-gradient-to-br from-ember-400 to-ember-600 text-lg font-extrabold text-white">
              {myClan.badge}
            </div>
            <div>
              <h2 class="text-base font-bold text-sand-50">{myClan.name}</h2>
              <p class="text-[11px] text-sand-500">Ранг «{myClan.rank}»</p>
            </div>
          </div>
          <dl class="mt-4 space-y-1.5 text-xs text-sand-300">
            <div class="flex justify-between"><dt>Глава</dt><dd class="font-semibold text-sand-50">{myClan.leader}</dd></div>
            <div class="flex justify-between"><dt>Участники</dt><dd class="font-semibold text-sand-50">{myClan.members} из {myClan.maxMembers}</dd></div>
            <div class="flex justify-between"><dt>Победы</dt><dd class="font-semibold text-sand-50">{myClan.wins}</dd></div>
            <div class="flex justify-between"><dt>Очки</dt><dd class="font-semibold text-sand-50">{myClan.points}</dd></div>
          </dl>
          <button
            type="button"
            onclick={() => leaveClan()}
            class="mt-4 w-full rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-200 hover:bg-coal-700 hover:text-sand-50"
          >
            Выйти из клана
          </button>
          {#if myClan.createdBy === author}
            <button
              type="button"
              onclick={() => deleteClan(myClan.id, author)}
              class="mt-2 w-full rounded-xl border border-offline/30 bg-offline/10 px-4 py-2.5 text-sm font-semibold text-offline transition-colors hover:bg-offline/20"
              title="Id клана крепится за создателем — удалить может только он"
            >
              Удалить клан
            </button>
          {/if}
        {:else}
          <h2 class="text-sm font-bold text-sand-50">Создать клан</h2>
          <p class="mt-1.5 text-xs leading-relaxed text-sand-400">
            Клан создаётся за золотые монеты. Копите их за ежедневный вход, задания и игру или докупайте на вкладке «Монеты».
          </p>

          <div class="mt-3 flex items-center justify-between rounded-xl border border-ember-400/30 bg-coal-900/60 px-3 py-2.5">
            <div>
              <div class="text-[11px] text-sand-500">Стоимость создания</div>
              <div class="text-sm font-extrabold text-amber-400">
                {CLAN_CREATE_COST} монет
              </div>
            </div>
            <div class="text-right">
              <div class="text-[11px] text-sand-500">У вас</div>
              <div class="text-sm font-extrabold text-sand-50 tabular-nums">{profile.coins} монет</div>
            </div>
          </div>
          {#if missingCoins > 0}
            <p class="mt-2 rounded-lg border border-offline/30 bg-offline/10 px-3 py-1.5 text-[11px] text-offline">
              Не хватает {missingCoins} монет
            </p>
          {/if}

          <form
            class="mt-3 space-y-2.5"
            onsubmit={(event) => {
              event.preventDefault();
              submitCreateClan();
            }}
          >
            <div>
              <label for="clan-name" class="mb-1 block text-[11px] font-semibold text-sand-300">Название клана</label>
              <input
                id="clan-name"
                bind:value={clanName}
                maxlength="24"
                placeholder="Например, Пепелище"
                class="glass-input w-full rounded-xl px-3.5 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
              />
            </div>
            <div>
              <label for="clan-tag" class="mb-1 block text-[11px] font-semibold text-sand-300">Метка (1–3 символа)</label>
              <input
                id="clan-tag"
                bind:value={clanTag}
                maxlength="3"
                placeholder="FEN"
                class="glass-input w-full rounded-xl px-3.5 py-2.5 text-sm text-sand-50 uppercase placeholder:text-sand-500/60"
              />
            </div>
            <button
              type="submit"
              disabled={missingCoins > 0}
              class="w-full rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-not-allowed disabled:opacity-50"
            >
              Создать клан · {CLAN_CREATE_COST} монет
            </button>
          </form>

          {#if missingCoins > 0}
            <button
              type="button"
              onclick={() => setCoinsOpen(true)}
              class="mt-2 w-full rounded-xl bg-coal-800 px-4 py-2.5 text-xs font-semibold text-ember-200 transition-colors hover:bg-coal-700 hover:text-sand-50"
            >
              Заработать или купить монеты
            </button>
          {/if}

          {#if createError}
            <p class="mt-2 rounded-lg border border-offline/30 bg-offline/10 px-3 py-2 text-[11px] text-offline" role="alert">
              {createError}
            </p>
          {/if}
          {#if createNotice}
            <p class="mt-2 rounded-lg border border-online/30 bg-online/10 px-3 py-2 text-[11px] text-online" role="status">
              {createNotice}
            </p>
          {/if}

          <div class="mt-5 border-t border-white/10 pt-4">
            <h3 class="text-xs font-semibold text-sand-300">Пригласить друзей</h3>
            <p class="mt-1 text-[11px] leading-relaxed text-sand-500">
              Друг засчитывается, когда регистрируется по вашей ссылке. Кланы и чат подключатся к социальному бэкенду FenixCraft (net::api).
            </p>
            <div class="mt-2 rounded-xl border border-white/10 bg-coal-900/60 px-3 py-2 text-[11px] break-all text-sand-200">
              {REFERRAL_URL}
            </div>
            <button
              type="button"
              onclick={() => void copyReferral()}
              class="mt-2 w-full rounded-xl bg-coal-800 px-3 py-2 text-xs font-semibold text-sand-100 hover:bg-coal-700 hover:text-sand-50"
            >
              Копировать ссылку
            </button>
            {#if copyStatus}
              <p class="mt-1.5 text-[11px] text-sand-500">{copyStatus}</p>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Чат клана -->
      <div class="glass flex min-h-0 flex-col rounded-2xl p-4">
        <div class="mb-2 flex shrink-0 items-center gap-2">
          <span class="rounded-lg border border-ember-400/50 bg-coal-700 px-3 py-1 text-xs font-semibold text-ember-200">Общий</span>
        </div>
        <div bind:this={chatEl} class="thin-scroll min-h-0 flex-1 space-y-3 overflow-y-auto pr-1">
          {#each profile.messages as item (item.id)}
            <div class="flex gap-2.5">
              <div class="grid h-8 w-8 shrink-0 place-items-center rounded-lg bg-gradient-to-br from-coal-600 to-coal-700 text-xs font-bold text-ember-300">
                {item.author.slice(0, 1).toUpperCase()}
              </div>
              <div class="min-w-0">
                <div class="flex flex-wrap items-baseline gap-2">
                  <span class="text-xs font-bold text-sand-50">{item.author}</span>
                  <span class="text-[10px] text-sand-500">{item.rank}</span>
                  <span class="text-[10px] text-sand-500">{item.time}</span>
                </div>
                <p class="text-sm break-words text-sand-200">{item.text}</p>
              </div>
            </div>
          {/each}
        </div>
        <form
          class="mt-3 flex shrink-0 items-center gap-2"
          onsubmit={(event) => {
            event.preventDefault();
            sendMessage();
          }}
        >
          <input
            bind:value={message}
            maxlength="240"
            placeholder="Сообщение всем"
            aria-label="Сообщение в чат клана"
            class="glass-input min-w-0 flex-1 rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
          />
          <button
            type="submit"
            class="shrink-0 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105"
          >
            Отправить
          </button>
        </form>
      </div>
    </div>
  {:else if tab === "all"}
    <div class="glass flex min-h-0 flex-1 flex-col rounded-2xl p-4">
      <div class="mb-3 flex shrink-0 items-center gap-3">
        <input
          bind:value={query}
          placeholder="Поиск по названию или главе"
          class="glass-input min-w-0 flex-1 rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
        />
        <span class="shrink-0 text-xs text-sand-500">Кланов: {filteredClans.length}</span>
      </div>

      <div class="grid shrink-0 grid-cols-[28px_minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)_46px_64px_96px] items-center gap-2 px-3 pb-2 text-[11px] font-semibold text-sand-500">
        <span>№</span>
        <span>Клан</span>
        <span>Ранг</span>
        <span>Участники</span>
        <span class="text-right">Победы</span>
        <span class="text-right">Очки</span>
        <span></span>
      </div>

      <div class="thin-scroll min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
        {#each filteredClans as clan, i (clan.id)}
          <div class="grid grid-cols-[28px_minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)_46px_64px_96px] items-center gap-2 rounded-xl border border-white/5 bg-coal-800/50 px-3 py-2.5">
            <span class="text-xs font-bold text-sand-500">{i + 1}</span>
            <div class="flex min-w-0 items-center gap-2.5">
              <span class="grid h-8 w-8 shrink-0 place-items-center rounded-lg bg-coal-700 text-xs font-bold text-ember-300">{clan.badge}</span>
              <div class="min-w-0">
                <div class="truncate text-sm font-bold text-sand-50">{clan.name}</div>
                <div class="truncate text-[11px] text-sand-500">Глава: {clan.leader}</div>
              </div>
            </div>
            <span class="text-xs text-sand-200">{clan.rank}</span>
            <span class="text-xs text-sand-200 tabular-nums">{clan.members} из {clan.maxMembers}</span>
            <span class="text-right text-xs font-semibold text-sand-50 tabular-nums">{clan.wins}</span>
            <span class="text-right text-xs font-semibold text-sand-50 tabular-nums">{clan.points}</span>
            {#if clan.createdBy === author}
              <button
                type="button"
                onclick={() => deleteClan(clan.id, author)}
                class="rounded-lg border border-offline/30 bg-offline/10 px-2 py-1.5 text-[11px] font-semibold text-offline hover:bg-offline/20"
                title="Клан создан вами — его можно удалить"
              >
                Удалить
              </button>
            {:else if clan.joined}
              <button
                type="button"
                onclick={() => leaveClan()}
                class="rounded-lg bg-coal-700 px-2 py-1.5 text-[11px] font-semibold text-sand-100 hover:bg-coal-600"
              >
                Выйти
              </button>
            {:else}
              <button
                type="button"
                onclick={() => joinClan(clan.id)}
                class="rounded-lg bg-gradient-to-b from-amber-300 to-amber-500 px-2 py-1.5 text-[11px] font-bold text-amber-950 transition hover:brightness-105"
              >
                Вступить
              </button>
            {/if}
          </div>
        {/each}
        {#if filteredClans.length === 0}
          {#if query.trim()}
            <p class="py-8 text-center text-sm text-sand-500">Кланы по запросу не найдены.</p>
          {:else}
            <p class="py-8 text-center text-sm text-sand-500">
              Пока кланов нет. Создайте первый на вкладке «Мой клан» — id клана крепится за его создателем.
            </p>
          {/if}
        {/if}
      </div>

      <p class="mt-3 shrink-0 text-[11px] leading-relaxed text-sand-500">
        Очко за минуту игры участника, с соклановцем в одном мире — в 1.5 раза больше. Победы в мини-играх начнут считаться,
        когда появятся игровые серверы FenixCraft.
      </p>
    </div>
  {:else}
    <div class="glass flex min-h-0 flex-1 flex-col rounded-2xl p-5">
      <p class="mb-4 shrink-0 text-xs text-sand-400">
        Награды открываются всем участникам, когда клан берёт нужный ранг. Надеть их можно в «Профиль» → «Оформление». После
        выхода из клана они снимаются.
      </p>
      <div class="thin-scroll min-h-0 flex-1 overflow-y-auto pr-1">
        <div class="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
          {#each CLAN_REWARDS as reward (reward.id)}
            <div class="glass rounded-2xl p-4 text-center">
              <div class="mx-auto h-20 w-full max-w-[190px] rounded-xl border border-white/10" style="background: {reward.style}"></div>
              <div class="mt-3 text-sm font-bold text-sand-50">{reward.title}</div>
              <div class="mt-0.5 text-[11px] text-sand-500">{reward.kind}</div>
              <div class="mt-1.5 text-xs font-semibold text-amber-400">{reward.requirement}</div>
            </div>
          {/each}
        </div>
      </div>
    </div>
  {/if}
</section>
