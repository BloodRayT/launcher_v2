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
    <!-- Окно нарисовано ассетом пользователя (static/img/update-window.webp):
         версия и нововведения живут на информационной панели, кнопки — поверх
         запечённых. Пропорции контейнера = пропорциям картинки (3:4), координаты
         оверлеев в процентах попадают точно в дизайн. -->
    <div class="relative aspect-[3/4] h-[min(94vh,1080px)]" style="container-type: size">
      <h1 id="update-modal-title" class="sr-only">Вышло обновление лаунчера!</h1>
      <img src="/img/update-window.webp" alt="" class="absolute inset-0 h-full w-full object-contain" draggable="false" />

      <button
        type="button"
        onclick={() => (dismissed = true)}
        class="absolute left-[83.9%] top-[23.1%] aspect-square w-[7%] rounded-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-ember-300"
        aria-label="Закрыть окно"
      ></button>

      <div class="absolute left-[11.5%] top-[51%] flex h-[23%] w-[77.5%] flex-col gap-[1.2cqw] rounded-2xl border border-white/10 bg-[#20130e]/95 p-[3%]">
        <p class="text-[2cqw] font-bold text-sand-50">
          Доступна новая версия: <span class="text-ember-300">{info.name} v{info.latest}</span>
        </p>
        <div class="min-h-0 flex-1 overflow-y-auto pr-[1%]">
          <ul class="space-y-[0.8cqw]">
            {#each notes as note}
              <li class="flex gap-[1.5cqw] text-[1.9cqw] leading-snug text-sand-100">
                <span class="mt-[0.9cqw] h-[0.9cqw] w-[0.9cqw] shrink-0 rounded-full bg-ember-400" aria-hidden="true"></span>
                <span>{note}</span>
              </li>
            {/each}
          </ul>
        </div>
        <p class="text-[1.7cqw] text-sand-400">Пожалуйста, обновите лаунчер, чтобы продолжить игру.</p>
        {#if error}
          <p class="text-[1.7cqw] font-semibold text-red-300">{error}</p>
        {/if}
        {#if phase === "manual"}
          <p class="text-[1.7cqw] text-sand-300" role="status">Установщик сохранён — откройте его, чтобы завершить установку.</p>
        {/if}
        {#if !asset}
          <p class="text-[1.7cqw] text-sand-500">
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
      </div>

      <button
        type="button"
        onclick={() => (dismissed = true)}
        class="absolute left-[19.8%] top-[75.6%] h-[6.4%] w-[29%] rounded-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-white"
        aria-label="Закрыть"
      ></button>
      <button
        type="button"
        onclick={update}
        disabled={phase === "busy" || !asset}
        class="absolute left-[50.5%] top-[75.6%] h-[6.4%] w-[29.6%] rounded-full focus-visible:outline focus-visible:outline-2 focus-visible:outline-white"
        aria-label="Обновить"
      >
        {#if phase === "busy" || !asset}
          <span class="absolute inset-0 rounded-full bg-coal-950/50" aria-hidden="true"></span>
        {/if}
      </button>
    </div>
  </div>
{/if}