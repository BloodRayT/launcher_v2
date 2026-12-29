<script lang="ts">
  // Нижняя панель (telemetry bar): серверы, игроки, статус запуска / готовность, версия.
  import { onMount } from "svelte";
  import {
    currentBuild,
    isLaunchBusy,
    launch,
    type LaunchStatus,
  } from "#lib/stores/launch.svelte.ts";
  import {
    disposeServersStore,
    initServersStore,
    serversStatus,
  } from "#lib/stores/servers.svelte.ts";
  import { initSettingsStore, settings } from "#lib/stores/settings.svelte.ts";
  import { nav } from "#lib/stores/nav.svelte.ts";

  const SEGMENTS = 8;
  const version = $derived(`v${settings.version}`);

  // Скрытый вход в админ-кабинет: 7 кликов по номеру версии за 3 секунды.
  let versionClicks = $state(0);
  let versionTimer: ReturnType<typeof setTimeout> | undefined;
  function onVersionClick() {
    versionClicks += 1;
    clearTimeout(versionTimer);
    versionTimer = setTimeout(() => (versionClicks = 0), 3000);
    if (versionClicks >= 7) {
      versionClicks = 0;
      clearTimeout(versionTimer);
      nav.adminOpen = true;
    }
  }

  const busy = $derived(isLaunchBusy());
  const build = $derived(currentBuild());
  const status = $derived<LaunchStatus>(launch.status);

  // --- Мониторинг play.fenixcraft.ru (Rust-цикл → событие servers-status) ---

  const snapshot = $derived(serversStatus.snapshot);
  const serverOnline = $derived((snapshot?.onlineServers ?? 0) > 0);
  const serversLabel = $derived(snapshot ? `${snapshot.onlineServers}/${snapshot.totalServers}` : "…");
  const playersLabel = $derived(
    snapshot && serverOnline ? `${snapshot.totalPlayers}/${snapshot.maxPlayers}` : "—",
  );
  const monitorTitle = $derived.by(() => {
    const server = snapshot?.servers[0];
    if (!snapshot || !server) return "Мониторинг play.fenixcraft.ru…";
    const time = new Date(snapshot.updatedAt).toLocaleTimeString("ru-RU");
    const parts = [`${server.name} · ${server.address}`, server.online ? "онлайн" : "недоступен"];
    if (server.version) parts.push(server.version);
    if (server.latencyMs != null) parts.push(`${server.latencyMs} мс`);
    if (serversStatus.error) parts.push("ошибка обновления");
    parts.push(`обновлено ${time}`);
    return parts.join(" · ");
  });

  // Сколько делений «пилюли» закрашено: только во время запуска (прогресс-бар
  // виден лишь при «Играть»/установке, в idle-состоянии индикатора нет).
  const litSegments = $derived(
    Math.min(SEGMENTS, Math.ceil((Math.min(100, Math.max(0, launch.progress)) / 100) * SEGMENTS)),
  );

  onMount(() => {
    void initServersStore();
    void initSettingsStore();
    return () => disposeServersStore();
  });
</script>

<footer
  class="flex h-10 shrink-0 items-center gap-6 border-t border-white/5 bg-coal-900 px-5 text-xs text-sand-300"
>
  <div class="flex items-center gap-2" title={monitorTitle}>
    <svg
      class="h-3.5 w-3.5 {serverOnline ? 'text-online' : 'text-sand-500'}"
      viewBox="0 0 16 16"
      fill="currentColor"
      aria-hidden="true"
    >
      <rect x="2" y="9" width="3" height="5" rx="0.5" />
      <rect x="6.5" y="6" width="3" height="8" rx="0.5" />
      <rect x="11" y="3" width="3" height="11" rx="0.5" />
    </svg>
    Серверы: <span class="font-semibold tabular-nums text-sand-50">{serversLabel}</span>
  </div>

  <div class="flex items-center gap-2" title={monitorTitle}>
    <svg
      class="h-3.5 w-3.5 {serverOnline ? 'text-online' : 'text-sand-500'}"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      stroke-width="1.3"
      aria-hidden="true"
    >
      <circle cx="5.5" cy="5" r="2.5" />
      <path d="M1.5 13c.8-2.5 2.2-3.5 4-3.5s3.2 1 4 3.5M10.5 5.5a2 2 0 110-4M12 9.8c1.2.5 2 1.5 2.5 3.2" stroke-linecap="round" />
    </svg>
    Игроков: <span class="font-semibold tabular-nums text-sand-50">{playersLabel}</span>
  </div>

  <div class="flex-1"></div>

  <!-- Статус запуска / готовность клиента -->
  <div class="flex min-w-0 items-center justify-end" aria-live="polite">
    {#if busy}
      <div class="flex min-w-0 items-center gap-2.5">
        <span class="max-w-[220px] truncate text-online">{launch.stageText}</span>
        <div
          class="flex shrink-0 gap-0.5 rounded-full bg-coal-700 p-1"
          role="progressbar"
          aria-label="Прогресс запуска"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(launch.progress)}
        >
          {#each Array(SEGMENTS) as _, i}
            <span
              class="h-1.5 w-2.5 rounded-full transition-colors duration-300 {i < litSegments
                ? 'bg-online'
                : 'bg-coal-600'}"
            ></span>
          {/each}
        </div>
        <span class="w-8 shrink-0 text-right tabular-nums text-online/80">{Math.round(launch.progress)}%</span>
      </div>
    {:else if status === "running"}
      <div class="flex items-center gap-2 font-medium text-online">
        <span class="h-2 w-2 shrink-0 rounded-full bg-online shadow-[0_0_8px_var(--color-online)]"></span>
        <span class="truncate">{launch.stageText} · {build.name}</span>
      </div>
    {:else if status === "error" && launch.error}
      <div class="flex max-w-[360px] items-center gap-2 font-medium text-offline" title={launch.error}>
        <svg class="h-3.5 w-3.5 shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
          <circle cx="8" cy="8" r="6.2" />
          <path d="M8 4.8v3.8M8 11.2h.01" stroke-linecap="round" />
        </svg>
        <span class="truncate">{launch.error}</span>
      </div>
    {:else}
      <div class="flex items-center gap-2 font-medium text-online">
        <svg class="h-3 w-3 text-online" viewBox="0 0 12 12" fill="currentColor">
          <path d="M6 0l6 6-6 6-6-6z" />
        </svg>
        Готов к запуску
      </div>
    {/if}
  </div>

  <button
    type="button"
    onclick={onVersionClick}
    class="shrink-0 font-semibold text-sand-500 transition-colors hover:text-sand-300"
    title="FenixCraft"
  >{version}</button>
</footer>
