<script lang="ts">
  // Раздел «Клан»: мой клан (состав, приглашения, ранги), все кланы, награды,
  // общий и клановый чат с поллингом. Кланы только по приглашению — публичного
  // «вступить» нет; тег клана становится префиксом в чате, в TAB на сервере и
  // в лаунчере (TopNav). Создание клана бесплатное.
  import { onMount } from "svelte";
  import { CLAN_REWARDS } from "#lib/data/catalog.ts";
  import {
    acceptClanInvite,
    createClan,
    declineClanInvite,
    inviteToClan,
    kickFromClan,
    leaveClan,
    loadChat,
    loadSocial,
    pollChat,
    sendChat,
    setClanRank,
    social,
    type ChatRoom,
  } from "#lib/stores/social.svelte.ts";
  import { launch } from "#lib/stores/launch.svelte.ts";
  import { REFERRAL_URL } from "#lib/data/social.ts";
  import { copyText } from "#lib/utils/platform.ts";

  let tab = $state<"my" | "all" | "rewards">("my");
  let query = $state("");
  let message = $state("");
  let copyStatus = $state<string | null>(null);
  let chatEl: HTMLDivElement | undefined = $state();
  let clanName = $state("");
  let clanTag = $state("");
  let inviteNick = $state("");
  let createError = $state<string | null>(null);
  let createNotice = $state<string | null>(null);
  let error = $state<string | null>(null);
  let chatError = $state<string | null>(null);
  let busy = $state(false);

  const myClan = $derived(social.myClan);
  const isLeader = $derived(myClan?.isLeader ?? false);
  /** Мой ник (для исключения себя из кика/рангов в составе). */
  const myNick = $derived(
    (launch.accountMode === "microsoft"
      ? launch.msNick
      : launch.accountMode === "ely"
        ? launch.elyNick
        : launch.offlineNick)
      .trim()
      .toLowerCase(),
  );
  /** Куратор или глава: может приглашать и кикать. */
  const canManage = $derived(isLeader || (myClan?.rank ?? 0) >= 1);
  const leaderName = $derived(
    social.members.find((m) => m.isLeader)?.username ?? myClan?.leaderId ?? "—",
  );
  const filteredClans = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return social.clans.filter(
      (c) => !q || c.name.toLowerCase().includes(q) || c.tag.toLowerCase().includes(q),
    );
  });

  const tabClass = (active: boolean) =>
    `rounded-xl border px-4 py-2 text-sm font-semibold transition-colors ${
      active
        ? "glass-active border-ember-400/60 bg-coal-700 text-sand-50"
        : "border-white/10 bg-coal-800 text-sand-300 hover:border-white/20 hover:text-sand-50"
    }`;

  function rankName(rank: number): string {
    return rank >= 1 ? "Куратор" : "Боец";
  }

  /** Unix-секунды → ЧЧ:ММ. */
  function fmtTime(created: number): string {
    const d = new Date(created * 1000);
    return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  }

  /** Действие с ошибкой в общей строке левой карточки. */
  async function act(fn: () => Promise<string | null>): Promise<void> {
    if (busy) return;
    busy = true;
    createError = null;
    const err = await fn();
    busy = false;
    if (err) createError = err;
  }

  async function submitCreateClan() {
    if (busy) return;
    busy = true;
    createError = null;
    createNotice = null;
    const err = await createClan(clanName, clanTag);
    busy = false;
    if (err) {
      createError = err;
      return;
    }
    createNotice = `Клан «${clanName.trim()}» создан!`;
    clanName = "";
    clanTag = "";
  }

  async function submitInvite() {
    const nick = inviteNick.trim();
    if (!nick) return;
    await act(() => inviteToClan(nick));
    if (!createError) inviteNick = "";
  }

  async function sendMessage() {
    const text = message.trim();
    if (!text || busy) return;
    busy = true;
    const err = await sendChat(text);
    busy = false;
    if (err) {
      chatError = err;
      return;
    }
    chatError = null;
    message = "";
    queueMicrotask(() => {
      if (chatEl) chatEl.scrollTop = chatEl.scrollHeight;
    });
  }

  function switchRoom(room: ChatRoom) {
    if (room === "clan" && !myClan) return;
    void loadChat(room);
  }

  async function copyReferral() {
    const ok = await copyText(REFERRAL_URL);
    copyStatus = ok ? "Скопировано" : "Не удалось скопировать";
  }

  onMount(() => {
    void loadSocial();
    void loadChat("all");
    if (chatEl) chatEl.scrollTop = chatEl.scrollHeight;
    const timer = window.setInterval(() => void pollChat(), 3000);
    return () => window.clearInterval(timer);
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

  {#if !social.available && social.loaded}
    <p class="mb-3 shrink-0 rounded-xl border border-offline/30 bg-offline/10 px-4 py-2.5 text-xs text-offline" role="alert">
      Социалка недоступна: {social.error}
    </p>
  {/if}

  {#if tab === "my"}
    <div class="grid min-h-0 flex-1 grid-cols-[340px_1fr] gap-4">
      <!-- Левая карточка: мой клан или создание -->
      <div class="glass thin-scroll min-h-0 overflow-y-auto rounded-2xl p-5">
        {#if myClan}
          <div class="flex items-center gap-3">
            <div class="grid h-12 w-12 place-items-center rounded-xl bg-gradient-to-br from-ember-400 to-ember-600 text-sm font-extrabold text-white">
              [{myClan.tag}]
            </div>
            <div>
              <h2 class="text-base font-bold text-sand-50">{myClan.name}</h2>
              <p class="text-[11px] text-sand-500">Ваш ранг: {rankName(myClan.rank)}</p>
            </div>
          </div>
          <dl class="mt-4 space-y-1.5 text-xs text-sand-300">
            <div class="flex justify-between"><dt>Глава</dt><dd class="font-semibold text-sand-50">{leaderName}</dd></div>
            <div class="flex justify-between"><dt>Участники</dt><dd class="font-semibold text-sand-50">{myClan.members}</dd></div>
          </dl>

          {#if social.invites.length > 0}
            <div class="mt-4 border-t border-white/10 pt-3">
              <h3 class="text-xs font-semibold text-sand-300">Приглашения</h3>
              {#each social.invites as invite (invite.clanName)}
                <div class="mt-2 rounded-xl border border-ember-400/30 bg-coal-900/60 px-3 py-2">
                  <div class="text-xs font-semibold text-sand-50">[{invite.clanTag}] {invite.clanName}</div>
                  <div class="mt-1.5 flex gap-2">
                    <button
                      type="button"
                      onclick={() => void act(acceptClanInvite)}
                      class="rounded-lg bg-gradient-to-b from-amber-300 to-amber-500 px-3 py-1 text-xs font-bold text-amber-950 hover:brightness-105"
                    >
                      Принять
                    </button>
                    <button
                      type="button"
                      onclick={() => void act(declineClanInvite)}
                      class="rounded-lg bg-coal-800 px-3 py-1 text-xs font-semibold text-sand-200 hover:bg-coal-700"
                    >
                      Отклонить
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          {/if}

          <div class="mt-4 border-t border-white/10 pt-3">
            <h3 class="text-xs font-semibold text-sand-300">Состав ({social.members.length})</h3>
            <ul class="mt-2 space-y-1.5">
              {#each social.members as member (member.elyId)}
                <li class="flex items-center gap-2 rounded-lg bg-coal-800/50 px-2.5 py-1.5">
                  <span class="min-w-0 flex-1 truncate text-xs font-semibold text-sand-100">
                    {member.username}
                    {#if member.isLeader}<span class="text-[10px] font-bold text-ember-300">Глава</span>{/if}
                  </span>
                  <span class="shrink-0 text-[10px] text-sand-500">{rankName(member.rank)}</span>
                  {#if canManage && !member.isLeader && member.username.trim().toLowerCase() !== myNick}
                    <button
                      type="button"
                      onclick={() => void act(() => kickFromClan(member.elyId))}
                      class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-semibold text-sand-500 hover:bg-white/5 hover:text-offline"
                      title="Исключить из клана"
                    >
                      Кик
                    </button>
                  {/if}
                  {#if isLeader && !member.isLeader}
                    <button
                      type="button"
                      onclick={() => void act(() => setClanRank(member.elyId, member.rank >= 1 ? 0 : 1))}
                      class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-semibold text-sand-500 hover:bg-white/5 hover:text-ember-300"
                      title={member.rank >= 1 ? "Снять с куратора" : "Назначить куратором"}
                    >
                      {member.rank >= 1 ? "−ранг" : "+ранг"}
                    </button>
                  {/if}
                </li>
              {/each}
            </ul>
          </div>

          {#if canManage}
            <form
              class="mt-4 flex items-center gap-2"
              onsubmit={(event) => {
                event.preventDefault();
                void submitInvite();
              }}
            >
              <input
                bind:value={inviteNick}
                maxlength="16"
                placeholder="Пригласить по нику"
                aria-label="Ник игрока для приглашения в клан"
                class="glass-input min-w-0 flex-1 rounded-xl px-3 py-2 text-xs text-sand-50 placeholder:text-sand-500/60"
              />
              <button
                type="submit"
                class="shrink-0 rounded-xl bg-coal-700 px-3 py-2 text-xs font-semibold text-sand-100 hover:bg-coal-600"
              >
                Позвать
              </button>
            </form>
          {/if}

          {#if error || createError}
            <p class="mt-2 rounded-lg border border-offline/30 bg-offline/10 px-3 py-2 text-[11px] text-offline" role="alert">
              {createError ?? error}
            </p>
          {/if}

          <button
            type="button"
            onclick={() => void act(leaveClan)}
            class="mt-4 w-full rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-200 hover:bg-coal-700 hover:text-sand-50"
          >
            Выйти из клана
          </button>
        {:else}
          <h2 class="text-sm font-bold text-sand-50">Создать клан</h2>
          <p class="mt-1.5 text-xs leading-relaxed text-sand-400">
            Создание клана бесплатное. Тег клана станет префиксом в чате и на сервере. В клан вступают только по
            приглашению — позовите друзей по ссылке или нику.
          </p>

          <form
            class="mt-3 space-y-2.5"
            onsubmit={(event) => {
              event.preventDefault();
              void submitCreateClan();
            }}
          >
            <div>
              <label for="clan-name" class="mb-1 block text-[11px] font-semibold text-sand-300">Название клана (3–32)</label>
              <input
                id="clan-name"
                bind:value={clanName}
                maxlength="32"
                placeholder="Например, Пепелище"
                class="glass-input w-full rounded-xl px-3.5 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
              />
            </div>
            <div>
              <label for="clan-tag" class="mb-1 block text-[11px] font-semibold text-sand-300">Тег (2–6 символов)</label>
              <input
                id="clan-tag"
                bind:value={clanTag}
                maxlength="6"
                placeholder="FEN"
                class="glass-input w-full rounded-xl px-3.5 py-2.5 text-sm text-sand-50 uppercase placeholder:text-sand-500/60"
              />
            </div>
            <button
              type="submit"
              disabled={busy}
              class="w-full rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-not-allowed disabled:opacity-50"
            >
              Создать клан
            </button>
          </form>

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
              Друг засчитывается, когда регистрируется по вашей ссылке. В клан уже можно позвать по нику — кнопка
              «Позвать» появится, когда клан будет создан.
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

      <!-- Чат: общий и клановый -->
      <div class="glass flex min-h-0 flex-col rounded-2xl p-4">
        <div class="mb-2 flex shrink-0 items-center gap-2">
          <button
            type="button"
            onclick={() => switchRoom("all")}
            class="rounded-lg border px-3 py-1 text-xs font-semibold transition-colors {social.chatRoom === "all"
              ? "border-ember-400/50 bg-coal-700 text-ember-200"
              : "border-white/10 bg-coal-800 text-sand-300 hover:text-sand-50"}"
          >
            Общий
          </button>
          <button
            type="button"
            disabled={!myClan}
            onclick={() => switchRoom("clan")}
            class="rounded-lg border px-3 py-1 text-xs font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-40 {social.chatRoom === "clan"
              ? "border-ember-400/50 bg-coal-700 text-ember-200"
              : "border-white/10 bg-coal-800 text-sand-300 hover:text-sand-50"}"
            title={myClan ? "Клановый чат" : "Клановый чат — только для участников клана"}
          >
            Клановый
          </button>
        </div>
        <div bind:this={chatEl} class="thin-scroll min-h-0 flex-1 space-y-3 overflow-y-auto pr-1">
          {#each social.messages as item (item.id)}
            <div class="flex gap-2.5">
              <div class="grid h-8 w-8 shrink-0 place-items-center rounded-lg bg-gradient-to-br from-coal-600 to-coal-700 text-xs font-bold text-ember-300">
                {item.username.slice(0, 1).toUpperCase()}
              </div>
              <div class="min-w-0">
                <div class="flex flex-wrap items-baseline gap-2">
                  {#if item.tag}<span class="text-[10px] font-bold text-ember-300">[{item.tag}]</span>{/if}
                  <span class="text-xs font-bold {item.me ? "text-ember-200" : "text-sand-50"}">{item.username}</span>
                  <span class="text-[10px] text-sand-500">{fmtTime(item.created)}</span>
                </div>
                <p class="text-sm break-words text-sand-200">{item.text}</p>
              </div>
            </div>
          {/each}
          {#if social.messages.length === 0}
            <p class="pt-4 text-center text-xs text-sand-500">
              {social.chatRoom === "clan" ? "В клановом чате пока тихо." : "Напишите первым — сообщение увидят все."}
            </p>
          {/if}
        </div>
        {#if chatError}
          <p class="mt-2 shrink-0 text-[11px] text-offline" role="alert">{chatError}</p>
        {/if}
        <form
          class="mt-3 flex shrink-0 items-center gap-2"
          onsubmit={(event) => {
            event.preventDefault();
            void sendMessage();
          }}
        >
          <input
            bind:value={message}
            maxlength="300"
            placeholder="Сообщение"
            aria-label="Сообщение в чат"
            class="glass-input min-w-0 flex-1 rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
          />
          <button
            type="submit"
            disabled={busy}
            class="shrink-0 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-not-allowed disabled:opacity-50"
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
          placeholder="Поиск по названию или тегу"
          class="glass-input min-w-0 flex-1 rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
        />
        <span class="shrink-0 text-xs text-sand-500">Кланов: {filteredClans.length}</span>
      </div>

      <div class="grid shrink-0 grid-cols-[28px_minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)_96px] items-center gap-2 px-3 pb-2 text-[11px] font-semibold text-sand-500">
        <span>№</span>
        <span>Клан</span>
        <span>Тег</span>
        <span class="text-right">Участники</span>
        <span></span>
      </div>

      <div class="thin-scroll min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
        {#each filteredClans as clan, i (clan.id)}
          <div class="grid grid-cols-[28px_minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)_96px] items-center gap-2 rounded-xl border border-white/5 bg-coal-800/50 px-3 py-2.5">
            <span class="text-xs font-bold text-sand-500">{i + 1}</span>
            <div class="flex min-w-0 items-center gap-2.5">
              <span class="grid h-8 w-8 shrink-0 place-items-center rounded-lg bg-coal-700 text-[10px] font-bold text-ember-300">[{clan.tag}]</span>
              <div class="min-w-0">
                <div class="truncate text-sm font-bold text-sand-50">{clan.name}</div>
              </div>
            </div>
            <span class="text-xs text-sand-200">[{clan.tag}]</span>
            <span class="text-right text-xs text-sand-200 tabular-nums">{clan.members}</span>
            {#if clan.joined}
              <span class="justify-self-end rounded-lg bg-coal-700 px-2 py-1 text-[11px] font-semibold text-online">вы в клане</span>
            {/if}
          </div>
        {/each}
        {#if filteredClans.length === 0}
          {#if query.trim()}
            <p class="py-8 text-center text-sm text-sand-500">Кланы по запросу не найдены.</p>
          {:else}
            <p class="py-8 text-center text-sm text-sand-500">
              Пока кланов нет. Создайте первый на вкладке «Мой клан» — это бесплатно.
            </p>
          {/if}
        {/if}
      </div>

      <p class="mt-3 shrink-0 text-[11px] leading-relaxed text-sand-500">
        В клан вступают по приглашению: глава или куратор зовёт игрока по нику. Тег клана — это префикс в чате, на
        сервере (TAB) и в лаунчере.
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