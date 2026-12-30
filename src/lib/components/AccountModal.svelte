<script lang="ts">
  // Окно аккаунта:
  //  — «Пиратка (без входа)»: вход по нику (офлайн-профиль);
  //  — «Ely.by»: логин, пароль и код 2FA (Rust auth::ely возвращает ElySession).
  // Prop `forced` — окно первого запуска: закрыть его можно только выбрав вход.
  // После успешного входа через Ely.by предлага привязать Telegram (друзья без него закрыты).
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { closeOverlays, nav } from "#lib/stores/nav.svelte.ts";
  import { launch } from "#lib/stores/launch.svelte.ts";
  import { finishAuth, resetAuth, profile } from "#lib/stores/profile.svelte.ts";
  import { journalError, journalInfo } from "#lib/stores/journal.svelte.ts";
  import { recheckBan } from "#lib/stores/ban.svelte.ts";
  import { errorText } from "#lib/utils/platform.ts";

  let { forced = false } = $props();

  let tab = $state<"offline" | "ely">(launch.accountMode === "offline" ? "offline" : "ely");
  let nick = $state(launch.offlineNick);
  let login = $state("");
  let password = $state("");
  let totp = $state("");
  let showPassword = $state(false);
  let needTotp = $state(false);
  let error = $state<string | null>(null);
  let busy = $state(false);

  const currentLabel = $derived(
    launch.accountMode === "ely" ? `Ely.by · ${launch.elyNick}` : `офлайн · ${launch.offlineNick}`,
  );
  /** Уже вошли через Ely.by: окно показывает сессию, а не форму логина. */
  const loggedIn = $derived(launch.accountMode === "ely" && !forced);
  const tabClass = (active: boolean) =>
    `rounded-xl border px-4 py-2 text-sm font-semibold transition-colors ${
      active
        ? "glass-active border-ember-400/60 bg-coal-700 text-sand-50"
        : "border-white/10 bg-coal-800 text-sand-300 hover:border-white/20 hover:text-sand-50"
    }`;

  function tryClose() {
    // В режиме первого запуска окно не закрывается без выбора входа.
    if (forced) return;
    closeAccount();
  }

  /** Закрытие после успешного входа: в forced-режиме это и есть «выбор входа». */
  function closeAccount() {
    closeOverlays();
    nav.firstAuthOpen = false;
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      tryClose();
    }
  }

  function switchTab(next: "offline" | "ely") {
    tab = next;
    error = null;
    needTotp = false;
  }

  /** «Сменить на пиратку»: офлайн-профиль с тем же ником. */
  function switchToPirate() {
    error = null;
    launch.accountMode = "offline";
    launch.offlineNick = launch.elyNick;
    finishAuth("offline", launch.elyNick);
    journalInfo("account", `Переключение на офлайн-профиль ${launch.elyNick}`);
    closeAccount();
  }

  /** «Выйти из аккаунта»: отозвать токен Ely.by, удалить сессию — снова показываем форму. */
  async function logoutEly() {
    error = null;
    busy = true;
    try {
      await invoke("ely_logout");
      resetAuth();
      launch.accountMode = "offline";
      journalInfo("account", "Выход из аккаунта Ely.by выполнен");
    } catch (err) {
      error = errorText(err, "Не удалось выйти из аккаунта Ely.by");
      journalError("account", `Выход: ${errorText(err, "ошибка")}`);
    } finally {
      busy = false;
    }
  }

  /** Ошибка invoke может быть объектом ElyError {kind, message} из Rust. */
  function parseElyError(err: unknown): { kind: string; message: string } {
    if (typeof err === "object" && err !== null && "kind" in err && "message" in err) {
      const e = err as { kind: string; message: string };
      return { kind: String(e.kind), message: String(e.message) || "Не удалось войти через Ely.by" };
    }
    return { kind: "server", message: errorText(err, "Не удалось войти через Ely.by") };
  }

  function loginOffline() {
    error = null;
    const value = nick.trim();
    if (!/^[A-Za-z0-9_]{3,16}$/.test(value)) {
      error = "Ник: 3–16 символов — латиница, цифры и _";
      return;
    }
    launch.accountMode = "offline";
    launch.offlineNick = value;
    finishAuth("offline", value);
    journalInfo("account", `Вход выполнен: офлайн-профиль ${value}`);
    closeAccount();
    void recheckBan();
  }

  async function loginEly() {
    error = null;
    const value = login.trim();
    if (value.length < 3) {
      error = "Логин: минимум 3 символа";
      return;
    }
    if (password.length < 1) {
      error = "Введите пароль";
      return;
    }
    if (!isTauri()) {
      error = "Вход через Ely.by доступен только в приложении Tauri.";
      return;
    }
    busy = true;
    try {
      const session = await invoke<{ username: string; uuid: string }>("ely_login", {
        login: value,
        password,
        totp: totp.trim() || null,
      });
      launch.accountMode = "ely";
      launch.elyNick = session.username;
      finishAuth("ely", session.username);
      journalInfo("account", `Вход через Ely.by выполнен: ${session.username}`);
      closeAccount();
      void recheckBan();
      // После входа через Ely.by — предложение Telegram-2FA (друзья открываются после привязки).
      if (!profile.telegramLinked) nav.telegramPromptOpen = true;
    } catch (err) {
      const parsed = parseElyError(err);
      error = parsed.message;
      if (parsed.kind === "twoFactor") needTotp = true;
      journalError("account", `Ely.by (${parsed.kind}): ${parsed.message}`);
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window onkeydown={onKeyDown} />

<div
  class="fixed inset-0 z-[85] flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
  role="presentation"
  onclick={(event) => {
    if (event.target === event.currentTarget) tryClose();
  }}
>
  <div
    role="dialog"
    aria-modal="true"
    aria-labelledby="account-modal-title"
    class="glass w-full max-w-md rounded-2xl p-6 shadow-2xl"
  >
    <div class="mb-4 flex items-start justify-between gap-4">
      <div>
        <h2 id="account-modal-title" class="text-xl font-bold text-sand-50">
          {forced ? "Добро пожаловать в FenixCraft!" : "Аккаунт"}
        </h2>
        <p class="mt-0.5 text-xs text-sand-500">
          {forced ? "Войдите через Ely.by или продолжите без входа" : `Сейчас: ${currentLabel}`}
        </p>
      </div>
      {#if !forced}
        <button
          type="button"
          onclick={() => tryClose()}
          class="grid h-8 w-8 place-items-center rounded-full bg-coal-800 text-sand-300 hover:bg-coal-700 hover:text-sand-50"
          aria-label="Закрыть"
        >
          <svg class="h-4 w-4" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
            <path d="M4 4l8 8M12 4l-8 8" stroke-linecap="round" />
          </svg>
        </button>
      {/if}
    </div>

    <!-- Способ входа -->
    <div class="mb-5 flex gap-2" role="tablist" aria-label="Способ входа">
      <button type="button" role="tab" aria-selected={tab === "offline"} class={tabClass(tab === "offline")} onclick={() => switchTab("offline")}>
        Пиратка (без входа)
      </button>
      <button type="button" role="tab" aria-selected={tab === "ely"} class={tabClass(tab === "ely")} onclick={() => switchTab("ely")}>
        Ely.by
      </button>
    </div>

    {#if tab === "offline"}
      <form
        class="space-y-4"
        onsubmit={(event) => {
          event.preventDefault();
          loginOffline();
        }}
      >
        <div>
          <label for="account-offline-nick" class="mb-1.5 block text-xs font-semibold text-sand-300">Ник</label>
          <input
            id="account-offline-nick"
            bind:value={nick}
            maxlength="16"
            autocomplete="off"
            spellcheck="false"
            placeholder="BloodRayT"
            class="glass-input w-full rounded-xl px-4 py-3 text-sm text-sand-50 placeholder:text-sand-500/60"
          />
        </div>
        <p class="text-xs leading-relaxed text-sand-500">
          Офлайн-режим: скины не работают, FT coins и друзья будут недоступны, на серверах с проверкой лицензии играть нельзя.
          На сервере FenixCraft вход по нику работает.
        </p>
        {#if error}
          <p class="rounded-xl border border-offline/30 bg-offline/10 px-3 py-2 text-xs font-medium text-offline" role="alert">
            {error}
          </p>
        {/if}
        <div class="flex items-center justify-end gap-2 pt-1">
          {#if !forced}
            <button
              type="button"
              onclick={() => tryClose()}
              class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-300 hover:bg-coal-700 hover:text-sand-50"
            >
              Отмена
            </button>
          {/if}
          <button
            type="submit"
            class="ember-glow rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-2.5 text-sm font-bold text-white transition hover:brightness-110"
          >
            Играть без входа
          </button>
        </div>
      </form>
    {:else if loggedIn}
      <div class="space-y-4">
        <div class="rounded-xl border border-white/10 bg-coal-800 px-4 py-3">
          <p class="text-xs text-sand-500">Текущий аккаунт</p>
          <p class="mt-0.5 text-sm font-bold text-sand-50">Ely.by · {launch.elyNick}</p>
        </div>
        {#if error}
          <p class="rounded-xl border border-offline/30 bg-offline/10 px-3 py-2 text-xs font-medium text-offline" role="alert">
            {error}
          </p>
        {/if}
        <div class="flex items-center justify-end gap-2 pt-1">
          <button
            type="button"
            disabled={busy}
            onclick={() => void logoutEly()}
            class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-300 hover:bg-coal-700 hover:text-sand-50 disabled:cursor-progress disabled:opacity-70"
          >
            {busy ? "Выход…" : "Выйти из аккаунта"}
          </button>
          <button
            type="button"
            onclick={switchToPirate}
            class="ember-glow rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-2.5 text-sm font-bold text-white transition hover:brightness-110"
          >
            Сменить на пиратку
          </button>
        </div>
      </div>
    {:else}
      <form
        class="space-y-4"
        onsubmit={(event) => {
          event.preventDefault();
          void loginEly();
        }}
      >
        <div>
          <label for="account-ely-login" class="mb-1.5 block text-xs font-semibold text-sand-300">Логин или e-mail</label>
          <input
            id="account-ely-login"
            bind:value={login}
            autocomplete="username"
            spellcheck="false"
            placeholder="Ваш аккаунт Ely.by"
            class="glass-input w-full rounded-xl px-4 py-3 text-sm text-sand-50 placeholder:text-sand-500/60"
          />
        </div>
        <div>
          <label for="account-ely-password" class="mb-1.5 block text-xs font-semibold text-sand-300">Пароль</label>
          <div class="relative">
            <input
              id="account-ely-password"
              bind:value={password}
              type={showPassword ? "text" : "password"}
              autocomplete="current-password"
              placeholder="Ваш пароль"
              class="glass-input w-full rounded-xl px-4 py-3 pr-12 text-sm text-sand-50 placeholder:text-sand-500/60"
            />
            <button
              type="button"
              onclick={() => (showPassword = !showPassword)}
              class="absolute top-1/2 right-2.5 -translate-y-1/2 rounded-lg px-2 py-1 text-[11px] font-semibold text-sand-500 hover:text-sand-300"
              aria-label={showPassword ? "Скрыть пароль" : "Показать пароль"}
            >
              {showPassword ? "Скрыть" : "Показать"}
            </button>
          </div>
        </div>
        {#if needTotp}
          <div>
            <label for="account-ely-totp" class="mb-1.5 block text-xs font-semibold text-sand-300">
              Код двухфакторной аутентификации
            </label>
            <input
              id="account-ely-totp"
              bind:value={totp}
              inputmode="numeric"
              autocomplete="one-time-code"
              maxlength="6"
              placeholder="6 цифр из приложения"
              class="glass-input w-full rounded-xl px-4 py-3 text-sm tracking-[0.3em] text-sand-50 placeholder:tracking-normal placeholder:text-sand-500/60"
            />
          </div>
        {/if}
        {#if error}
          <p class="rounded-xl border border-offline/30 bg-offline/10 px-3 py-2 text-xs font-medium text-offline" role="alert">
            {error}
          </p>
        {/if}
        <p class="text-xs leading-relaxed text-sand-500">
          Вход через Ely.by (протокол Yggdrasil). Пароль отправляется только на authserver.ely.by и не сохраняется.
          Сессия хранится на этом ПК и обновляется при запуске игры.
        </p>
        <div class="flex items-center justify-end gap-2 pt-1">
          {#if !forced}
            <button
              type="button"
              onclick={() => tryClose()}
              class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-300 hover:bg-coal-700 hover:text-sand-50"
            >
              Отмена
            </button>
          {/if}
          <button
            type="submit"
            disabled={busy}
            class="ember-glow rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-5 py-2.5 text-sm font-bold text-white transition hover:brightness-110 disabled:cursor-progress disabled:opacity-70"
          >
            {busy ? "Вход…" : "Войти через Ely.by"}
          </button>
        </div>
      </form>
    {/if}
  </div>
</div>