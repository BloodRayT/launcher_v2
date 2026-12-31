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
  // Три состояния: свёрнутый список (короткая карточка) → разворот (картинка + полный текст)
  // → подробный view (модалка с кнопкой «Открыть в ВК»).
  // Клик по свёрнутой карточке разворачивает её; «Подробнее» открывает модалку.
  import { openExternal } from "#lib/utils/platform.ts";

  let { item } = $props();

  let expanded = $state(false);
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

  function toggle() {
    expanded = !expanded;
  }

  function openVk() {
    if (item.url) void openExternal(item.url);
  }

  function onImgError(event: Event) {
    const img = event.currentTarget as HTMLImageElement;
    if (img.src !== new URL(fallbackImage, location.origin).href) img.src = fallbackImage;
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<article
  class="overflow-hidden rounded-xl border border-white/5 bg-coal-900/70 transition-colors hover:border-white/15"
  style="border-top: 3px solid {accent};"
>
  <!-- Свёрнутый вид: клик разворачивает карточку -->
  <button type="button" class="block w-full cursor-pointer px-4 py-3 text-left" onclick={toggle} aria-expanded={expanded}>
    <div class="flex items-center gap-2.5">
      <span class="rounded-md px-2 py-0.5 text-[10px] font-bold" style="background: {accent}22; color: {accent};">{label}</span>
      {#if item.date}
        <span class="text-[11px] text-sand-500">{item.date}</span>
      {/if}
    </div>
    <h3 class="mt-1.5 text-[15px] font-bold text-sand-50">{item.title}</h3>
    <p class="mt-1 text-xs leading-relaxed text-sand-300 {expanded ? '' : 'line-clamp-2'}">{item.text}</p>
    {#if !expanded}
      <span class="mt-1.5 block text-[10px] font-semibold text-sand-500">Нажмите, чтобы развернуть</span>
    {/if}
  </button>

  <!-- Развёрнутый вид: картинка + полный текст + кнопки -->
  {#if expanded}
    <div class="px-4 pb-4">
      <img
        src={item.image || fallbackImage}
        alt=""
        class="h-36 w-full rounded-lg object-cover"
        loading="lazy"
        draggable="false"
        onerror={onImgError}
      />
      <div class="mt-3 flex items-center gap-2">
        <button
          type="button"
          onclick={() => (detailOpen = true)}
          class="rounded-lg bg-gradient-to-b from-amber-300 to-amber-500 px-3.5 py-1.5 text-[11px] font-bold text-amber-950 transition hover:brightness-105"
        >
          Подробнее
        </button>
        <button
          type="button"
          onclick={toggle}
          class="rounded-lg bg-coal-800 px-3.5 py-1.5 text-[11px] font-bold text-sand-100 transition-colors hover:bg-coal-700"
        >
          Свернуть
        </button>
      </div>
    </div>
  {/if}
</article>

<!-- Подробный view новости -->
{#if detailOpen}
  <div
    class="fixed inset-0 z-[85] flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
    role="presentation"
    onclick={(event) => {
      if (event.target === event.currentTarget) detailOpen = false;
    }}
    onkeydown={(event) => {
      if (event.key === "Escape") detailOpen = false;
    }}
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="news-detail-title"
      class="glass flex max-h-[85vh] w-full max-w-[640px] flex-col overflow-hidden rounded-2xl shadow-2xl"
    >
      <img
        src={item.image || fallbackImage}
        alt=""
        class="h-44 w-full shrink-0 object-cover"
        draggable="false"
        onerror={onImgError}
      />
      <div class="thin-scroll min-h-0 flex-1 overflow-y-auto p-5">
        <div class="flex items-center gap-2.5">
          <span class="rounded-md px-2 py-0.5 text-[10px] font-bold" style="background: {accent}22; color: {accent};">{label}</span>
          {#if item.date}
            <span class="text-[11px] text-sand-500">{item.date}</span>
          {/if}
        </div>
        <h2 id="news-detail-title" class="mt-2 text-xl font-extrabold text-sand-50">{item.title}</h2>
        <p class="mt-3 text-sm leading-relaxed whitespace-pre-line text-sand-200 select-text">{item.text}</p>
      </div>
      <div class="flex shrink-0 items-center justify-end gap-2.5 border-t border-white/10 p-4">
        {#if item.url}
          <button
            type="button"
            onclick={openVk}
            class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105"
          >
            Открыть в ВК
          </button>
        {/if}
        <button
          type="button"
          onclick={() => (detailOpen = false)}
          class="rounded-xl bg-coal-800 px-5 py-2.5 text-sm font-bold text-sand-100 transition-colors hover:bg-coal-700"
        >
          Закрыть
        </button>
      </div>
    </div>
  </div>
{/if}