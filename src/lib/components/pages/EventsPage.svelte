<script lang="ts">
  // Раздел «Ивенты»: карточки активных ивентов с бэкенда (картинка, описание,
  // награда) и запись/отмена записи. Демо-галерея работ заменена живыми данными.
  import { onMount } from "svelte";
  import {
    events,
    loadEvents,
    loadWins,
    joinEvent,
    leaveEvent,
    type ServerEvent,
  } from "#lib/stores/events.svelte.ts";
  import { journalInfo } from "#lib/stores/journal.svelte.ts";

  const fallbackImage = "/img/hero-background.webp";

  let notice = $state<string | null>(null);
  /** id ивента, с которым сейчас выполняется запрос (блокировка кнопки). */
  let pendingId = $state<number | null>(null);

  onMount(() => {
    void loadEvents();
    void loadWins();
  });

  /** Человекочитаемое имя предмета: minecraft:diamond -> diamond. */
  function itemLabel(item: string): string {
    return item.includes(":") ? item.split(":").pop()! : item;
  }

  async function toggle(event: ServerEvent) {
    if (pendingId !== null) return;
    pendingId = event.id;
    notice = null;
    const error = event.joined ? await leaveEvent(event.id) : await joinEvent(event.id);
    pendingId = null;
    if (error) {
      notice = error;
      journalInfo("events", `Не удалось ${event.joined ? "выйти" : "записаться"}: ${error}`);
    }
  }
</script>

<section class="flex min-h-0 flex-1 flex-col px-8 pt-2 pb-3">
  <h1 class="mb-3 shrink-0 text-3xl font-extrabold text-sand-50">Ивенты</h1>

  {#if notice}
    <p
      class="mb-3 shrink-0 rounded-xl border border-ember-400/30 bg-ember-500/10 px-3 py-2 text-xs text-ember-200"
      role="status"
    >
      {notice}
    </p>
  {/if}

  <div class="thin-scroll min-h-0 flex-1 overflow-y-auto pr-1">
    {#if !events.loaded}
      <p class="text-sm text-sand-500">Загружаем ивенты…</p>
    {:else if events.events.length === 0}
      <div class="glass rounded-2xl p-6 text-center">
        <p class="text-sm font-bold text-sand-50">Сейчас нет активных ивентов</p>
        <p class="mt-1 text-xs text-sand-500">Загляните позже — администрация что-нибудь придумает.</p>
      </div>
    {:else}
      <div class="grid grid-cols-1 gap-4 lg:grid-cols-2 2xl:grid-cols-3">
        {#each events.events as event (event.id)}
          <article class="glass glass-hover flex flex-col overflow-hidden rounded-2xl">
            <!-- Картинка ивента -->
            <img
              src={event.imageUrl || fallbackImage}
              alt=""
              class="h-36 w-full object-cover"
              loading="lazy"
              draggable="false"
              onerror={(e) => {
                const img = e.currentTarget as HTMLImageElement;
                if (img.src !== new URL(fallbackImage, location.origin).href) img.src = fallbackImage;
              }}
            />

            <div class="flex min-h-0 flex-1 flex-col p-4">
              {#if event.subtitle}
                <span
                  class="inline-block w-fit rounded-md bg-gradient-to-r from-amber-300 to-amber-500 px-2 py-0.5 text-[10px] font-black tracking-wide text-amber-950 uppercase"
                >
                  {event.subtitle}
                </span>
              {/if}
              <h2 class="font-display mt-2 text-lg leading-tight font-extrabold text-sand-50">
                {event.title}
              </h2>
              <p class="mt-2 line-clamp-3 text-xs leading-relaxed text-sand-300">{event.text}</p>

              <!-- Награда -->
              <div class="mt-3 flex flex-wrap items-center gap-2">
                {#if event.prize_coins > 0}
                  <span
                    class="flex items-center gap-1.5 rounded-xl border border-white/10 bg-coal-800/70 px-2.5 py-1.5 text-xs font-bold text-amber-300"
                  >
                    🪙 {event.prize_coins} монет
                  </span>
                {/if}
                {#if event.prize_item}
                  <span
                    class="flex items-center gap-1.5 rounded-xl border border-white/10 bg-coal-800/70 px-2.5 py-1.5 text-xs font-bold text-sand-100"
                  >
                    🎁 {itemLabel(event.prize_item)}{event.prize_qty > 1 ? ` ×${event.prize_qty}` : ""}
                  </span>
                {/if}
              </div>

              <div class="mt-auto flex items-center justify-between gap-3 pt-3">
                <span class="text-[11px] text-sand-500">Участников: {event.participants}</span>
                <button
                  type="button"
                  onclick={() => toggle(event)}
                  disabled={pendingId !== null}
                  class={event.joined
                    ? "rounded-xl border border-white/15 px-4 py-2 text-xs font-bold text-sand-200 transition hover:border-ember-400/50 hover:text-ember-200 disabled:opacity-50"
                    : "rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2 text-xs font-bold text-amber-950 transition hover:brightness-105 disabled:opacity-50"}
                >
                  {event.joined ? "Вы участвуете — выйти" : "Участвовать"}
                </button>
              </div>
            </div>
          </article>
        {/each}
      </div>
    {/if}

    <!-- История призов: что админ выдал за выполненные ивенты -->
    {#if events.wins.length > 0}
      <div class="glass mt-4 rounded-2xl p-4">
        <h2 class="text-sm font-bold text-sand-50">Ваши призы за ивенты</h2>
        <ul class="mt-2 space-y-1.5">
          {#each events.wins as win, idx (win.eventId + "-" + idx)}
            <li
              class="flex items-center justify-between gap-3 rounded-xl border border-white/10 bg-coal-800/70 px-3 py-2 text-xs"
            >
              <span class="font-semibold text-sand-100">{win.title}</span>
              <span class="flex items-center gap-2 text-sand-300">
                {#if win.coins > 0}🪙 {win.coins}{/if}
                {#if win.item}
                  🎁 {itemLabel(win.item)}{win.qty > 1 ? ` ×${win.qty}` : ""}
                {/if}
                {#if win.itemGiven}
                  <span class="font-bold text-emerald-300">выдано</span>
                {/if}
              </span>
            </li>
          {/each}
        </ul>
      </div>
    {/if}
  </div>
</section>