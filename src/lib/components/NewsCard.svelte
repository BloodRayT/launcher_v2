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
  // Карточка новости со стены ВК (формат бекенда: tag/title/text/date/image/url).
  // Клик открывает пост ВК через openExternal. Картинка — прямая ссылка из поста,
  // если её нет — запасной фон лаунчера.
  import { openExternal } from "#lib/utils/platform.ts";

  let { item } = $props();

  const fallbackImage = "/img/hero-background.webp";

  // Иконки бейджей: мегафон / кубок / колокол (как в 05-news-badges.webp)
  const badgeIcons: Record<string, string> = {
    update: "M9 3.5L4.5 6.2h-2v3.6h2L9 12.5v-9zM4.8 10v3.2h2.2",
    event:
      "M5.2 2.8h5.6v3.1a2.8 2.8 0 01-5.6 0V2.8zM5.2 3.8H3.4a1.7 1.7 0 001.8 2.9M10.8 3.8h1.8a1.7 1.7 0 01-1.8 2.9M8 8.7v3M5.8 13.2h4.4",
    news: "M8 2.2a3.9 3.9 0 00-3.9 3.9v2.8L2.6 11h10.8L11.9 8.9V6.1A3.9 3.9 0 008 2.2zM6.6 12.8a1.4 1.4 0 002.8 0",
  };

  const tagLower = $derived(item.tag.toLowerCase());
  const iconKind = $derived(tagLower.includes("обновл") || tagLower.includes("update")
    ? "update"
    : tagLower.includes("ивент") || tagLower.includes("event")
      ? "event"
      : "news");
  const label = $derived(tagLower === "vk.ru/fenixcraft" ? "ВК" : item.tag || "Новость");

  function open() {
    if (item.url) void openExternal(item.url);
  }
</script>

<!-- Карточка кликабельна целиком: role="button" + Enter/Space на article. -->
<!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role -->
<article
  class="cursor-pointer overflow-hidden rounded-xl border border-white/5 bg-coal-800 transition-colors hover:border-ember-400/40"
  onclick={open}
  onkeydown={(event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      open();
    }
  }}
  role="button"
  tabindex="0"
  aria-label={item.title}
>
  <!-- Картинка новости: прямая ссылка из ВК или запасной фон -->
  <img
    src={item.image || fallbackImage}
    alt=""
    class="h-28 w-full object-cover"
    loading="lazy"
    draggable="false"
    onerror={(event) => {
      const img = event.currentTarget as HTMLImageElement;
      if (img.src !== new URL(fallbackImage, location.origin).href) img.src = fallbackImage;
    }}
  />

  <div class="p-4">
    <!-- Бейдж типа + дата -->
    <div class="mb-2 flex items-center gap-2.5">
      <span
        class="ember-frame flex items-center gap-1.5 rounded-lg border border-ember-500/50 bg-[#3a332b] px-2.5 py-1 text-[11px] font-bold text-white"
      >
        <svg
          class="h-3.5 w-3.5 text-ember-400"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.4"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d={badgeIcons[iconKind] ?? badgeIcons.news} />
        </svg>
        {label}
      </span>
      {#if item.date}
        <span class="text-[11px] text-sand-500">{item.date}</span>
      {/if}
    </div>

    <h3 class="mb-1 text-[15px] font-bold text-sand-50">{item.title}</h3>
    <p class="line-clamp-2 text-xs leading-relaxed text-sand-300">{item.text}</p>
  </div>
</article>