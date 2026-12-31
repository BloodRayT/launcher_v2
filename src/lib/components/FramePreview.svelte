<script lang="ts">
  // Превью аватара в рамке: если у рамки есть картинка (пиксель-оверлей 1024x1024
  // с прозрачным отверстием ~60%), рисуем картинку, иначе — градиентное кольцо.
  import type { ShopItem } from "#lib/data/catalog.ts";

  let {
    frame,
    avatarImage,
    letter,
    size = 96,
    glow = false,
  }: {
    frame: ShopItem;
    avatarImage: string | null;
    letter: string;
    /** Внешний размер в px. */
    size?: number;
    /** Оранжевое свечение, как у большого превью профиля. */
    glow?: boolean;
  } = $props();

  // Отверстие в рамке занимает ~48–70% канваса; берём середину.
  // Аватар и рамка квадратные: картинка рамки ложится поверх аватарки по всей области.
  const inner = $derived(Math.round(size * 0.6));
  const fontSize = $derived(Math.round(inner * 0.45));
</script>

{#if frame.image}
  <span class="relative inline-block shrink-0" style="width: {size}px; height: {size}px; {glow ? "filter: drop-shadow(0 0 14px rgb(244 89 10 / 0.35));" : ""}">
    {#if avatarImage}
      <img
        src={avatarImage}
        alt=""
        draggable="false"
        class="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 bg-coal-800 object-cover [image-rendering:pixelated]"
        style="width: {inner}px; height: {inner}px"
      />
    {:else}
      <span
        class="font-display absolute top-1/2 left-1/2 grid -translate-x-1/2 -translate-y-1/2 place-items-center bg-coal-800 font-extrabold text-white"
        style="width: {inner}px; height: {inner}px; font-size: {fontSize}px"
        >{letter}</span
      >
    {/if}
    <!-- Рамка поверх аватарки: пиксель-оверлей ложится на края аватара. -->
    <img src={frame.image} alt="" draggable="false" class="absolute inset-0 h-full w-full [image-rendering:pixelated]" />
  </span>
{:else}
  <span
    class="inline-block shrink-0 p-1"
    style="background-image: {frame.style}; width: {size}px; height: {size}px; {glow ? "box-shadow: 0 0 22px rgb(244 89 10 / 0.3);" : ""}"
  >
    {#if avatarImage}
      <img src={avatarImage} alt="" class="h-full w-full bg-coal-800 object-cover [image-rendering:pixelated]" />
    {:else}
      <span
        class="font-display grid h-full w-full place-items-center bg-coal-800 font-extrabold text-white"
        style="font-size: {fontSize}px"
        >{letter}</span
      >
    {/if}
  </span>
{/if}