<script lang="ts">
  // Раздел «Ивенты»: карточка активного ивента и галерея работ участников.
  import { EVENT_WORKS } from "#lib/data/catalog.ts";
  import { journalInfo } from "#lib/stores/journal.svelte.ts";

  let notice = $state<string | null>(null);

  function addWork() {
    notice = "Загрузка работ появится после подключения бэкенда ивентов (net::api).";
    journalInfo("events", "Нажата кнопка «Добавить работу» (загрузка работ ещё не подключена)");
  }
</script>

<section class="flex min-h-0 flex-1 flex-col px-8 pt-2 pb-3">
  <h1 class="mb-3 shrink-0 text-3xl font-extrabold text-sand-50">Ивенты</h1>

  <div class="grid min-h-0 flex-1 grid-cols-[330px_1fr] gap-4">
    <!-- Карточка ивента -->
    <div class="glass thin-scroll min-h-0 overflow-y-auto rounded-2xl p-5">
      <span class="inline-block rounded-md bg-gradient-to-r from-amber-300 to-amber-500 px-2 py-0.5 text-[10px] font-black tracking-wide text-amber-950 uppercase">
        Зимний ивент
      </span>
      <h2 class="font-display mt-3 text-2xl leading-tight font-extrabold text-sand-50">Зимняя мастерская Феникса</h2>
      <p class="mt-2 text-sm font-bold text-amber-400">🏆 5000 монет</p>
      <p class="text-[11px] text-sand-500">призовой фонд — 15 победителей</p>

      <p class="mt-4 text-xs leading-relaxed text-sand-200">
        Постройте в Minecraft зимнюю мастерскую Феникса и пришлите её фото! Лучшие постройки получат награду.
      </p>

      <h3 class="mt-4 text-xs font-bold text-sand-50">Как участвовать:</h3>
      <ol class="mt-1.5 list-decimal space-y-1 pl-4 text-[11px] leading-relaxed text-sand-300">
        <li>Постройте зимнюю мастерскую в любом мире и режиме. Добавьте, что хотите: ёлку, снег, подарки, огни.</li>
        <li>Сделайте скриншоты на компьютере (F2) или телефоне.</li>
        <li>Откройте «Ивенты» в лаунчере и нажмите «Добавить работу».</li>
        <li>Выберите файлы (до 5 фото: снаружи, внутри, днём и ночью).</li>
        <li>Нажмите на фото, которое будет на плитке, и отправьте работу.</li>
      </ol>
      <p class="mt-2 text-[11px] text-sand-400">Пока идёт приём, фото можно добавить или убрать.</p>

      <h3 class="mt-4 text-xs font-bold text-sand-50">Правила:</h3>
      <ul class="mt-1.5 list-disc space-y-1 pl-4 text-[11px] leading-relaxed text-sand-300">
        <li>моды можно использовать, чтобы постройка вышла красивее;</li>
        <li>стройте сами, чужие картинки из интернета не принимаются;</li>
        <li>один игрок — одна работа;</li>
        <li>всего 50 мест, кто первый, тот и занял.</li>
      </ul>

      <p class="mt-3 text-[11px] leading-relaxed text-sand-300">
        Приём работ — до 31 декабря, 17:00 по Москве. Мы выберем 15 лучших построек, и каждый из 15 победителей получит 5000
        монет.
      </p>

      <h3 class="mt-4 text-xs font-bold text-sand-50">Награды</h3>
      <div class="mt-2 flex items-center gap-3 rounded-xl border border-white/10 bg-coal-800/70 px-3 py-2.5">
        <span class="grid h-9 w-9 place-items-center rounded-full bg-gradient-to-br from-amber-200 to-amber-500 text-sm font-black text-amber-950" aria-hidden="true">F</span>
        <div>
          <div class="text-sm font-bold text-sand-50">5000 монет</div>
          <div class="text-[11px] text-sand-500">Валюта</div>
        </div>
      </div>
      <p class="mt-3 text-[11px] text-sand-500">Победителей: 15 · Мест: 38 из 50 · Приём работ открыт</p>
    </div>

    <!-- Работы -->
    <div class="flex min-h-0 flex-col">
      <div class="mb-2.5 flex shrink-0 items-center justify-between gap-3">
        <h2 class="text-xl font-bold text-sand-50">Работы</h2>
        <button
          type="button"
          onclick={addWork}
          class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2 text-xs font-bold text-amber-950 transition hover:brightness-105"
        >
          Добавить работу
        </button>
      </div>
      {#if notice}
        <p class="mb-2 shrink-0 rounded-xl border border-ember-400/30 bg-ember-500/10 px-3 py-2 text-xs text-ember-200" role="status">
          {notice}
        </p>
      {/if}
      <div class="thin-scroll min-h-0 flex-1 overflow-y-auto pr-1">
        <div class="grid grid-cols-2 gap-3 xl:grid-cols-3">
          {#each EVENT_WORKS as work (work.id)}
            <div class="glass glass-hover overflow-hidden rounded-2xl p-2">
              <div class="relative h-28 overflow-hidden rounded-xl" style="background: {work.style}">
                <div class="absolute inset-x-0 bottom-0 flex items-center justify-between bg-gradient-to-t from-black/75 to-transparent px-3 pt-6 pb-2 text-[11px] font-semibold text-sand-50">
                  <span class="truncate">🏆 {work.author}</span>
                  <span class="shrink-0 text-sand-300">{work.photos} фото</span>
                </div>
              </div>
            </div>
          {/each}
        </div>
      </div>
    </div>
  </div>
</section>
