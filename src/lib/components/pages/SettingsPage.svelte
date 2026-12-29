<script lang="ts">
  // Раздел «Настройки» (кнопка-шестерёнка в TopNav).
  // Значения сохраняются в launcher.json через Rust-команду save_config.
  // Блоки: обновления GitHub, аккаунт (единственное окно входа), Telegram-2FA,
  // папка игры, память со шкалой, Java (автоподбор + проверка), окно (разрешение/fullscreen),
  // аргументы JVM.
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import { clearSettingsNotice, saveSettings, settings } from "#lib/stores/settings.svelte.ts";
  import { nav } from "#lib/stores/nav.svelte.ts";
  import { profile, setTelegramLinked } from "#lib/stores/profile.svelte.ts";
  import { launch } from "#lib/stores/launch.svelte.ts";
  import { journal, journalError, journalInfo } from "#lib/stores/journal.svelte.ts";
  import { errorText } from "#lib/utils/platform.ts";

  interface UpdateAsset {
    name: string;
    url: string;
    size: number;
  }

  interface UpdateInfo {
    current: string;
    latest: string;
    updateAvailable: boolean;
    name: string;
    notes: string;
    pageUrl: string;
    publishedAt: string;
    assets: UpdateAsset[];
    sha256?: string | null;
    signature?: string | null;
  }

  interface JavaInstall {
    path: string;
    version: number;
    versionString: string;
    vendor: string;
  }

  interface JavaCheck {
    required: number;
    installed: JavaInstall[];
    recommended: JavaInstall | null;
    downloadUrl: string | null;
  }

  let updateInfo = $state<UpdateInfo | null>(null);
  let updateNotice = $state<string | null>(null);
  let updating = $state(false);
  let downloadingAsset = $state<string | null>(null);
  let localNotice = $state<string | null>(null);
  let javaCheck = $state<JavaCheck | null>(null);
  let javaBusy = $state(false);
  let telegramBusy = $state(false);
  let installingJava = $state(false);
  let feedbackText = $state("");
  let feedbackBusy = $state(false);
  let feedbackNotice = $state<string | null>(null);

  /** Версия Minecraft выбранной сборки для подбора Java. */
  const selectedMc = $derived.by(() => {
    for (const token of launch.buildId.split(/[-_ /]/)) {
      if (/^\d+(\.\d+)+$/.test(token)) return token;
    }
    return "1.21.1";
  });

  const memoryHint = $derived(
    settings.config.memoryMb < 4096
      ? `${settings.config.memoryMb} МБ хватает для ванильной игры, для модов и больших миров нужно 4096 и больше.`
      : `${settings.config.memoryMb} МБ — достаточно для модов и больших миров.`,
  );

  const accountLabel = $derived(
    profile.authMode === "ely"
      ? `Ely.by · ${profile.accountNick ?? launch.elyNick}`
      : profile.authMode === "offline"
        ? `офлайн · ${profile.accountNick ?? launch.offlineNick}`
        : "не авторизован",
  );

  function clampNumber(value: number, min: number, max: number): number {
    if (!Number.isFinite(value)) return min;
    return Math.min(max, Math.max(min, Math.round(value)));
  }

  function onWidthInput(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    settings.config.windowWidth = clampNumber(Number(input.value), 800, 7680);
  }

  function onHeightInput(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    settings.config.windowHeight = clampNumber(Number(input.value), 600, 4320);
  }

  async function checkUpdates() {
    updateNotice = null;
    if (!isTauri()) {
      updateNotice = "Проверка обновлений доступна только в приложении (GitHub Releases).";
      return;
    }
    updating = true;
    try {
      void invoke("cleanup_updates").catch(() => {});
      updateInfo = await invoke<UpdateInfo>("check_update_prefer_server");
      if (updateInfo.updateAvailable) {
        updateNotice = `Доступно обновление: ${updateInfo.latest} (у вас ${updateInfo.current}).`;
        journalInfo("updater", `Найдено обновление ${updateInfo.current} → ${updateInfo.latest}`);
      } else {
        updateNotice = `Установлена свежая версия ${updateInfo.current}.`;
        journalInfo("updater", "Обновлений нет");
      }
    } catch (err) {
      updateNotice = errorText(err, "Не удалось проверить обновления");
      journalError("updater", updateNotice);
    } finally {
      updating = false;
    }
  }

  async function downloadAsset(asset: UpdateAsset) {
    if (!isTauri()) return;
    downloadingAsset = asset.name;
    updateNotice = null;
    try {
      const path = await invoke<string>("download_update_verified", {
        url: asset.url,
        fileName: asset.name,
        sha256: updateInfo?.sha256 ?? null,
      });
      journalInfo("updater", `Обновление скачано: ${asset.name}`);
      updateNotice = `Скачано: ${asset.name}. Устанавливаем…`;
      const mode = await invoke<string>("install_update", { path });
      updateNotice =
        mode === "portable"
          ? "Обновление установлено — лаунчер перезапускается."
          : mode === "manual"
            ? `Файл сохранён: ${asset.name}. Откройте его, чтобы завершить установку.`
            : "Запущена установка обновления — лаунчер закроется.";
      journalInfo("updater", `Обновление установлено (${mode})`);
    } catch (err) {
      updateNotice = errorText(err, "Не удалось скачать обновление");
      journalError("updater", updateNotice);
    } finally {
      downloadingAsset = null;
    }
  }

  /** Проверка Java под версию MC выбранной сборки (автоподбор + Adoptium-ссылка). */
  async function runJavaCheck() {
    if (!isTauri()) {
      localNotice = "Проверка Java доступна только в приложении.";
      return;
    }
    javaBusy = true;
    localNotice = null;
    try {
      javaCheck = await invoke<JavaCheck>("check_java", { mcVersion: selectedMc });
      if (javaCheck.recommended) {
        journalInfo("java", `Java ${javaCheck.recommended.versionString} (${javaCheck.recommended.vendor}) подходит для сборки`);
      } else {
        journalInfo("java", `Java ${javaCheck.required} не найдена — доступна загрузка с Adoptium`);
      }
    } catch (err) {
      localNotice = errorText(err, "Не удалось проверить Java");
    } finally {
      javaBusy = false;
    }
  }

  async function pickFolder() {
    if (!isTauri()) {
      localNotice = "Выбор папки доступен только в приложении — путь можно ввести вручную.";
      return;
    }
    try {
      const picked = await open({ directory: true, multiple: false, title: "Папка игры" });
      if (typeof picked === "string" && picked.trim()) {
        settings.config.gameDir = picked;
        localNotice = `Выбрана папка: ${picked}`;
      }
    } catch (err) {
      localNotice = errorText(err, "Не удалось открыть диалог выбора папки");
    }
  }

  async function pickJavaFile() {
    if (!isTauri()) {
      localNotice = "Выбор файла доступен только в приложении — путь можно ввести вручную.";
      return;
    }
    try {
      const picked = await open({
        directory: false,
        multiple: false,
        title: "Выберите java.exe",
        filters: [{ name: "Java", extensions: ["exe"] }],
      });
      if (typeof picked === "string" && picked.trim()) {
        settings.config.javaPath = picked;
        localNotice = `Выбрана Java: ${picked}`;
      }
    } catch (err) {
      localNotice = errorText(err, "Не удалось открыть диалог выбора файла");
    }
  }

  async function installJava() {
    if (!isTauri()) return;
    installingJava = true;
    localNotice = null;
    try {
      const exe = await invoke<string>("install_java", { mcVersion: selectedMc });
      settings.config.javaPath = exe;
      localNotice = `Java установлена: ${exe}`;
      journalInfo("java", `Java установлена: ${exe}`);
      javaCheck = await invoke<JavaCheck>("check_java", { mcVersion: selectedMc });
    } catch (err) {
      localNotice = errorText(err, "Не удалось установить Java");
      journalError("java", localNotice);
    } finally {
      installingJava = false;
    }
  }

  async function sendFeedback() {
    if (!isTauri()) {
      feedbackNotice = "Отправка обращения доступна только в приложении.";
      return;
    }
    const text = feedbackText.trim();
    if (text.length < 5) {
      feedbackNotice = "Опишите проблему подробнее (минимум 5 символов).";
      return;
    }
    feedbackBusy = true;
    feedbackNotice = null;
    try {
      const history = journal.entries.map((entry) => `${entry.time} ${entry.level} (${entry.source}): ${entry.message}`);
      await invoke("feedback_send", { text, contact: null, history });
      feedbackText = "";
      feedbackNotice = "Обращение отправлено разработчику вместе с очищенным журналом.";
      journalInfo("feedback", "Обращение отправлено");
    } catch (err) {
      feedbackNotice = errorText(err, "Сервер обратной связи недоступен — сохраните журнал и отправьте его вручную.");
    } finally {
      feedbackBusy = false;
    }
  }

  async function saveFeedbackLog() {
    if (!isTauri()) {
      feedbackNotice = "Сохранение журнала доступно только в приложении.";
      return;
    }
    try {
      const history = journal.entries.map((entry) => `${entry.time} ${entry.level} (${entry.source}): ${entry.message}`);
      const path = await invoke<string>("save_feedback_log", { history });
      feedbackNotice = `Очищенный журнал сохранён: ${path}`;
    } catch (err) {
      feedbackNotice = errorText(err, "Не удалось сохранить журнал");
    }
  }

  async function openGameFolder() {
    localNotice = null;
    if (!isTauri()) {
      localNotice = "Открыть папку игры можно только в приложении (в браузере папок нет).";
      return;
    }
    try {
      await invoke("open_game_dir", { path: settings.config.gameDir });
      journalInfo("config", `Открыта папка игры: ${settings.config.gameDir}`);
    } catch (err) {
      localNotice = errorText(err, "Не удалось открыть папку игры");
    }
  }

  function openAccount() {
    nav.coinsOpen = false;
    nav.accountOpen = true;
  }

  async function refreshTelegram() {
    if (!isTauri()) return;
    telegramBusy = true;
    try {
      const state = await invoke<{ linked: boolean }>("get_telegram_link");
      setTelegramLinked(state.linked);
    } catch (err) {
      journalError("telegram", errorText(err, "Не удалось получить статус Telegram"));
    } finally {
      telegramBusy = false;
    }
  }

  async function unlinkTelegram() {
    if (!isTauri()) return;
    try {
      await invoke("unlink_telegram");
      setTelegramLinked(false);
      journalInfo("telegram", "Telegram отвязан");
    } catch (err) {
      journalError("telegram", errorText(err, "Не удалось отвязать Telegram"));
    }
  }
</script>

<svelte:window onkeydown={() => {}} />

<section class="flex min-h-0 flex-1 flex-col px-8 pt-2 pb-3">
  <h1 class="mb-4 shrink-0 text-3xl font-extrabold text-sand-50">Настройки</h1>

  <div class="thin-scroll min-h-0 flex-1 overflow-y-auto pr-2">
    <div class="max-w-3xl space-y-4 pb-2">
      <!-- Обновления с GitHub -->
      <div class="glass rounded-2xl p-5">
        <h2 class="mb-3 text-sm font-bold text-sand-50">Обновления лаунчера</h2>
        <div class="flex flex-wrap items-center gap-3">
          <button
            type="button"
            onclick={() => void checkUpdates()}
            disabled={updating}
            class="rounded-xl bg-coal-700 px-4 py-2.5 text-sm font-semibold text-sand-50 transition-colors hover:bg-coal-600 disabled:cursor-progress disabled:opacity-60"
          >
            {updating ? "Проверка…" : "Проверить обновления"}
          </button>
          <label class="flex cursor-pointer items-center gap-2 text-sm text-sand-200">
            <input type="checkbox" bind:checked={settings.config.autoUpdate} class="h-4 w-4 accent-ember-400" />
            Обновлять автоматически при запуске
          </label>
        </div>
        <p class="mt-3 text-xs text-sand-500">Установлена версия {settings.version}. Релизы: github.com/BloodRayT/launcher_v2.</p>
        {#if updateNotice}
          <p class="mt-2 rounded-xl border border-ember-400/30 bg-ember-500/10 px-3 py-2 text-xs text-ember-200" role="status">
            {updateNotice}
          </p>
        {/if}
        {#if updateInfo}
          <div class="mt-3 rounded-xl border border-white/10 bg-coal-800/70 p-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div>
                <p class="text-xs font-bold text-sand-50">Последний релиз: {updateInfo.latest}</p>
                <p class="text-[11px] text-sand-500">{updateInfo.name}</p>
              </div>
              <button
                type="button"
                class="text-[11px] font-semibold text-ember-300 underline hover:text-ember-200"
                onclick={() => void import("#lib/utils/platform.ts").then((m) => m.openExternal(updateInfo!.pageUrl))}
              >
                Страница релиза
              </button>
            </div>
            {#if updateInfo.updateAvailable}
              <ul class="mt-2 space-y-1.5">
                {#each updateInfo.assets as asset (asset.name)}
                  <li class="flex items-center justify-between gap-2 rounded-lg bg-coal-900/60 px-3 py-2">
                    <span class="min-w-0 truncate font-mono text-[11px] text-sand-300">{asset.name}</span>
                    <button
                      type="button"
                      disabled={downloadingAsset !== null}
                      onclick={() => void downloadAsset(asset)}
                      class="shrink-0 rounded-lg bg-coal-700 px-3 py-1.5 text-[11px] font-semibold text-sand-50 hover:bg-coal-600 disabled:cursor-progress disabled:opacity-60"
                    >
                      {downloadingAsset === asset.name ? "Скачивание…" : "Скачать"}
                    </button>
                  </li>
                {/each}
                {#if updateInfo.assets.length === 0}
                  <li class="text-[11px] text-sand-500">У релиза нет файлов — обновитесь через страницу релиза на GitHub.</li>
                {/if}
              </ul>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Аккаунт (единственное окно входа; дублей нет) -->
      <div class="glass rounded-2xl p-5">
        <h2 class="mb-3 text-sm font-bold text-sand-50">Аккаунт</h2>
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div>
            <p class="text-sm font-semibold text-sand-50">{accountLabel}</p>
            <p class="mt-0.5 text-xs text-sand-500">
              {#if profile.authMode === "ely"}
                Сессия Ely.by хранится на этом ПК и обновляется при запуске игры.
              {:else if profile.authMode === "offline"}
                Офлайн-режим: FT coins, друзья и скины недоступны.
              {:else}
                Войдите, чтобы открыть FT coins, friends и скины.
              {/if}
            </p>
          </div>
          <div class="flex gap-2">
            <button
              type="button"
              onclick={openAccount}
              class="rounded-xl bg-coal-700 px-4 py-2.5 text-sm font-semibold text-sand-50 transition-colors hover:bg-coal-600"
            >
              {profile.authCompleted ? "Сменить аккаунт" : "Войти"}
            </button>
          </div>
        </div>
      </div>

      <!-- Telegram-2FA -->
      <div class="glass rounded-2xl p-5">
        <h2 class="mb-3 text-sm font-bold text-sand-50">Telegram-2FA</h2>
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div>
            <p class="text-sm font-semibold {profile.telegramLinked ? 'text-online' : 'text-sand-50'}">
              {profile.telegramLinked ? "Telegram привязан" : "Telegram не привязан"}
            </p>
            <p class="mt-0.5 text-xs text-sand-500">
              {#if profile.telegramLinked}
                Друзья и уведомления активны.
              {:else}
                Друзья откроются после привязки: отправьте код боту FenixCraft в Telegram.
              {/if}
            </p>
          </div>
          <div class="flex gap-2">
            {#if !profile.telegramLinked}
              <button
                type="button"
                onclick={() => {
                  nav.telegramPromptOpen = true;
                }}
                class="ember-glow rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-4 py-2.5 text-sm font-bold text-white transition hover:brightness-110"
              >
                Привязать
              </button>
            {:else}
              <button
                type="button"
                disabled={telegramBusy}
                onclick={() => void refreshTelegram()}
                class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-100 hover:bg-coal-700 hover:text-sand-50 disabled:opacity-60"
              >
                Проверить статус
              </button>
              <button
                type="button"
                onclick={() => void unlinkTelegram()}
                class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-offline hover:bg-coal-700"
              >
                Отвязать
              </button>
            {/if}
          </div>
        </div>
      </div>

      <!-- Основные параметры -->
      <div class="glass space-y-5 rounded-2xl p-5">
        <h2 class="text-sm font-bold text-sand-50"> игра</h2>
        <div>
          <label for="settings-game-dir" class="mb-1.5 block text-xs font-semibold text-sand-300">
            Папка для версий, библиотек и миров
          </label>
          <div class="flex gap-2">
            <input
              id="settings-game-dir"
              bind:value={settings.config.gameDir}
              spellcheck="false"
              class="glass-input min-w-0 flex-1 rounded-xl px-4 py-2.5 text-sm text-sand-50"
            />
            <button
              type="button"
              onclick={pickFolder}
              class="shrink-0 rounded-xl bg-coal-700 px-4 py-2.5 text-sm font-semibold text-sand-50 hover:bg-coal-600"
            >
              Обзор…
            </button>
          </div>
        </div>

        <div>
          <label for="settings-game-nick" class="mb-1.5 block text-xs font-semibold text-sand-300">
            Игровой ник (отдельно от ника лаунчера)
          </label>
          <input
            id="settings-game-nick"
            bind:value={settings.config.gameNick}
            maxlength="16"
            spellcheck="false"
            placeholder="Пусто — ник аккаунта"
            class="glass-input w-full max-w-md rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
          />
          <p class="mt-1.5 text-xs text-sand-500">
            Подставляется в игру вместо ника лаунчера (удобно для офлайн-режима и второго профиля).
          </p>
        </div>

        <label class="flex cursor-pointer items-center gap-2 text-xs text-sand-200">
          <input type="checkbox" bind:checked={settings.config.minimizeOnLaunch} class="h-4 w-4 accent-ember-400" />
          Сворачивать лаунчер при запуске игры
        </label>

        <!-- Память со шкалой -->
        <div>
          <label for="settings-memory" class="mb-1.5 block text-xs font-semibold text-sand-300">
            Память JVM: <span class="text-ember-300 tabular-nums">{settings.config.memoryMb} МБ</span>
          </label>
          <input
            id="settings-memory"
            type="range"
            min="512"
            max="16384"
            step="512"
            bind:value={settings.config.memoryMb}
            class="w-full max-w-md accent-ember-400"
          />
          <div class="mt-1 flex max-w-md items-center justify-between text-[10px] text-sand-500 tabular-nums">
            <span>512 МБ</span>
            <span>4 ГБ</span>
            <span>8 ГБ</span>
            <span>16 ГБ</span>
          </div>
          <div class="mt-2 flex items-center gap-2">
            <input
              type="number"
              min="512"
              max="65536"
              step="512"
              bind:value={settings.config.memoryMb}
              aria-label="Память JVM, МБ (точно)"
              class="glass-input w-32 rounded-xl px-3 py-2 text-sm text-sand-50 tabular-nums"
            />
            <span class="text-xs text-sand-500">МБ (можно больше 16 ГБ)</span>
          </div>
          <p class="mt-2 text-xs text-sand-500">{memoryHint}</p>
        </div>

        <!-- Java -->
        <div>
          <label for="settings-java" class="mb-1.5 block text-xs font-semibold text-sand-300">Путь к Java</label>
          <div class="flex gap-2">
            <input
              id="settings-java"
              bind:value={settings.config.javaPath}
              spellcheck="false"
              placeholder="Автоподбор"
              class="glass-input min-w-0 flex-1 rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
            />
            <button
              type="button"
              onclick={() => void pickJavaFile()}
              class="shrink-0 rounded-xl bg-coal-700 px-4 py-2.5 text-sm font-semibold text-sand-50 hover:bg-coal-600"
            >
              Обзор…
            </button>
            <button
              type="button"
              disabled={javaBusy}
              onclick={() => void runJavaCheck()}
              class="shrink-0 rounded-xl bg-coal-700 px-4 py-2.5 text-sm font-semibold text-sand-50 hover:bg-coal-600 disabled:cursor-progress disabled:opacity-60"
            >
              {javaBusy ? "Проверка…" : "Проверить Java"}
            </button>
          </div>
          <p class="mt-2 text-xs text-sand-500">
            Оставьте пустым: лаунчер сам выберет Java под версию Minecraft (1.21.x → Java 21, 26.x → Java 25).
          </p>
          <label class="mt-2 flex cursor-pointer items-center gap-2 text-xs text-sand-200">
            <input type="checkbox" bind:checked={settings.config.autoJava} class="h-4 w-4 accent-ember-400" />
            Автоматически скачивать подходящую Java при запуске
          </label>
          {#if javaCheck}
            <div class="mt-2 rounded-xl border border-white/10 bg-coal-800/70 p-3 text-xs">
              {#if javaCheck.recommended}
                <p class="text-online">
                  Найдена Java {javaCheck.recommended.versionString} ({javaCheck.recommended.vendor}) — подходит для сборки
                  (нужна Java {javaCheck.required}).
                </p>
                <p class="mt-1 truncate font-mono text-[10px] text-sand-500">{javaCheck.recommended.path}</p>
              {:else}
                <p class="text-offline">Java {javaCheck.required} не найдена. Скачайте JRE с Adoptium:</p>
                {#if javaCheck.downloadUrl}
                  <p class="mt-1 font-mono text-[10px] break-all text-sand-500">{javaCheck.downloadUrl}</p>
                {/if}
                <button
                  type="button"
                  disabled={installingJava}
                  onclick={() => void installJava()}
                  class="mt-2 rounded-lg bg-ember-500/20 px-3 py-1.5 text-[11px] font-semibold text-ember-200 transition-colors hover:bg-ember-500/30 disabled:cursor-progress disabled:opacity-60"
                >
                  {installingJava ? "Установка Java…" : `Установить Java ${javaCheck.required} автоматически`}
                </button>
              {/if}
            </div>
          {/if}
        </div>

        <!-- Аргументы JVM -->
        <div>
          <label for="settings-jvm" class="mb-1.5 block text-xs font-semibold text-sand-300">Аргументы JVM</label>
          <textarea
            id="settings-jvm"
            bind:value={settings.config.jvmArgs}
            rows="2"
            spellcheck="false"
            placeholder="-Xmx4G -XX:+UseG1GC"
            class="glass-input w-full resize-y rounded-xl px-4 py-2.5 font-mono text-xs text-sand-50 placeholder:text-sand-500/60"
          ></textarea>
          <p class="mt-2 text-xs text-sand-500">
            Передаются ядру Java при запуске игры. По умолчанию: -Xmx4G -XX:+UseG1GC.
          </p>
        </div>

        <div>
          <label for="settings-ely-client" class="mb-1.5 block text-xs font-semibold text-sand-300">
            Ely.by Client ID
          </label>
          <input
            id="settings-ely-client"
            bind:value={settings.config.elyClientId}
            spellcheck="false"
            placeholder="Идентификатор OAuth2-приложения Ely.by"
            class="glass-input w-full rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
          />
          <p class="mt-2 text-xs text-sand-500">
            Нужен только для расширенной интеграции Ely.by; для входа по логину/паролю не требуется.
          </p>
        </div>

        <div>
          <label for="settings-authlib" class="mb-1.5 block text-xs font-semibold text-sand-300">
            Сервер скинов (authlib-injector)
          </label>
          <input
            id="settings-authlib"
            bind:value={settings.config.authlibUrl}
            spellcheck="false"
            placeholder="https://example.com/api/yggdrasil (пусто — выключено)"
            class="glass-input w-full rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
          />
          <p class="mt-1.5 text-xs text-sand-500">
            Подключает authlib-injector при запуске, чтобы в игре отображались скины выбранного сервера.
          </p>
        </div>

        {#if localNotice}
          <p class="rounded-xl border border-ember-400/30 bg-ember-500/10 px-3 py-2 text-xs text-ember-200">{localNotice}</p>
        {/if}
      </div>

      <!-- Окно лаунчера -->
      <div class="glass rounded-2xl p-5">
        <h2 class="mb-3 text-sm font-bold text-sand-50">Окно лаунчера</h2>
        <div class="flex flex-wrap items-end gap-4">
          <div>
            <label for="settings-win-w" class="mb-1.5 block text-xs font-semibold text-sand-300">Ширина, пикс</label>
            <input
              id="settings-win-w"
              type="number"
              min="800"
              max="7680"
              step="10"
              value={settings.config.windowWidth}
              oninput={onWidthInput}
              class="glass-input w-32 rounded-xl px-3 py-2.5 text-sm text-sand-50 tabular-nums"
            />
          </div>
          <div>
            <label for="settings-win-h" class="mb-1.5 block text-xs font-semibold text-sand-300">Высота, пикс</label>
            <input
              id="settings-win-h"
              type="number"
              min="600"
              max="4320"
              step="10"
              value={settings.config.windowHeight}
              oninput={onHeightInput}
              class="glass-input w-32 rounded-xl px-3 py-2.5 text-sm text-sand-50 tabular-nums"
            />
          </div>
          <label class="flex cursor-pointer items-center gap-2 pb-2 text-sm text-sand-200">
            <input type="checkbox" bind:checked={settings.config.fullscreen} class="h-4 w-4 accent-ember-400" />
            Во весь экран
          </label>
        </div>
        <p class="mt-3 text-xs text-sand-500">
          Размер применится сразу после сохранения (800–7680 × 600–4320). «Во весь экран» игнорирует разрешение окна.
        </p>
      </div>

      <!-- Разработка -->
      <div class="glass rounded-2xl p-5">
        <h2 class="mb-3 text-sm font-bold text-sand-50">Поддержка</h2>
        <div class="flex flex-wrap gap-2">
          <button
            type="button"
            onclick={() => {
              nav.developerQrOpen = true;
            }}
            class="rounded-xl bg-coal-700 px-4 py-2.5 text-sm font-semibold text-sand-50 transition-colors hover:bg-coal-600"
          >
            Написать разработчику (QR)
          </button>
        </div>
        <div class="mt-4 border-t border-white/10 pt-4">
          <h3 class="text-xs font-semibold text-sand-300">Обратная связь</h3>
          <p class="mt-1 text-[11px] text-sand-500">
            Опишите проблему — к обращению приложится очищенный журнал лаунчера и последние ошибки игры (без личных данных).
          </p>
          <textarea
            bind:value={feedbackText}
            rows="3"
            maxlength="5000"
            placeholder="Что случилось?"
            class="glass-input mt-2 w-full resize-y rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
          ></textarea>
          <div class="mt-2 flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={feedbackBusy}
              onclick={() => void sendFeedback()}
              class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-progress disabled:opacity-60"
            >
              {feedbackBusy ? "Отправка…" : "Отправить"}
            </button>
            <button
              type="button"
              onclick={() => void saveFeedbackLog()}
              class="rounded-xl bg-coal-700 px-4 py-2 text-xs font-semibold text-sand-50 transition-colors hover:bg-coal-600"
            >
              Сохранить очищенный журнал
            </button>
          </div>
          {#if feedbackNotice}
            <p class="mt-2 rounded-xl border border-ember-400/30 bg-ember-500/10 px-3 py-2 text-xs text-ember-200" role="status">
              {feedbackNotice}
            </p>
          {/if}
        </div>
      </div>
    </div>
  </div>

  <!-- Нижняя панель действий -->
  <div class="mt-3 flex shrink-0 flex-wrap items-center gap-3">
    <button
      type="button"
      onclick={() => void saveSettings()}
      disabled={settings.saving}
      class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-progress disabled:opacity-60"
    >
      {settings.saving ? "Сохранение…" : "Сохранить"}
    </button>
    <button
      type="button"
      onclick={openGameFolder}
      class="rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-100 hover:bg-coal-700 hover:text-sand-50"
    >
      Открыть папку игры
    </button>
    {#if settings.notice}
      <p
        class="text-xs font-medium {settings.notice.kind === 'ok' ? 'text-online' : 'text-offline'}"
        role="status"
      >
        {settings.notice.text}
      </p>
      <button type="button" class="text-xs text-sand-500 underline hover:text-sand-300" onclick={clearSettingsNotice}>
        скрыть
      </button>
    {/if}
  </div>
</section>