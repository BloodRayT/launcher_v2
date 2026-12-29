<script lang="ts">
  // Полная блокировка лаунчера при бане: окно не закрывается кликом мимо или
  // Escape — единственный выход «Закрыть лаунчер» (выход из приложения) либо
  // «Связаться с разработчиком» (Telegram-чат проекта).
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
    <!-- Красный значок «доступ закрыт» -->
    <div class="mx-auto grid h-14 w-14 place-items-center rounded-full bg-red-500/15 ring-1 ring-red-500/40">
      <svg viewBox="0 0 24 24" class="h-7 w-7 text-red-400" fill="none" stroke="currentColor" stroke-width="2.5" aria-hidden="true">
        <path d="M6 6l12 12M18 6L6 18" stroke-linecap="round" />
      </svg>
    </div>

    <h1 id="ban-title" class="mt-5 text-2xl font-extrabold text-white">
      Доступ к лаунчеру закрыт
    </h1>
    <p class="mt-2 text-sm leading-relaxed text-sand-400">
      Ваш аккаунт заблокирован. Обратитесь к разработчику — он решит вашу проблему.
    </p>

    {#if ban.username}
      <p class="mt-3 text-xs text-sand-500">
        Аккаунт: <span class="font-semibold text-sand-300">{ban.username}</span>
        {#if ban.account === "offline"}<span class="text-sand-500">(пиратская версия)</span>{/if}
      </p>
    {/if}

    <!-- Причина и срок бана -->
    <div class="mt-4 rounded-xl border border-red-500/20 bg-red-500/5 px-4 py-3 text-left text-xs leading-relaxed">
      <p class="text-sand-400">
        <span class="font-semibold text-red-300">Причина:</span>
        {ban.reason || "не указана"}
      </p>
      <p class="mt-1 text-sand-400">
        <span class="font-semibold text-red-300">Срок:</span>
        {banExpiryText()}
      </p>
    </div>

    <!-- QR-код контактов разработчика -->
    <div class="mt-5 grid place-items-center rounded-2xl border border-white/10 bg-sand-100 p-3">
      {#if qrError}
        <p class="px-4 py-6 text-xs text-coal-800">Не удалось построить QR: {qrError}</p>
      {:else}
        <canvas bind:this={canvas} class="h-44 w-44" aria-label="QR-код Telegram-чата FenixCraft"></canvas>
      {/if}
    </div>
    <p class="mt-2 font-mono text-[11px] break-all text-sand-500">{DEVELOPER_URL}</p>

    <div class="mt-5 flex flex-col gap-2">
      <button
        type="button"
        onclick={() => openExternal(DEVELOPER_URL)}
        class="ember-glow w-full rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-3 text-sm font-bold text-white transition hover:brightness-110"
      >
        Связаться с разработчиком
      </button>
      <button
        type="button"
        onclick={closeLauncher}
        class="w-full rounded-xl bg-coal-800 px-5 py-2.5 text-sm font-semibold text-sand-300 transition hover:bg-coal-700 hover:text-sand-50"
      >
        Закрыть лаунчер
      </button>
    </div>
  </div>
</div>