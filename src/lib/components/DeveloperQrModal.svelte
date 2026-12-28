<script lang="ts">
  // «Написать разработчику»: QR-код Telegram-контакта проекта.
  // QR рисуется на canvas локально (пакет qrcode) — работает офлайн.
  // Рядом — ссылка и кнопка «Открыть в Telegram».
  import { onMount } from "svelte";
  import QRCode from "qrcode";
  import { nav } from "#lib/stores/nav.svelte.ts";
  import { openExternal } from "#lib/utils/platform.ts";
  import { DEVELOPER_URL } from "#lib/data/social.ts";

  let canvas: HTMLCanvasElement | undefined = $state();
  let error = $state<string | null>(null);

  function close() {
    nav.developerQrOpen = false;
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
    }
  }

  onMount(() => {
    if (!canvas) return;
    QRCode.toCanvas(canvas, DEVELOPER_URL, {
      width: 240,
      margin: 1,
      color: { dark: "#1d1813", light: "#f5ead8" },
    })
      .then(() => {
        error = null;
      })
      .catch((err) => {
        error = String(err);
      });
  });
</script>

<svelte:window onkeydown={onKeyDown} />

<div
  class="fixed inset-0 z-[90] flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
  role="presentation"
  onclick={(event) => {
    if (event.target === event.currentTarget) close();
  }}
>
  <div role="dialog" aria-modal="true" aria-labelledby="dev-qr-title" class="glass w-full max-w-sm rounded-2xl p-6 text-center shadow-2xl">
    <h2 id="dev-qr-title" class="text-xl font-bold text-sand-50">Написать разработчику</h2>
    <p class="mt-1 text-xs leading-relaxed text-sand-500">
      Наведите камеру телефона — откроется Telegram-чат проекта FenixCraft.
    </p>

    <div class="mt-5 grid place-items-center rounded-2xl border border-white/10 bg-sand-100 p-4">
      {#if error}
        <p class="px-4 py-10 text-xs text-coal-800">Не удалось построить QR: {error}</p>
      {:else}
        <canvas bind:this={canvas} class="h-60 w-60" aria-label="QR-код Telegram-чата FenixCraft"></canvas>
      {/if}
    </div>

    <p class="mt-3 font-mono text-[11px] break-all text-sand-500">{DEVELOPER_URL}</p>

    <div class="mt-4 flex items-center justify-center gap-2">
      <button
        type="button"
        onclick={() => openExternal(DEVELOPER_URL)}
        class="ember-glow rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-2.5 text-sm font-bold text-white transition hover:brightness-110"
      >
        Открыть в Telegram
      </button>
      <button
        type="button"
        onclick={close}
        class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-300 hover:bg-coal-700 hover:text-sand-50"
      >
        Закрыть
      </button>
    </div>
  </div>
</div>