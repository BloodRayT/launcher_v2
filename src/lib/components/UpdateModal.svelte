<script lang="ts">
  // «Вышло обновление лаунчера!»: автоматическая проверка новой версии при запуске
  // (version.json на бекенде, при недоступности — GitHub Releases; команда
  // check_update_prefer_server). Окно показывает список нововведений (текст релиза)
  // и кнопку «Обновить»: скачивает установщик для текущей платформы (с проверкой
  // SHA-256) и запускает установку. Проверка идёт только при включённой настройке
  // «Обновлять автоматически при запуске»; закрытие окном — до следующего запуска.
  import { onMount } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { settings } from "#lib/stores/settings.svelte.ts";
  import { journalError, journalInfo } from "#lib/stores/journal.svelte.ts";
  import { errorText, openExternal } from "#lib/utils/platform.ts";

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

  let info = $state<UpdateInfo | null>(null);
  let phase = $state<"idle" | "busy" | "manual">("idle");
  let error = $state<string | null>(null);
  let dismissed = $state(false);

  /** Список нововведений: по буллету на непустую строку текста релиза (без заголовков и разметки). */
  const notes = $derived(
    (info?.notes ?? "")
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter((line) => line && !/^#{1,6}\s/.test(line))
      .map((line) => line.replace(/^([-*+]|\d+\.)\s+/, "").replace(/\*\*|`/g, "").trim())
      .filter(Boolean)
      .slice(0, 12),
  );

  /** Установщик для текущей платформы: Windows → NSIS/.msi, macOS → .dmg, Linux → .AppImage. */
  const asset = $derived.by(() => {
    if (!info) return null;
    const assets = info.assets;
    const ua = `${navigator.platform} ${navigator.userAgent}`.toLowerCase();
    const find = (re: RegExp) => assets.find((a) => re.test(a.name)) ?? null;
    if (/win/.test(ua)) return find(/-setup\.exe$/i) ?? find(/\.msi$/i);
    if (/mac/.test(ua)) return find(/\.dmg$/i) ?? find(/\.app\.tar\.gz$/i);
    return find(/\.appimage$/i) ?? find(/\.deb$/i) ?? find(/\.rpm$/i);
  });

  async function update(): Promise<void> {
    if (!asset || !info || phase !== "idle") return;
    error = null;
    phase = "busy";
    try {
      const path = await invoke<string>("download_update_verified", {
        url: asset.url,
        fileName: asset.name,
        sha256: info.sha256 ?? null,
      });
      journalInfo("updater", `Обновление скачано: ${asset.name}`);
      const mode = await invoke<string>("install_update", { path });
      journalInfo("updater", `Обновление установлено (${mode})`);
      if (mode === "manual") {
        // Установщик сохранён на диск — игрок запускает его сам.
        phase = "manual";
      }
      // portable/run: лаунчер перезапустится или установщик всё перехватит — окно закроется вместе с ним.
    } catch (err) {
      error = errorText(err, "Не удалось обновить лаунчер");
      journalError("updater", error);
      phase = "idle";
    }
  }

  async function check(): Promise<void> {
    if (!isTauri()) return;
    try {
      void invoke("cleanup_updates").catch(() => {});
      const res = await invoke<UpdateInfo>("check_update_prefer_server");
      if (res.updateAvailable) {
        info = res;
        journalInfo("updater", `Найдено обновление ${res.current} → ${res.latest}`);
      }
    } catch {
      // Нет сети или GitHub недоступен — окно тихо пропускаем (вручную проверку можно сделать в настройках).
    }
  }

  onMount(() => {
    if (!settings.config.autoUpdate) return;
    // Небольшая задержка, чтобы проверка не пересекалась со стартовыми запросами.
    const timer = setTimeout(() => void check(), 4000);
    return () => clearTimeout(timer);
  });
</script>

{#if info && !dismissed}
  <div
    class="fixed inset-0 z-[80] flex items-center justify-center bg-coal-950/95 p-4 backdrop-blur-md"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="update-modal-title"
  >
    <div class="relative w-full max-w-xl rounded-2xl border border-white/10 bg-coal-900 p-7 shadow-2xl">
      <button
        type="button"
        onclick={() => (dismissed = true)}
        class="absolute top-4 right-4 grid h-8 w-8 place-items-center rounded-full bg-coal-800 text-sand-300 transition hover:bg-coal-700 hover:text-sand-50"
        aria-label="Закрыть окно"
      >
        <svg class="h-3.5 w-3.5" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
          <path d="M3 3l8 8M11 3l-8 8" stroke-linecap="round" />
        </svg>
      </button>
      <img src="/img/phoenix.webp" alt="" class="mx-auto h-10 w-10 object-contain" draggable="false" />
      <h1 id="update-modal-title" class="mt-2 text-center text-xl font-extrabold text-sand-50">
        Вышло обновление лаунчера!
      </h1>
      <p class="mt-1 text-center text-xs text-sand-500">Доступна версия {info.latest} · у вас {info.current}</p>
      <p class="mt-4 mb-1.5 text-xs font-semibold text-sand-300">Нововведения в версии {info.latest}:</p>
      <div class="max-h-48 overflow-y-auto rounded-xl border border-white/10 bg-coal-800 p-4">
        <ul class="space-y-1.5">
          {#each notes as note}
            <li class="flex gap-2 text-sm leading-relaxed text-sand-100">
              <span class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-ember-400" aria-hidden="true"></span>
              <span>{note}</span>
            </li>
          {/each}
        </ul>
      </div>
      {#if error}
        <p class="mt-2 text-xs font-semibold text-red-300">{error}</p>
      {/if}
      {#if phase === "manual"}
        <p class="mt-2 text-xs text-sand-300" role="status">Установщик сохранён — откройте его, чтобы завершить установку.</p>
      {:else if !asset}
        <p class="mt-2 text-xs text-sand-500">
          Не найден установщик для вашей платформы —
          <button
            type="button"
            class="font-semibold text-ember-300 underline hover:text-ember-200"
            onclick={() => void openExternal(info!.pageUrl)}
          >
            открыть страницу релиза
          </button>
        </p>
      {/if}
      <div class="mt-5 flex justify-center">
        <button
          type="button"
          onclick={update}
          disabled={phase === "busy" || !asset}
          class="ember-glow rounded-xl bg-gradient-to-b from-ember-400 to-ember-500 px-10 py-2.5 text-sm font-bold text-white transition hover:brightness-110 disabled:opacity-50"
        >
          {phase === "busy" ? "Обновляем…" : "Обновить"}
        </button>
      </div>
    </div>
  </div>
{/if}