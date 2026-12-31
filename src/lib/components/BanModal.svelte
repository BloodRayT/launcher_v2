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
  <!-- Окно нарисовано ассетом пользователя (static/img/ban-window.webp): картинка
       с фениксом, живые данные (срок, причина, QR, кнопки) наложены поверх
       заглушенных зон макета. Пропорции контейнера = пропорциям картинки
       (864:1152 = 3:4), поэтому проценты координат попадают точно в дизайн;
       текст в cqw-единицах масштабируется вместе с окном. -->
  <div class="relative aspect-[3/4] h-[min(94vh,1080px)]" style="container-type: size">
    <h1 id="ban-title" class="sr-only">Вас забанили!</h1>
    <img src="/img/ban-window.webp" alt="" class="absolute inset-0 h-full w-full object-contain" draggable="false" />

    <!-- Срок / причина / аккаунт поверх запечённой панели даты -->
    <div class="absolute left-[16.5%] top-[51.3%] flex h-[8.6%] w-[67%] flex-col justify-start overflow-y-auto rounded-xl border border-white/10 bg-[#20130e]/95 px-[3%] py-[0.8%] text-center">
      <p class="text-[2.2cqw] font-bold text-sand-50">
        {#if ban.expires}
          До разбана: {banExpiryText()}
        {:else}
          Блокировка выдана навсегда
        {/if}
      </p>
      {#if ban.reason}
        <p class="text-[1.8cqw] leading-snug text-sand-400">
          Причина: <span class="text-sand-300">{ban.reason}</span>
        </p>
      {/if}
      {#if ban.username}
        <p class="text-[1.7cqw] text-sand-500">
          Аккаунт: <span class="font-semibold text-sand-300">{ban.username}</span>
          {#if ban.account === "offline"}(пиратская версия){/if}
        </p>
      {/if}
    </div>

    <!-- Настоящий QR вместо макетного -->
    <div class="absolute left-[39.3%] top-[59%] grid aspect-square w-[20%] place-items-center rounded-xl bg-coal-950 p-[2%]">
      {#if qrError}
        <p class="text-center text-[1.6cqw] text-sand-300">QR недоступен</p>
      {:else}
        <canvas bind:this={canvas} class="h-full w-full" aria-label="QR-код Telegram-чата FenixCraft"></canvas>
      {/if}
    </div>

    <!-- Ссылка на разработчика: кликабельная зона поверх запечённой строки -->
    <button
      type="button"
      onclick={() => openExternal(DEVELOPER_URL)}
      class="absolute left-[25%] top-[74%] h-[4%] w-[50%] rounded-lg focus-visible:outline focus-visible:outline-2 focus-visible:outline-ember-300"
      aria-label="Связаться с создателем"
    ></button>

    <!-- Крестик поверх запечённого: при бане единственный выход — закрыть лаунчер -->
    <button
      type="button"
      onclick={closeLauncher}
      class="absolute left-[87.4%] top-[22.1%] aspect-square w-[7%] rounded-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-ember-300"
      aria-label="Закрыть лаунчер"
    ></button>

    <!-- Единственный выход: закрыть лаунчер (поверх запечённой кнопки «Закрыть») -->
    <button
      type="button"
      onclick={closeLauncher}
      class="absolute left-[29.5%] top-[79%] h-[7.3%] w-[41.5%] rounded-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-white"
      aria-label="Закрыть лаунчер"
    ></button>
  </div>
</div>