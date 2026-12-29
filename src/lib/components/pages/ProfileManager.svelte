<script lang="ts">
  // Менеджер сборок: список профилей из profiles.json (Rust), установка версии
  // и загрузчика, содержимое инстанса, установка модов/шейдеров/ресурс-паков
  // с Modrinth, добавление локальных jar/zip и открытие папки инстанса.
  import { onMount } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import { BUILDS, deleteProfile, installProfile, launch, refreshProfiles } from "#lib/stores/launch.svelte.ts";
  import { go } from "#lib/stores/nav.svelte.ts";
  import { journalError, journalInfo } from "#lib/stores/journal.svelte.ts";
  import { errorText } from "#lib/utils/platform.ts";

  type InstalledFile = { name: string; kind: string; size: number };
  type ModrinthHit = {
    project_id: string;
    slug: string;
    title: string;
    description: string;
    author: string;
    icon_url: string | null;
    downloads: number;
  };
  type SearchResult = { hits: ModrinthHit[]; total: number; offset: number; limit: number };

  let selectedId = $state<string | null>(null);
  let files = $state<InstalledFile[]>([]);
  let filesLoading = $state(false);
  let actionBusy = $state<string | null>(null);
  let notice = $state<string | null>(null);

  let modQuery = $state("");
  let modType = $state<"mod" | "shader" | "resourcepack">("mod");
  let hits = $state<ModrinthHit[]>([]);
  let searching = $state(false);
  let searchError = $state<string | null>(null);

  const selected = $derived(BUILDS.find((b) => b.id === selectedId) ?? null);

  const LOADERS = new Set(["fabric", "quilt", "forge", "neoforge"]);
  const loaderForSearch = $derived.by(() => {
    if (!selected || modType !== "mod") return null;
    const l = selected.loader.trim().toLowerCase();
    return LOADERS.has(l) ? l : null;
  });

  async function loadFiles() {
    if (!isTauri() || !selectedId) return;
    filesLoading = true;
    try {
      files = await invoke<InstalledFile[]>("list_installed_modrinth", { profileId: selectedId });
    } catch (err) {
      notice = errorText(err, "Не удалось прочитать файлы сборки");
    } finally {
      filesLoading = false;
    }
  }

  $effect(() => {
    const id = selectedId;
    files = [];
    hits = [];
    searchError = null;
    notice = null;
    if (id) void loadFiles();
  });

  onMount(() => {
    void refreshProfiles();
  });

  function formatSize(size: number): string {
    if (size >= 1024 * 1024) return `${(size / (1024 * 1024)).toFixed(1)} МБ`;
    if (size >= 1024) return `${Math.round(size / 1024)} КБ`;
    return `${size} Б`;
  }

  function kindLabel(kind: string): string {
    if (kind === "shader") return "Шейдер";
    if (kind === "resourcepack") return "Ресурс-пак";
    return "Мод";
  }

  async function handleInstall() {
    if (!selectedId || actionBusy) return;
    actionBusy = "install";
    notice = null;
    try {
      const ok = await installProfile(selectedId);
      notice = ok ? "Minecraft и загрузчик установлены." : "Не удалось установить сборку — подробности в журнале.";
    } finally {
      actionBusy = null;
    }
  }

  async function handleDelete() {
    if (!selectedId || actionBusy) return;
    if (!confirm(`Удалить сборку «${selected?.name ?? selectedId}» вместе с файлами инстанса?`)) return;
    actionBusy = "delete";
    try {
      const ok = await deleteProfile(selectedId);
      if (ok) {
        selectedId = null;
        notice = null;
      } else {
        notice = "Не удалось удалить сборку (официальные сборки удалять нельзя).";
      }
    } finally {
      actionBusy = null;
    }
  }

  async function openFolder() {
    if (!selectedId || !isTauri()) return;
    try {
      await invoke("open_instance_dir", { profileId: selectedId });
    } catch (err) {
      notice = errorText(err, "Не удалось открыть папку сборки");
    }
  }

  async function searchMods() {
    if (!selected || searching || !isTauri()) return;
    searching = true;
    searchError = null;
    try {
      const result = await invoke<SearchResult>("search_modrinth", {
        query: modQuery.trim(),
        projectType: modType,
        mcVersion: modType === "mod" ? selected.minecraft : null,
        loader: loaderForSearch,
        offset: 0,
        limit: 12,
      });
      hits = result.hits ?? [];
      if (hits.length === 0) searchError = "Ничего не найдено по этому запросу.";
      journalInfo("builds", `Modrinth: найден${hits.length === 1 ? "" : "о"} ${hits.length} результат(ов) для «${modQuery.trim() || "все"}»`);
    } catch (err) {
      searchError = errorText(err, "Поиск Modrinth не удался");
    } finally {
      searching = false;
    }
  }

  async function installHit(hit: ModrinthHit) {
    if (!selectedId || actionBusy) return;
    actionBusy = `mod:${hit.project_id}`;
    notice = null;
    try {
      const installed = await invoke<string[]>("install_modrinth", {
        profileId: selectedId,
        projectId: hit.project_id,
        versionId: null,
      });
      notice = `«${hit.title}» установлен${installed.length > 1 ? ` (файлов: ${installed.length}, включая зависимости)` : ""}.`;
      journalInfo("builds", `Установлен проект Modrinth ${hit.project_id}: ${installed.join(", ")}`);
      await loadFiles();
    } catch (err) {
      notice = errorText(err, "Не удалось установить проект");
      journalError("builds", String(err));
    } finally {
      actionBusy = null;
    }
  }

  async function removeFile(file: InstalledFile) {
    if (!selectedId || actionBusy) return;
    actionBusy = `rm:${file.name}`;
    try {
      await invoke("remove_installed_file", { profileId: selectedId, kind: file.kind, name: file.name });
      await loadFiles();
    } catch (err) {
      notice = errorText(err, "Не удалось удалить файл");
    } finally {
      actionBusy = null;
    }
  }

  async function addLocal() {
    if (!selectedId || !isTauri()) return;
    try {
      const picked = await open({
        multiple: false,
        title: "Выберите мод или ресурс-пак",
        filters: [{ name: "Minecraft (jar/zip)", extensions: ["jar", "zip"] }],
      });
      if (typeof picked !== "string" || !picked.trim()) return;
      actionBusy = "local";
      const added = await invoke<string>("add_local_content", {
        profileId: selectedId,
        sourcePath: picked,
        kind: modType,
      });
      notice = `Файл добавлен: ${added}`;
      await loadFiles();
    } catch (err) {
      notice = errorText(err, "Не удалось добавить файл");
    } finally {
      actionBusy = null;
    }
  }

  function playSelected() {
    if (!selected) return;
    launch.buildId = selected.id;
    go("play");
  }

  const inputClass =
    "glass-input min-w-0 flex-1 rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60";
  const actionClass =
    "shrink-0 rounded-xl px-4 py-2.5 text-sm font-semibold transition-colors disabled:cursor-progress disabled:opacity-60";
</script>

{#if selected}
  <div class="mb-3 flex shrink-0 flex-wrap items-center gap-2">
    <button
      type="button"
      onclick={() => (selectedId = null)}
      class="rounded-xl bg-coal-800 px-3.5 py-2 text-xs font-semibold text-sand-200 transition-colors hover:bg-coal-700 hover:text-sand-50"
    >
      ← К сборкам
    </button>
    <span class="text-sm font-bold text-sand-50">{selected.name}</span>
    <span class="text-[11px] text-sand-500">
      Minecraft {selected.minecraft} · {selected.loader}
      {selected.installed ? " · установлена" : " · не установлена"}
    </span>
  </div>

  <div class="thin-scroll min-h-0 flex-1 overflow-y-auto pr-2">
    <div class="glass rounded-2xl p-5">
      <p class="text-sm leading-relaxed text-sand-300">{selected.description || "Локальная сборка."}</p>
      <div class="mt-3 flex flex-wrap gap-2">
        <button type="button" onclick={playSelected} class="{actionClass} bg-gradient-to-b from-amber-300 to-amber-500 text-amber-950 hover:brightness-105">
          Запустить
        </button>
        <button
          type="button"
          onclick={() => void handleInstall()}
          disabled={actionBusy !== null}
          class="{actionClass} bg-coal-700 text-sand-50 hover:bg-coal-600"
        >
          {actionBusy === "install" ? "Установка…" : selected.installed ? "Переустановить" : "Установить"}
        </button>
        <button
          type="button"
          onclick={() => void openFolder()}
          class="{actionClass} bg-coal-700 text-sand-50 hover:bg-coal-600"
        >
          Открыть папку
        </button>
        <button
          type="button"
          onclick={() => void handleDelete()}
          disabled={actionBusy !== null}
          class="{actionClass} border border-offline/30 bg-offline/10 text-offline hover:bg-offline/20"
        >
          Удалить
        </button>
      </div>
      {#if notice}
        <p class="mt-3 rounded-xl border border-ember-400/30 bg-ember-500/10 px-3 py-2 text-xs text-ember-200" role="status">
          {notice}
        </p>
      {/if}
    </div>

    <!-- Установленное содержимое -->
    <h2 class="mt-4 mb-2 text-base font-bold text-sand-50">
      Установленные файлы ({files.length})
    </h2>
    {#if !isTauri()}
      <p class="text-xs text-sand-500">Список файлов доступен только в приложении.</p>
    {:else if filesLoading}
      <p class="text-xs text-sand-400">Загружаем список файлов…</p>
    {:else if files.length === 0}
      <p class="text-sm text-sand-500">Пока пусто — установите мод, шейдер или ресурс-пак ниже.</p>
    {:else}
      <div class="space-y-1.5">
        {#each files as file (file.kind + "/" + file.name)}
          <div class="flex items-center gap-3 rounded-xl border border-white/10 bg-coal-800/70 px-3 py-2">
            <span class="shrink-0 rounded-md bg-coal-700/80 px-2 py-0.5 text-[10px] font-semibold text-sand-300">
              {kindLabel(file.kind)}
            </span>
            <span class="min-w-0 flex-1 truncate font-mono text-xs text-sand-200">{file.name}</span>
            <span class="shrink-0 text-[11px] text-sand-500 tabular-nums">{formatSize(file.size)}</span>
            <button
              type="button"
              onclick={() => void removeFile(file)}
              disabled={actionBusy !== null}
              class="shrink-0 rounded-lg px-2.5 py-1 text-xs font-semibold text-sand-500 transition-colors hover:bg-white/5 hover:text-offline disabled:opacity-50"
            >
              Удалить
            </button>
          </div>
        {/each}
      </div>
    {/if}

    <!-- Modrinth в инстанс -->
    <h2 class="mt-5 mb-2 text-base font-bold text-sand-50">Добавить из Modrinth</h2>
    <div class="glass rounded-2xl p-4">
      <div class="mb-2 flex flex-wrap items-center gap-2">
        {#each [{ id: "mod", label: "Моды" }, { id: "shader", label: "Шейдеры" }, { id: "resourcepack", label: "Ресурс-паки" }] as t (t.id)}
          <button
            type="button"
            onclick={() => {
              modType = t.id as "mod" | "shader" | "resourcepack";
              hits = [];
              searchError = null;
            }}
            class="rounded-xl border px-3.5 py-1.5 text-xs font-semibold transition-colors {modType === t.id
              ? 'glass-active border-ember-400/60 bg-coal-700 text-sand-50'
              : 'border-white/10 bg-coal-800 text-sand-300 hover:border-white/20 hover:text-sand-50'}"
          >
            {t.label}
          </button>
        {/each}
      </div>
      <form
        class="flex flex-wrap items-center gap-2"
        onsubmit={(event) => {
          event.preventDefault();
          void searchMods();
        }}
      >
        <input bind:value={modQuery} placeholder="Название проекта на Modrinth" class={inputClass} />
        <button
          type="submit"
          disabled={searching || !isTauri()}
          class="shrink-0 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-progress disabled:opacity-60"
        >
          {searching ? "Поиск…" : "Найти"}
        </button>
        <button
          type="button"
          onclick={() => void addLocal()}
          disabled={actionBusy !== null || !isTauri()}
          class="shrink-0 rounded-xl bg-coal-700 px-4 py-2.5 text-xs font-semibold text-sand-50 transition-colors hover:bg-coal-600 disabled:opacity-60"
          title="Добавить локальный jar/zip в папку выбранного типа"
        >
          Из файла…
        </button>
      </form>
      {#if searchError}
        <p class="mt-2 text-xs text-sand-400">{searchError}</p>
      {/if}
      {#if hits.length > 0}
        <div class="mt-3 grid grid-cols-1 gap-2 md:grid-cols-2">
          {#each hits as hit (hit.project_id)}
            <div class="flex items-start gap-3 rounded-xl border border-white/10 bg-coal-800/70 p-3">
              {#if hit.icon_url}
                <img src={hit.icon_url} alt="" class="h-10 w-10 shrink-0 rounded-lg object-cover" loading="lazy" />
              {:else}
                <div class="grid h-10 w-10 shrink-0 place-items-center rounded-lg bg-coal-700 text-sm font-bold text-ember-300">
                  {hit.title.slice(0, 1).toUpperCase()}
                </div>
              {/if}
              <div class="min-w-0 flex-1">
                <div class="truncate text-sm font-bold text-sand-50">{hit.title}</div>
                <div class="truncate text-[11px] text-sand-500">от {hit.author}</div>
                <p class="mt-1 line-clamp-2 text-[11px] leading-snug text-sand-300">{hit.description}</p>
              </div>
              <button
                type="button"
                onclick={() => void installHit(hit)}
                disabled={actionBusy !== null}
                class="shrink-0 rounded-lg bg-ember-500/20 px-2.5 py-1.5 text-[11px] font-semibold text-ember-200 transition-colors hover:bg-ember-500/30 disabled:cursor-progress disabled:opacity-60"
              >
                {actionBusy === `mod:${hit.project_id}` ? "…" : "Установить"}
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>
{:else}
  <div class="thin-scroll min-h-0 flex-1 space-y-2 overflow-y-auto pr-2">
    {#each BUILDS as profile (profile.id)}
      <div class="glass flex items-center gap-4 rounded-2xl p-4">
        <div class="font-display grid h-12 w-12 shrink-0 place-items-center rounded-xl bg-gradient-to-br from-ember-400 to-ember-600 text-lg font-extrabold text-white">
          {profile.name.slice(0, 1).toUpperCase()}
        </div>
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-baseline gap-x-3">
            <span class="text-sm font-bold text-sand-50">{profile.name}</span>
            <span class="text-[11px] text-sand-500">Minecraft {profile.minecraft} · {profile.loader}</span>
            {#if profile.installed}
              <span class="rounded-md bg-online/15 px-1.5 py-0.5 text-[10px] font-semibold text-online">установлена</span>
            {/if}
          </div>
          <p class="mt-1 line-clamp-1 text-xs text-sand-300">{profile.description}</p>
        </div>
        <button
          type="button"
          onclick={() => (selectedId = profile.id)}
          class="shrink-0 rounded-xl bg-coal-700 px-4 py-2 text-xs font-semibold text-sand-50 transition-colors hover:bg-coal-600"
        >
          Управление
        </button>
        <button
          type="button"
          onclick={() => {
            launch.buildId = profile.id;
            go("play");
          }}
          class="shrink-0 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2 text-xs font-bold text-amber-950 transition hover:brightness-105"
        >
          Играть
        </button>
      </div>
    {/each}
    <p class="pt-2 text-[11px] leading-relaxed text-sand-500">
      Сборки из Modrinth (.mrpack) и каталога сообщества появляются здесь после установки.
    </p>
  </div>
{/if}
