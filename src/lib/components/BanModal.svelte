<script lang="ts">
  // Полная блокировка лаунчера при бане: экран затемняется, появляется окно
  // «Вас забанили!» со сроком, QR-кодом для связи и кнопкой «Закрыть» —
  // единственный выход (выход из приложения). Окно не закрывается кликом мимо,
  // Escape или кнопкой назад — при следующем запуске проверка бана повторится
  // (check_access) и окно снова заблокирует доступ.
  // QR-код контактов рисуется локально на canvas (пакет qrcode) — работает офлайн.
  import { onMount } from "svelte";
  import QRCode from "qrcode";
  import { invoke } from "@tauri-apps/api/core";
  import { openExternal } from "#lib/utils/platform.ts";
  import { DEVELOPER_URL } from "#lib/data/social.ts";
  import { ban, banExpiryText } from "#lib/stores/ban.svelte.ts";
  import { journalInfo } from "#lib/stores/journal.svelte.ts";

  let canvas: HTMLCanvasElement | undefined = $state();
  let qrError = $state<string | null>(null);

  onMount(() => {
    if (!canvas) return;
    QRCode.toCanvas(canvas, DEVELOPER_URL, {
      width: 180,
      margin: 1,
      color: { dark: "#1d1813", light: "#f5ead8" },
    })
      .then(() => {
        qrError = null;
      })
      .catch((err) => {
        qrError = String(err);
      });
  });

  function closeLauncher(): void {
    journalInfo("ban", "Лаунчер закрыт игроком из окна блокировки");
    void invoke("exit_launcher");
  }
</script>

<div
  class="fixed inset-0 z-[95] flex items-center justify-center bg-coal-950/95 p-4 backdrop-blur-md"
  role="alertdialog"
  aria-modal="true"
  aria-labelledby="ban-title"
>
  <div class="w-full max-w-md rounded-2xl border border-white/10 bg-coal-900 p-8 text-center shadow-2xl">
    <!-- Заголовок как на окне блокировки: «Вас забанили!» -->
    <h1 id="ban-title" class="text-3xl font-extrabold text-red-400">Вас забанили!</h1>

    <p class="mt-3 text-sm font-semibold text-sand-200">
      {#if ban.expires}
        До разбана: {banExpiryText()}
      {:else}
        Блокировка выдана навсегда
      {/if}
    </p>

    {#if ban.reason}
      <p class="mt-2 text-xs leading-relaxed text-sand-400">
        Причина: <span class="text-sand-300">{ban.reason}</span>
      </p>
    {/if}

    {#if ban.username}
      <p class="mt-1 text-xs text-sand-500">
        Аккаунт: <span class="font-semibold text-sand-300">{ban.username}</span>
        {#if ban.account === "offline"}<span class="text-sand-500">(пиратская версия)</span>{/if}
      </p>
    {/if}

    <!-- QR-код для связи с разработчиком -->
    <div class="mt-5 grid place-items-center rounded-2xl border border-white/10 bg-sand-100 p-3">
      {#if qrError}
        <p class="px-4 py-6 text-xs text-coal-800">Не удалось построить QR: {qrError}</p>
      {:else}
        <canvas bind:this={canvas} class="h-44 w-44" aria-label="QR-код Telegram-чата FenixCraft"></canvas>
      {/if}
    </div>
    <p class="mt-2 text-[11px] text-sand-500">Отсканируй для связи с разработчиком</p>
    <button
      type="button"
      onclick={() => openExternal(DEVELOPER_URL)}
      class="mt-1 font-mono text-[11px] break-all text-ember-300 underline decoration-ember-300/40 underline-offset-2 transition hover:text-ember-200"
    >
      {DEVELOPER_URL}
    </button>

    <!-- Единственный выход: закрыть лаунчер -->
    <button
      type="button"
      onclick={closeLauncher}
      class="ember-glow mt-6 w-full rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-3 text-sm font-bold text-white transition hover:brightness-110"
    >
      Закрыть
    </button>
  </div>
</div>