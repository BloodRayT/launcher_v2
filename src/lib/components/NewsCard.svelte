<script module lang="ts">
  export interface NewsItem {
    tag: string;
    title: string;
    text: string;
    date: string;
    image: string;
    url: string;
  }
</script>

<script lang="ts">
  // Новость со стены ВК (формат бекенда: tag/title/text/date/image/url).
  // Карточка в ленте: картинка сверху, бейдж с колокольчиком и датой, заголовок,
  // краткий текст; клик открывает отдельное окно с полным текстом.
  import { openExternal } from "#lib/utils/platform.ts";

  let { item } = $props();

  let detailOpen = $state(false);

  const fallbackImage = "/img/hero-background.webp";

  // Цвет акцента по категории (стиль Texel): обновление — зелёный, ивент — сиреневый, новость — жёлтый.
  const tagLower = $derived(item.tag.toLowerCase());
  const accent = $derived(
    tagLower.includes("обновл") || tagLower.includes("update")
      ? "#9ee6a8"
      : tagLower.includes("ивент") || tagLower.includes("event")
        ? "#e9a8ff"
        : "#ffd166",
  );
  const label = $derived(tagLower === "vk.ru/fenixcraft" ? "ВК" : item.tag || "Новость");

  function openVk() {
    if (item.url) void openExternal(item.url);
  }

  function onImgError(event: Event) {
    const img = event.currentTarget as HTMLImageElement;
    if (img.src !== new URL(fallbackImage, location.origin).href) img.src = fallbackImage;
  }

  function onKey(event: KeyboardEvent) {
    if (detailOpen && event.key === "Escape") detailOpen = false;
  }
</script>

<svelte:window onkeydown={onKey} />

<article class="overflow-hidden rounded-2xl border border-white/5 bg-coal-900/70 transition-colors hover:border-white/15">
  <!-- Карточка: картинка сверху + бейдж/дата + заголовок + краткий текст; клик открывает окно новости -->
  <button type="button" class="block w-full cursor-pointer text-left" onclick={() => (detailOpen = true)} aria-haspopup="dialog">
    <div class="p-2 pb-0">
      <img
        src={item.image || fallbackImage}
        alt=""
        class="h-36 w-full rounded-xl object-cover"
        loading="lazy"
        draggable="false"
        onerror={onImgError}
      />
    </div>
    <div class="px-4 py-3.5">
      <div class="flex items-center gap-2.5">
        <span
          class="inline-flex items-center gap-1 rounded-lg border px-2 py-0.5 text-[10px] font-bold tracking-wide uppercase"
          style="border-color: {accent}66; background: {accent}1a; color: {accent};"
        >
          <svg viewBox="0 0 24 24" class="h-3 w-3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9" />
            <path d="M10.3 21a1.94 1.94 0 0 0 3.4 0" />
          </svg>
          {label}
        </span>
        {#if item.date}
          <span class="text-[11px] text-sand-500">{item.date}</span>
        {/if}
      </div>
      <h3 class="mt-2 text-[17px] font-bold text-sand-50">{item.title}</h3>
      {#if item.text}
        <p class="mt-1 line-clamp-2 text-xs leading-relaxed text-sand-300">{item.text}</p>
      {/if}
    </div>
  </button>
</article>

<!-- Отдельное окно новости -->
{#if detailOpen}
  <div
    class="fixed inset-0 z-[85] flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
    role="presentation"
    onclick={(event) => {
      if (event.target === event.currentTarget) detailOpen = false;
    }}
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="news-detail-title"
      class="glass relative flex max-h-[85vh] w-full max-w-[560px] flex-col overflow-hidden rounded-2xl shadow-2xl"
    >
      <button
        type="button"
        onclick={() => (detailOpen = false)}
        aria-label="Закрыть"
        class="absolute top-4 right-4 grid h-8 w-8 place-items-center rounded-lg text-sand-300 transition-colors hover:bg-white/10 hover:text-sand-50"
      >
        <svg viewBox="0 0 24 24" class="h-4 w-4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
          <path d="M12 5v14M5 12h14" />
        </svg>
      </button>
      <div class="thin-scroll min-h-0 flex-1 overflow-y-auto p-6">
        <h2 id="news-detail-title" class="pr-10 text-[22px] leading-snug font-extrabold text-sand-50">{item.title}</h2>
        <div class="mt-3 flex items-center gap-2.5">
          <span class="rounded-lg px-2.5 py-1 text-[11px] font-bold capitalize" style="background: {accent}; color: #17130f;">{label}</span>
          {#if item.date}
            <span class="text-[12px] text-sand-400">{item.date}</span>
          {/if}
        </div>
        {#if item.text}
          <p class="mt-4 text-[15px] leading-relaxed whitespace-pre-line text-sand-100 select-text">{item.text}</p>
        {/if}
        <div class="mt-6 flex flex-wrap items-center gap-2.5">
          <button
            type="button"
            onclick={() => (detailOpen = false)}
            class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105"
          >
            Закрыть
          </button>
          {#if item.url}
            <button
              type="button"
              onclick={openVk}
              class="rounded-xl bg-coal-800 px-5 py-2.5 text-sm font-bold text-sand-100 transition-colors hover:bg-coal-700"
            >
              Открыть в ВК
            </button>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}
