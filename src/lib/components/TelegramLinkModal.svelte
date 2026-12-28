<script lang="ts">
  // Предложение Telegram-2FA после первого входа через Ely.by.
  // Rust core::telegram выдаёт одноразовый код (15 минут); игрок отправляет его боту
  // FenixCraft в Telegram — бот подтверждает привязку на бекенде, лаунчер отмечает linked.
  // Друзья и бонусы FT coins открываются только после привязки.
  import { onMount } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { nav } from "#lib/stores/nav.svelte.ts";
  import { launch } from "#lib/stores/launch.svelte.ts";
  import { profile, setTelegramLinked } from "#lib/stores/profile.svelte.ts";
  import { journalError, journalInfo } from "#lib/stores/journal.svelte.ts";
  import { openExternal, errorText } from "#lib/utils/platform.ts";
  import { DEVELOPER_URL } from "#lib/data/social.ts";

  interface TelegramLinkState {
    linked: boolean;
    username: string;
    code: string;
    /** Unix-время истечения кода, секунды. */
    expiresAt: number;
    telegramUsername: string;
  }

  const TTL_MS = 15 * 60 * 1000;

  let code = $state("");
  let expiresAt = $state(0);
  let secondsLeft = $state(0);
  let busy = $state(false);
  let done = $state(false);
  let error = $state<string | null>(null);
  let timer: ReturnType<typeof setInterval> | undefined;

  /** Локальный код для браузера/офлина (Rust-команда недоступна). */
  function localCode(): string {
    const alphabet = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let out = "";
    for (let i = 0; i < 6; i++) out += alphabet[Math.floor(Math.random() * alphabet.length)];
    return out;
  }

  function tick(): void {
    secondsLeft = Math.max(0, Math.round((expiresAt - Date.now()) / 1000));
    if (secondsLeft <= 0 && timer) {
      clearInterval(timer);
      timer = undefined;
    }
  }

  function close(): void {
    if (timer) clearInterval(timer);
    nav.telegramPromptOpen = false;
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
    }
  }

  async function refreshCode(): Promise<void> {
    error = null;
    if (isTauri()) {
      try {
        const state = await invoke<TelegramLinkState>("request_telegram_link", {
          username: launch.elyNick || profile.accountNick || "Player",
        });
        code = state.code;
        expiresAt = state.expiresAt * 1000;
      } catch (err) {
        error = errorText(err, "Не удалось запросить код");
        code = localCode();
        expiresAt = Date.now() + TTL_MS;
      }
    } else {
      code = localCode();
      expiresAt = Date.now() + TTL_MS;
    }
    if (!timer) timer = setInterval(tick, 1000);
    tick();
  }

  async function confirm(): Promise<void> {
    busy = true;
    error = null;
    try {
      if (isTauri()) {
        await invoke<TelegramLinkState>("confirm_telegram_link");
      }
      setTelegramLinked(true);
      done = true;
      journalInfo("telegram", "Telegram привязан: друзья и уведомления разблокированы");
      setTimeout(close, 900);
    } catch (err) {
      const message = errorText(err, "Не удалось подтвердить привязку");
      error = `${message}. Если код уже отправлен боту — попробуйте «Проверить» ещё раз или запросите новый.`;
      journalError("telegram", message);
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    void refreshCode();
  });
</script>

<svelte:window onkeydown={onKeyDown} />

<div
  class="fixed inset-0 z-[86] flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
  role="presentation"
  onclick={(event) => {
    if (event.target === event.currentTarget) close();
  }}
>
  <div role="dialog" aria-modal="true" aria-labelledby="telegram-modal-title" class="glass w-full max-w-md rounded-2xl p-6 shadow-2xl">
    <h2 id="telegram-modal-title" class="text-xl font-bold text-sand-50">Привяжите Telegram</h2>
    <p class="mt-1 text-xs leading-relaxed text-sand-500">
      Друзья и уведомления открываются после Telegram-аутентификации. Отправьте боту FenixCraft этот код — привязка займёт
      минуту.
    </p>

    {#if done}
      <div class="mt-6 rounded-xl border border-emerald-400/30 bg-emerald-400/10 px-4 py-6 text-center">
        <p class="text-3xl">✅</p>
        <p class="mt-2 text-sm font-bold text-emerald-300">Telegram привязан!</p>
        <p class="mt-1 text-xs text-sand-500">Раздел «Друзья» разблокирован</p>
      </div>
    {:else}
      <div class="mt-5 rounded-xl border border-ember-400/40 bg-coal-800 px-4 py-4 text-center">
        <p class="text-[11px] font-semibold tracking-wider text-sand-500 uppercase">Код привязки</p>
        <p class="mt-1 font-mono text-3xl font-black tracking-[0.35em] text-ember-300 select-all">{code || "…"}</p>
        <p class="mt-1 text-[11px] text-sand-500">
          {#if secondsLeft > 0}
            Действует ещё {Math.floor(secondsLeft / 60)}:{String(secondsLeft % 60).padStart(2, "0")}
          {:else}
            Код истёк — запросите новый
          {/if}
        </p>
      </div>

      {#if error}
        <p class="mt-3 rounded-xl border border-offline/30 bg-offline/10 px-3 py-2 text-xs font-medium text-offline" role="alert">
          {error}
        </p>
      {/if}

      <ol class="mt-4 space-y-1.5 text-xs leading-relaxed text-sand-300">
        <li>1. Откройте чат с ботом FenixCraft в Telegram.</li>
        <li>2. Отправьте боту код выше (или /start, затем код).</li>
        <li>3. Вернитесь и нажмите «Проверить привязку».</li>
      </ol>

      <div class="mt-5 flex items-center justify-between gap-2">
        <button
          type="button"
          onclick={() => openExternal(DEVELOPER_URL)}
          class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-300 hover:bg-coal-700 hover:text-sand-50"
        >
          Открыть Telegram
        </button>
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => void refreshCode()}
            class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-300 hover:bg-coal-700 hover:text-sand-50"
          >
            Новый код
          </button>
          <button
            type="button"
            disabled={busy || secondsLeft <= 0}
            onclick={() => void confirm()}
            class="ember-glow rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-2.5 text-sm font-bold text-white transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-60"
          >
            {busy ? "Проверка…" : "Проверить привязку"}
          </button>
        </div>
      </div>

      <button
        type="button"
        onclick={close}
        class="mt-3 w-full rounded-xl px-4 py-2 text-xs font-semibold text-sand-500 hover:text-sand-300"
      >
        Пропустить — привяжу позже в настройках
      </button>
    {/if}
  </div>
</div>