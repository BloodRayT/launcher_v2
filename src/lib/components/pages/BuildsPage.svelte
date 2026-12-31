<script lang="ts">
  // Раздел «Сборки»: каталог сообщества FenixCraft и поиск сборок на Modrinth
  // (фильтры по версии/загрузчику/категории, сортировка, страницы и «Показать ещё»).
  import { onMount } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";
  import { COMMUNITY_BUILDS, type CommunityBuild } from "#lib/data/catalog.ts";
  import { BUILDS, launch, refreshProfiles, selectBuild as pickLaunchBuild } from "#lib/stores/launch.svelte.ts";
  import { go } from "#lib/stores/nav.svelte.ts";
  import { journalError, journalInfo, journalWarn } from "#lib/stores/journal.svelte.ts";
  import { errorText, openExternal } from "#lib/utils/platform.ts";
  import ProfileManager from "#lib/components/pages/ProfileManager.svelte";

  type ModrinthHit = {
    project_id: string;
    slug: string;
    title: string;
    description: string;
    author: string;
    icon_url: string | null;
    downloads: number;
    follows: number;
    categories: string[];
    date_created: string;
    date_modified: string;
  };

  type ModrinthIndex = "relevance" | "downloads" | "follows" | "newest" | "updated";
  type ModrinthOrder = "desc" | "asc";

  const MODRINTH_PAGE_SIZE = 18;
  const MODRINTH_MAX_ITEMS = 10000; // ограничение выдачи поиска Modrinth

  const MODRINTH_SORTS: Array<{ id: ModrinthIndex; label: string }> = [
    { id: "relevance", label: "Популярность" },
    { id: "downloads", label: "Скачивания" },
    { id: "follows", label: "Рейтинг (подписчики)" },
    { id: "newest", label: "Дата выхода" },
    { id: "updated", label: "Дата обновления" },
  ];

  const MODRINTH_VERSIONS = [
    "26.4.1",
    "26.4",
    "26.3",
    "26.2",
    "26.1.2",
    "26.1.1",
    "26.1",
    "1.21.11",
    "1.21.10",
    "1.21.9",
    "1.21.8",
    "1.21.7",
    "1.21.6",
    "1.21.5",
    "1.21.4",
    "1.21.3",
    "1.21.2",
    "1.21.1",
    "1.21",
    "1.20.6",
    "1.20.4",
    "1.20.1",
    "1.19.4",
    "1.18.2",
    "1.16.5",
  ];

  const MODRINTH_LOADERS: Array<{ id: string; label: string }> = [
    { id: "", label: "Любой загрузчик" },
    { id: "fabric", label: "Fabric" },
    { id: "quilt", label: "Quilt" },
    { id: "forge", label: "Forge" },
    { id: "neoforge", label: "NeoForge" },
  ];

  const MODRINTH_CATEGORIES: Array<{ id: string; label: string }> = [
    { id: "", label: "Все категории" },
    { id: "adventure", label: "Приключения" },
    { id: "challenging", label: "Сложные" },
    { id: "combat", label: "Сражения" },
    { id: "kitchen-sink", label: "Всё сразу" },
    { id: "lightweight", label: "Лёгкие" },
    { id: "magic", label: "Магия" },
    { id: "multiplayer", label: "Для игры с друзьями" },
    { id: "optimization", label: "Оптимизация" },
    { id: "quests", label: "Квесты" },
    { id: "technology", label: "Технологии" },
  ];

  let tab = $state<"community" | "modrinth" | "profiles">("community");
  let selectedId = $state<string | null>(null);

  // --- Сообщество FenixCraft ---
  let communityQuery = $state("");
  let communitySort = $state<"rating" | "downloads" | "name">("rating");
  let installNotice = $state<string | null>(null);
  let communityList = $state<CommunityBuild[]>(COMMUNITY_BUILDS);
  let communityFromServer = $state(false);
  let installingBuild = $state(false);

  // --- Установка сборок (Modrinth / .mrpack) ---
  let installingProject = $state<string | null>(null);
  let mrInstallNotice = $state<string | null>(null);

  /** Сборки сообщества с бекенда `/api/launcher/modpacks`; при недоступности — локальный каталог. */
  async function loadCommunityPacks() {
    if (!isTauri()) return;
    try {
      const res = await invoke<unknown>("list_community_packs", { query: null, mcVersion: null });
      const raw = Array.isArray(res)
        ? res
        : res && typeof res === "object" && Array.isArray((res as { packs?: unknown[] }).packs)
          ? (res as { packs: unknown[] }).packs
          : res && typeof res === "object" && Array.isArray((res as { items?: unknown[] }).items)
            ? (res as { items: unknown[] }).items
            : null;
      if (!raw || raw.length === 0) return;
      const mapped: CommunityBuild[] = raw
        .filter((item): item is Record<string, unknown> => Boolean(item) && typeof item === "object")
        .map((item, index) => {
          const name = String(item.name ?? item.title ?? `Сборка #${index + 1}`);
          return {
            id: String(item.id ?? index),
            name,
            letter: name.slice(0, 1).toUpperCase(),
            author: String(item.author ?? item.owner ?? "FenixCraft"),
            minecraft: String(item.mc ?? item.mc_version ?? item.minecraft ?? "—"),
            loader: String(item.loader ?? "vanilla"),
            modsCount: Number(item.mods_count ?? item.modsCount ?? 0),
            updated: String(item.updated ?? item.updated_at ?? ""),
            rating: Number(item.rating ?? 0),
            reviews: Number(item.reviews ?? 0),
            downloads: String(item.downloads ?? 0),
            description: String(item.description ?? ""),
            tags: Array.isArray(item.tags) ? item.tags.map(String).slice(0, 6) : [],
            mods: Array.isArray(item.mods) ? item.mods.map(String).slice(0, 32) : [],
          };
        });
      if (mapped.length > 0) {
        communityList = mapped;
        communityFromServer = true;
        journalInfo("builds", `Каталог сообщества загружен с сервера: ${mapped.length} сборок`);
      }
    } catch {
      // бекенд каталога недоступен — остаёмся на локальном каталоге
    }
  }

  onMount(() => {
    void loadCommunityPacks();
  });

  async function installModrinthPack(hit: ModrinthHit) {
    if (installingProject) return;
    installingProject = hit.project_id;
    mrInstallNotice = null;
    try {
      const profile = await invoke<{ name: string }>("install_modrinth_modpack", {
        projectId: hit.project_id,
        versionId: null,
      });
      await refreshProfiles();
      mrInstallNotice = `Сборка «${profile.name}» установлена — откройте вкладку «Мои сборки», чтобы играть или добавить моды.`;
      journalInfo("builds", `Modrinth: установлен модпак ${hit.title}`);
    } catch (err) {
      mrInstallNotice = errorText(err, "Не удалось установить модпак");
      journalError("builds", `Установка ${hit.title}: ${mrInstallNotice}`);
    } finally {
      installingProject = null;
    }
  }

  async function installMrpackFile() {
    if (!isTauri()) {
      mrInstallNotice = "Установка .mrpack доступна только в приложении.";
      return;
    }
    try {
      const picked = await open({
        multiple: false,
        title: "Выберите файл .mrpack",
        filters: [{ name: "Modrinth Modpack", extensions: ["mrpack"] }],
      });
      if (typeof picked !== "string" || !picked.trim()) return;
      installingProject = "__file__";
      mrInstallNotice = null;
      const contents = await invoke<{ name: string; mc: string; loader: string; files: { clientUnsupported: boolean }[]; overrides: string[] }>(
        "inspect_mrpack",
        { source: picked },
      );
      const files = contents.files.filter((f) => !f.clientUnsupported).length;
      journalInfo("builds", `.mrpack: «${contents.name}», MC ${contents.mc}, ${contents.loader}, файлов ${files}, overrides ${contents.overrides.length}`);
      const profile = await invoke<{ name: string }>("install_mrpack", { source: picked });
      await refreshProfiles();
      mrInstallNotice = `Сборка «${profile.name}» установлена (файлов: ${files}).`;
      journalInfo("builds", `.mrpack установлен: ${profile.name}`);
    } catch (err) {
      mrInstallNotice = errorText(err, "Не удалось установить .mrpack");
      journalError("builds", mrInstallNotice);
    } finally {
      installingProject = null;
    }
  }

  // --- Отзывы (локальные, до подключения API) ---
  type Review = { id: number; buildId: string; author: string; rating: number; date: string; text: string };
  let reviews = $state<Review[]>([]);
  let reviewRating = $state(5);
  let reviewText = $state("");
  let nextReviewId = 1;

  // --- Modrinth ---
  let modrinthQuery = $state("");
  let modrinthSort = $state<ModrinthIndex>("relevance");
  let modrinthOrder = $state<ModrinthOrder>("desc");
  let modrinthVersion = $state("");
  let modrinthLoader = $state("");
  let modrinthCategory = $state("");
  let modrinthHits = $state<ModrinthHit[]>([]);
  let modrinthTotal = $state(0);
  let modrinthPage = $state(1);
  let modrinthLoading = $state(false);
  let modrinthLoadingMore = $state(false);
  let modrinthError = $state<string | null>(null);
  let modrinthLoaded = false;
  /** Сколько позиций уже запрошено с сервера (для «Показать ещё»). */
  let modrinthFetched = 0;
  let listEl: HTMLDivElement | undefined = $state();

  function parseDownloads(label: string): number {
    const value = Number.parseFloat(label.replace(",", "."));
    if (label.toUpperCase().includes("K")) return Math.round(value * 1000);
    if (label.toUpperCase().includes("M")) return Math.round(value * 1_000_000);
    return Number.isFinite(value) ? value : 0;
  }

  const filteredCommunity = $derived.by(() => {
    const q = communityQuery.trim().toLowerCase();
    const list = communityList.filter(
      (b) =>
        !q ||
        b.name.toLowerCase().includes(q) ||
        b.author.toLowerCase().includes(q) ||
        b.tags.some((tag) => tag.toLowerCase().includes(q)),
    );
    const sorted = [...list];
    if (communitySort === "downloads") sorted.sort((a, b) => parseDownloads(b.downloads) - parseDownloads(a.downloads));
    else if (communitySort === "name") sorted.sort((a, b) => a.name.localeCompare(b.name, "ru"));
    else sorted.sort((a, b) => b.rating - a.rating);
    return sorted;
  });

  const selected = $derived(communityList.find((b) => b.id === selectedId) ?? null);
  const selectedReviews = $derived(reviews.filter((r) => r.buildId === selectedId));
  const currentAuthor = $derived(
    launch.accountMode === "microsoft"
      ? launch.msNick
      : launch.accountMode === "ely"
        ? launch.elyNick
        : launch.offlineNick,
  );

  const totalPages = $derived(
    Math.max(1, Math.ceil(Math.min(modrinthTotal, MODRINTH_MAX_ITEMS) / MODRINTH_PAGE_SIZE)),
  );

  /** Сортировка загруженных результатов: Modrinth отдаёт только по убыванию, поэтому
   *  «По возрастанию» упорядочивает текущую выдачу на клиенте. */
  const displayedModrinthHits = $derived.by(() => {
    const sortable = modrinthSort !== "relevance" || modrinthOrder === "asc";
    if (!sortable) return modrinthHits;
    // В приложении поиск идёт через Rust-команду без параметра index —
    // сортируем выдачу локально в обе стороны.
    if (modrinthOrder === "desc" && !isTauri()) return modrinthHits;
    const sign = modrinthOrder === "desc" ? -1 : 1;
    const metric = (hit: ModrinthHit): number | string => {
      if (modrinthSort === "downloads") return hit.downloads;
      if (modrinthSort === "follows") return hit.follows;
      if (modrinthSort === "newest") return hit.date_created;
      if (modrinthSort === "updated") return hit.date_modified;
      return hit.title.toLowerCase();
    };
    return [...modrinthHits].sort((a, b) => {
      const va = metric(a);
      const vb = metric(b);
      if (typeof va === "number" && typeof vb === "number") return (va - vb) * sign;
      return String(va).localeCompare(String(vb), "ru") * sign;
    });
  });

  /** Номера страниц для пейджера: первая, последняя и окно вокруг текущей. */
  const pageButtons = $derived.by(() => {
    const total = totalPages;
    const current = modrinthPage;
    const pages = new Set<number>([1, total]);
    for (let p = current - 2; p <= current + 2; p++) {
      if (p >= 1 && p <= total) pages.add(p);
    }
    const sorted = [...pages].sort((a, b) => a - b);
    const out: Array<{ key: string; page: number | null }> = [];
    let prev = 0;
    for (const p of sorted) {
      if (p - prev > 1) out.push({ key: `gap-${prev}`, page: null });
      out.push({ key: `page-${p}`, page: p });
      prev = p;
    }
    return out;
  });

  const hasMoreModrinth = $derived(modrinthHits.length < Math.min(modrinthTotal, MODRINTH_MAX_ITEMS));

  function selectBuild(build: CommunityBuild) {
    selectedId = build.id;
    installNotice = null;
    reviewText = "";
    reviewRating = 5;
  }

  function backToList() {
    selectedId = null;
    installNotice = null;
  }

  async function installBuild(build: CommunityBuild) {
    installNotice = null;
    const target = BUILDS.find((b) => b.id === build.id);
    if (target) {
      pickLaunchBuild(target.id);
      journalInfo("builds", `Выбрана сборка для запуска: ${target.name}`);
      selectedId = null;
      go("play");
      return;
    }
    if (!isTauri() || !communityFromServer || !/^\d+$/.test(build.id)) {
      installNotice =
        "Каталог сборок сообщества на сервере пока недоступен — сборка не может быть установлена. Доступны официальные сборки и Modrinth.";
      journalWarn("builds", `Сборка «${build.name}» недоступна: бекенд каталога сообщества не подключён`);
      return;
    }
    installingBuild = true;
    try {
      const profile = await invoke<{ name: string }>("install_community_pack", { id: Number(build.id) });
      await refreshProfiles();
      journalInfo("builds", `Сборка сообщества «${profile.name}» установлена`);
      selectedId = null;
      tab = "profiles";
    } catch (err) {
      installNotice = errorText(err, "Не удалось установить сборку сообщества");
      journalWarn("builds", installNotice);
    } finally {
      installingBuild = false;
    }
  }

  function submitReview() {
    if (!selected) return;
    const text = reviewText.trim();
    if (text.length < 3) return;
    const now = new Date();
    const date = `${String(now.getDate()).padStart(2, "0")}.${String(now.getMonth() + 1).padStart(2, "0")}.${now.getFullYear()}`;
    reviews.push({
      id: nextReviewId++,
      buildId: selected.id,
      author: currentAuthor,
      rating: Math.min(5, Math.max(1, reviewRating)),
      date,
      text,
    });
    reviewText = "";
    journalInfo("builds", `Отзыв на сборку «${selected.name}» добавлен локально (бэкенд отзывов в разработке)`);
  }

  function formatCount(n: number): string {
    if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
    if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
    return String(n);
  }

  function buildModrinthParams(offset: number): URLSearchParams {
    const facets: string[][] = [["project_type:modpack"]];
    if (modrinthVersion) facets.push([`versions:${modrinthVersion}`]);
    if (modrinthLoader) facets.push([`categories:${modrinthLoader}`]);
    if (modrinthCategory) facets.push([`categories:${modrinthCategory}`]);
    const params = new URLSearchParams({
      limit: String(MODRINTH_PAGE_SIZE),
      offset: String(offset),
      index: modrinthSort,
      facets: JSON.stringify(facets),
    });
    const query = modrinthQuery.trim();
    if (query) params.set("query", query);
    return params;
  }

  async function fetchModrinth(offset: number): Promise<{ hits: ModrinthHit[]; total_hits: number }> {
    if (isTauri()) {
      const res = await invoke<{ hits: ModrinthHit[]; total: number }>("search_mrpack", {
        query: modrinthQuery.trim(),
        mcVersion: modrinthVersion || null,
        loader: modrinthLoader || null,
        offset,
        limit: MODRINTH_PAGE_SIZE,
      });
      return { hits: res.hits ?? [], total_hits: res.total ?? 0 };
    }
    const res = await fetch(`https://api.modrinth.com/v2/search?${buildModrinthParams(offset).toString()}`, {
      signal: AbortSignal.timeout(12000),
      headers: { Accept: "application/json" },
    });
    if (!res.ok) throw new Error(`Modrinth ответил HTTP ${res.status}`);
    return (await res.json()) as { hits: ModrinthHit[]; total_hits: number };
  }

  function modrinthErrorMessage(err: unknown): string {
    // Tauri invoke отклоняется строкой (Rust Err(String)) — показываем её текст.
    if (typeof err === "string") return err;
    return err instanceof Error && err.name === "TimeoutError"
      ? "Modrinth не ответил вовремя. Проверьте соединение и повторите поиск."
      : err instanceof Error
        ? err.message
        : "Не удалось загрузить каталог Modrinth";
  }

  /** Новый поиск с первой страницы (сбрасывает накопленную выдачу). */
  async function searchModrinth() {
    if (modrinthLoading || modrinthLoadingMore) return;
    modrinthLoading = true;
    modrinthError = null;
    try {
      const data = await fetchModrinth(0);
      modrinthHits = data.hits;
      modrinthTotal = data.total_hits;
      modrinthFetched = data.hits.length;
      modrinthPage = 1;
      modrinthLoaded = true;
      listEl?.scrollTo({ top: 0 });
      journalInfo(
        "builds",
        `Modrinth: найдено ${data.total_hits} сборок по запросу «${modrinthQuery.trim() || "все"}»` +
          (modrinthVersion ? `, версия ${modrinthVersion}` : "") +
          (modrinthLoader ? `, ${modrinthLoader}` : "") +
          (modrinthCategory ? `, категория ${modrinthCategory}` : ""),
      );
    } catch (err) {
      modrinthError = modrinthErrorMessage(err);
    } finally {
      modrinthLoading = false;
    }
  }

  /** «Показать ещё»: догрузить следующую порцию и дописать к списку. */
  async function loadMoreModrinth() {
    if (modrinthLoading || modrinthLoadingMore || !hasMoreModrinth) return;
    modrinthLoadingMore = true;
    modrinthError = null;
    try {
      const data = await fetchModrinth(modrinthFetched);
      const known = new Set(modrinthHits.map((hit) => hit.project_id));
      const fresh = data.hits.filter((hit) => !known.has(hit.project_id));
      modrinthHits = [...modrinthHits, ...fresh];
      modrinthTotal = data.total_hits;
      modrinthFetched += data.hits.length;
      if (modrinthFetched >= modrinthTotal) modrinthFetched = Math.max(modrinthFetched, modrinthHits.length);
    } catch (err) {
      modrinthError = modrinthErrorMessage(err);
    } finally {
      modrinthLoadingMore = false;
    }
  }

  /** Перейти на конкретную страницу выдачи (заменяет список). */
  async function goToModrinthPage(page: number) {
    const target = Math.min(Math.max(1, page), totalPages);
    if (modrinthLoading || modrinthLoadingMore || target === modrinthPage) return;
    modrinthLoading = true;
    modrinthError = null;
    try {
      const offset = (target - 1) * MODRINTH_PAGE_SIZE;
      const data = await fetchModrinth(offset);
      modrinthHits = data.hits;
      modrinthTotal = data.total_hits;
      modrinthFetched = offset + data.hits.length;
      modrinthPage = target;
      listEl?.scrollTo({ top: 0 });
    } catch (err) {
      modrinthError = modrinthErrorMessage(err);
    } finally {
      modrinthLoading = false;
    }
  }

  function resetModrinthFilters() {
    modrinthQuery = "";
    modrinthVersion = "";
    modrinthLoader = "";
    modrinthCategory = "";
    modrinthSort = "relevance";
    modrinthOrder = "desc";
    void searchModrinth();
  }

  function switchTab(next: "community" | "modrinth" | "profiles") {
    tab = next;
    selectedId = null;
    if (next === "modrinth" && !modrinthLoaded && !modrinthLoading) void searchModrinth();
    if (next === "profiles") void refreshProfiles();
  }

  function openModrinthProject(hit: ModrinthHit) {
    void openExternal(`https://modrinth.com/modpack/${hit.slug || hit.project_id}`);
  }

  const inputClass =
    "glass-input min-w-0 flex-1 rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60";
  const selectClass =
    "rounded-xl border border-white/10 bg-coal-800 px-3 py-2.5 text-sm text-sand-100 outline-none focus:border-ember-400/60";
  const tabClass = (active: boolean) =>
    `rounded-xl border px-4 py-2 text-sm font-semibold transition-colors ${
      active
        ? "glass-active border-ember-400/60 bg-coal-700 text-sand-50"
        : "border-white/10 bg-coal-800 text-sand-300 hover:border-white/20 hover:text-sand-50"
    }`;
</script>

<section class="flex min-h-0 flex-1 flex-col px-8 pt-2 pb-3">
  {#if selected}
    <!-- Детальная страница сборки -->
    <div class="mb-3 flex shrink-0 items-center gap-3">
      <button
        type="button"
        onclick={backToList}
        class="rounded-xl bg-coal-800 px-3.5 py-2 text-xs font-semibold text-sand-200 transition-colors hover:bg-coal-700 hover:text-sand-50"
      >
        ← К сборкам
      </button>
    </div>

    <div class="thin-scroll min-h-0 flex-1 overflow-y-auto pr-2">
      <div class="glass rounded-2xl p-5">
        <div class="flex flex-wrap items-start gap-4">
          <div
            class="font-display grid h-16 w-16 shrink-0 place-items-center rounded-2xl bg-gradient-to-br from-ember-400 to-ember-600 text-2xl font-extrabold text-white"
          >
            {selected.letter}
          </div>
          <div class="min-w-0 flex-1">
            <h1 class="text-2xl font-extrabold text-sand-50">{selected.name}</h1>
            <p class="mt-1 text-xs text-sand-500">
              от {selected.author} · Minecraft {selected.minecraft} · {selected.loader} · модов: {selected.modsCount} · обновлена {selected.updated}
            </p>
            <div class="mt-2 flex flex-wrap items-center gap-3 text-xs">
              <span class="font-semibold text-amber-400">★★★★★ {selected.rating.toFixed(1)} ({selected.reviews})</span>
              <span class="text-sand-400">↓ {selected.downloads}</span>
            </div>
            <p class="mt-3 max-w-2xl text-sm leading-relaxed text-sand-300">{selected.description}</p>
            <div class="mt-3 flex flex-wrap gap-1.5">
              {#each selected.tags as tag (tag)}
                <span class="rounded-md bg-coal-700/80 px-2 py-0.5 text-[11px] font-medium text-sand-300">{tag}</span>
              {/each}
            </div>
          </div>
          <button
            type="button"
            onclick={() => void installBuild(selected)}
            disabled={installingBuild}
            class="shrink-0 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-3 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-progress disabled:opacity-60"
          >
            {installingBuild ? "Установка…" : "Установить сборку"}
          </button>
        </div>
        {#if installNotice}
          <p class="mt-3 rounded-xl border border-ember-400/30 bg-ember-500/10 px-3 py-2 text-xs text-ember-200" role="status">
            {installNotice}
          </p>
        {/if}
      </div>

      <h2 class="mt-4 mb-2 text-base font-bold text-sand-50">
        Моды ({selected.mods.length}){#if selected.modsCount > selected.mods.length}<span class="text-xs font-normal text-sand-500"> · показаны основные из {selected.modsCount}</span>{/if}
      </h2>
      {#if selected.mods.length === 0}
        <p class="text-sm text-sand-500">Без модов — ванильная сборка.</p>
      {:else}
        <div class="grid grid-cols-2 gap-2 md:grid-cols-3 xl:grid-cols-4">
          {#each selected.mods as mod (mod)}
            <div class="flex items-center gap-2.5 rounded-xl border border-white/10 bg-coal-800/70 px-3 py-2.5">
              <span class="grid h-7 w-7 shrink-0 place-items-center rounded-lg bg-coal-700 text-[11px] font-bold text-ember-300">
                {mod[0]?.toUpperCase() ?? "?"}
              </span>
              <span class="truncate text-xs font-medium text-sand-100">{mod}</span>
            </div>
          {/each}
        </div>
      {/if}

      <h2 class="mt-5 mb-2 text-base font-bold text-sand-50">Отзывы ({selectedReviews.length})</h2>
      <div class="glass space-y-3 rounded-2xl p-4">
        <p class="text-xs font-semibold text-sand-300">Оставить отзыв</p>
        <div class="flex items-center gap-1">
          {#each [1, 2, 3, 4, 5] as star (star)}
            <button
              type="button"
              onclick={() => (reviewRating = star)}
              class="text-xl transition-transform hover:scale-110 {star <= reviewRating ? 'text-amber-400' : 'text-coal-600'}"
              aria-label="Оценка {star} из 5"
            >
              ★
            </button>
          {/each}
        </div>
        <textarea
          bind:value={reviewText}
          rows="3"
          placeholder="Как вам сборка?"
          class="glass-input w-full resize-none rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60"
        ></textarea>
        <button
          type="button"
          onclick={submitReview}
          disabled={reviewText.trim().length < 3}
          class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-not-allowed disabled:opacity-50"
        >
          Отправить
        </button>
      </div>

      {#each selectedReviews as review (review.id)}
        <div class="glass mt-3 rounded-xl px-4 py-3">
          <div class="flex flex-wrap items-center gap-3 text-xs">
            <span class="font-bold text-sand-50">{review.author}</span>
            <span class="text-amber-400">{"★".repeat(review.rating)}{"☆".repeat(5 - review.rating)}</span>
            <span class="text-sand-500">{review.date}</span>
          </div>
          <p class="mt-1.5 text-sm text-sand-200">{review.text}</p>
        </div>
      {/each}
    </div>
  {:else}
    <h1 class="mb-3 shrink-0 text-3xl font-extrabold text-sand-50">Сборки</h1>

    <!-- Переключатель источника -->
    <div class="mb-3 flex shrink-0 items-center gap-2">
      <button type="button" class={tabClass(tab === "community")} onclick={() => switchTab("community")}>Сообщество FenixCraft</button>
      <button type="button" class={tabClass(tab === "modrinth")} onclick={() => switchTab("modrinth")}>Modrinth</button>
      <button type="button" class={tabClass(tab === "profiles")} onclick={() => switchTab("profiles")}>Мои сборки</button>
    </div>

    {#if tab === "profiles"}
      <ProfileManager />
    {:else if tab === "community"}
      <div class="mb-3 flex shrink-0 flex-wrap items-center gap-2">
        <input bind:value={communityQuery} placeholder="Название сборки, автор или тег" class={inputClass} />
        <select bind:value={communitySort} class={selectClass} aria-label="Сортировка">
          <option value="rating">По рейтингу</option>
          <option value="downloads">По загрузкам</option>
          <option value="name">По названию</option>
        </select>
      </div>

      {#if communityFromServer}
        <p class="mb-2 shrink-0 text-[11px] text-sand-500">Каталог загружен с сервера FenixCraft.</p>
      {:else}
        <p class="mb-2 shrink-0 text-[11px] text-sand-500">
          Каталог сообщества на сервере пока не развёрнут — показаны официальные сборки FenixCraft.
        </p>
      {/if}

      <div class="thin-scroll min-h-0 flex-1 space-y-2 overflow-y-auto pr-2">
        {#each filteredCommunity as build (build.id)}
          <button
            type="button"
            onclick={() => selectBuild(build)}
            class="glass glass-hover flex w-full items-center gap-4 rounded-2xl p-4 text-left"
          >
            <div
              class="font-display grid h-12 w-12 shrink-0 place-items-center rounded-xl bg-gradient-to-br from-ember-400 to-ember-600 text-lg font-extrabold text-white"
            >
              {build.letter}
            </div>
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-baseline gap-x-3">
                <span class="text-sm font-bold text-sand-50">{build.name}</span>
                <span class="text-[11px] text-sand-500">
                  от {build.author} · Minecraft {build.minecraft} · {build.loader} · модов: {build.modsCount}
                </span>
              </div>
              <p class="mt-1 line-clamp-1 text-xs text-sand-300">{build.description}</p>
              <div class="mt-1.5 flex flex-wrap gap-1.5">
                {#each build.tags as tag (tag)}
                  <span class="rounded-md bg-coal-700/80 px-2 py-0.5 text-[10px] font-medium text-sand-300">{tag}</span>
                {/each}
              </div>
            </div>
            <div class="shrink-0 text-right text-xs">
              <div class="font-semibold text-amber-400">★★★★★</div>
              <div class="mt-0.5 text-sand-300">{build.rating.toFixed(1)} · отзывов: {build.reviews}</div>
              <div class="mt-0.5 text-sand-500">↓ {build.downloads}</div>
            </div>
          </button>
        {/each}
        {#if filteredCommunity.length === 0}
          <p class="py-8 text-center text-sm text-sand-500">Сборки по запросу не найдены.</p>
        {/if}
      </div>
    {:else}
      <!-- Поиск -->
      <form
        class="mb-2 flex shrink-0 flex-wrap items-center gap-2"
        onsubmit={(event) => {
          event.preventDefault();
          void searchModrinth();
        }}
      >
        <input bind:value={modrinthQuery} placeholder="Поиск сборок на Modrinth" class={inputClass} />
        <button
          type="submit"
          disabled={modrinthLoading}
          class="shrink-0 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-progress disabled:opacity-60"
        >
          {modrinthLoading ? "Поиск…" : "Найти"}
        </button>
      </form>

      <!-- Фильтры и сортировка -->
      <div class="mb-3 flex shrink-0 flex-wrap items-center gap-2">
        <select bind:value={modrinthVersion} class="{selectClass} max-w-[190px]" aria-label="Версия игры">
          <option value="">Любая версия игры</option>
          {#each MODRINTH_VERSIONS as version (version)}
            <option value={version}>Minecraft {version}</option>
          {/each}
        </select>
        <select bind:value={modrinthLoader} class="{selectClass} max-w-[180px]" aria-label="Загрузчик">
          {#each MODRINTH_LOADERS as loader (loader.id)}
            <option value={loader.id}>{loader.label}</option>
          {/each}
        </select>
        <select bind:value={modrinthCategory} class="{selectClass} max-w-[190px]" aria-label="Категория">
          {#each MODRINTH_CATEGORIES as category (category.id)}
            <option value={category.id}>{category.label}</option>
          {/each}
        </select>
        <select bind:value={modrinthSort} class="{selectClass} max-w-[210px]" aria-label="Сортировка">
          {#each MODRINTH_SORTS as sort (sort.id)}
            <option value={sort.id}>{sort.label}</option>
          {/each}
        </select>
        <button
          type="button"
          onclick={() => (modrinthOrder = modrinthOrder === "desc" ? "asc" : "desc")}
          class="rounded-xl border border-white/10 bg-coal-800 px-3 py-2.5 text-sm font-medium text-sand-100 transition-colors hover:border-white/20"
          title="Направление сортировки"
        >
          {modrinthOrder === "desc" ? "↓ По убыванию" : "↑ По возрастанию"}
        </button>
        <button
          type="button"
          onclick={resetModrinthFilters}
          class="rounded-xl px-3 py-2.5 text-xs font-semibold text-sand-500 transition-colors hover:text-sand-100"
          title="Сбросить фильтры"
        >
          Сбросить
        </button>
        <button
          type="button"
          onclick={() => void installMrpackFile()}
          disabled={installingProject !== null}
          class="rounded-xl bg-coal-800 px-4 py-2.5 text-xs font-semibold text-sand-200 transition-colors hover:bg-coal-700 hover:text-sand-50 disabled:cursor-progress disabled:opacity-60"
          title="Установить модпак .mrpack с компьютера"
        >
          {installingProject === "__file__" ? "Установка .mrpack…" : "Установить .mrpack из файла…"}
        </button>
      </div>

      {#if mrInstallNotice}
        <p class="mb-2 shrink-0 rounded-xl border border-ember-400/30 bg-ember-500/10 px-3 py-2 text-xs text-ember-200" role="status">
          {mrInstallNotice}
        </p>
      {/if}

      {#if modrinthError && modrinthHits.length === 0}
        <div class="glass rounded-2xl p-5 text-sm text-sand-200">
          <p class="font-semibold text-offline">Не удалось загрузить Modrinth</p>
          <p class="mt-1 text-xs text-sand-400">{modrinthError}</p>
          <button
            type="button"
            onclick={() => void searchModrinth()}
            class="mt-3 rounded-xl bg-coal-700 px-4 py-2 text-xs font-semibold text-sand-50 hover:bg-coal-600"
          >
            Повторить
          </button>
        </div>
      {:else if modrinthLoading && modrinthHits.length === 0}
        <p class="py-8 text-center text-sm text-sand-400">Загружаем каталог Modrinth…</p>
      {:else}
        <div bind:this={listEl} class="thin-scroll min-h-0 flex-1 overflow-y-auto pr-2">
          {#if modrinthError}
            <p class="mb-2 rounded-xl border border-offline/30 bg-offline/10 px-3 py-2 text-xs text-offline" role="alert">
              {modrinthError}
            </p>
          {/if}
          <div class="grid grid-cols-1 gap-3 md:grid-cols-2">
            {#each displayedModrinthHits as hit (hit.project_id)}
              <div class="glass glass-hover flex flex-col rounded-2xl p-4 text-left">
                <button
                  type="button"
                  onclick={() => openModrinthProject(hit)}
                  class="flex items-start gap-3 text-left"
                  title="Открыть на Modrinth"
                >
                  {#if hit.icon_url}
                    <img src={hit.icon_url} alt="" class="h-11 w-11 shrink-0 rounded-xl object-cover" loading="lazy" />
                  {:else}
                    <div class="grid h-11 w-11 shrink-0 place-items-center rounded-xl bg-coal-700 text-sm font-bold text-ember-300">
                      {hit.title.slice(0, 1).toUpperCase()}
                    </div>
                  {/if}
                  <div class="min-w-0 flex-1">
                    <div class="truncate text-sm font-bold text-sand-50">{hit.title}</div>
                    <div class="truncate text-[11px] text-sand-500">от {hit.author}</div>
                  </div>
                </button>
                <p class="mt-2 line-clamp-2 min-h-[2rem] text-xs leading-relaxed text-sand-300">{hit.description}</p>
                <div class="mt-2 flex items-center gap-3 text-[11px] text-sand-400">
                  <span>↓ {formatCount(hit.downloads)}</span>
                  <span>♥ {formatCount(hit.follows)}</span>
                  <button
                    type="button"
                    onclick={() => void installModrinthPack(hit)}
                    disabled={installingProject !== null}
                    class="ml-auto shrink-0 rounded-lg bg-ember-500/20 px-2.5 py-1.5 text-[11px] font-semibold text-ember-200 transition-colors hover:bg-ember-500/30 disabled:cursor-progress disabled:opacity-60"
                  >
                    {installingProject === hit.project_id ? "Установка…" : "Установить"}
                  </button>
                </div>
              </div>
            {/each}
          </div>
          {#if modrinthHits.length === 0}
            <p class="py-8 text-center text-sm text-sand-500">Ничего не найдено. Попробуйте другой запрос или фильтры.</p>
          {/if}
        </div>

        {#if modrinthTotal > 0}
          <div class="mt-2 flex shrink-0 flex-wrap items-center gap-3">
            <span class="text-[11px] text-sand-500">
              Показано {modrinthHits.length} из {modrinthTotal}
            </span>
            <div class="flex flex-1 justify-center">
              {#if hasMoreModrinth}
                <button
                  type="button"
                  onclick={() => void loadMoreModrinth()}
                  disabled={modrinthLoadingMore}
                  class="rounded-xl bg-coal-800 px-4 py-1.5 text-xs font-semibold text-sand-200 transition-colors hover:bg-coal-700 hover:text-sand-50 disabled:cursor-progress disabled:opacity-60"
                >
                  {modrinthLoadingMore ? "Загружаем…" : "Показать ещё"}
                </button>
              {/if}
            </div>
            {#if totalPages > 1}
              <nav class="flex items-center gap-1" aria-label="Страницы результатов Modrinth">
                <button
                  type="button"
                  onclick={() => void goToModrinthPage(modrinthPage - 1)}
                  disabled={modrinthPage <= 1 || modrinthLoading}
                  class="grid h-7 min-w-7 place-items-center rounded-lg bg-coal-800 px-2 text-xs font-semibold text-sand-300 transition-colors hover:bg-coal-700 hover:text-sand-50 disabled:cursor-not-allowed disabled:opacity-40"
                  aria-label="Предыдущая страница"
                >
                  ←
                </button>
                {#each pageButtons as btn (btn.key)}
                  {#if btn.page === null}
                    <span class="px-1 text-xs text-sand-500">…</span>
                  {:else}
                    <button
                      type="button"
                      onclick={() => void goToModrinthPage(btn.page ?? 1)}
                      disabled={modrinthLoading}
                      aria-current={btn.page === modrinthPage ? "page" : undefined}
                      class="grid h-7 min-w-7 place-items-center rounded-lg px-1.5 text-xs font-semibold transition-colors {btn.page === modrinthPage
                        ? 'bg-ember-500/20 text-ember-200 ring-1 ring-ember-400/60'
                        : 'bg-coal-800 text-sand-300 hover:bg-coal-700 hover:text-sand-50'}"
                    >
                      {btn.page}
                    </button>
                  {/if}
                {/each}
                <button
                  type="button"
                  onclick={() => void goToModrinthPage(modrinthPage + 1)}
                  disabled={modrinthPage >= totalPages || modrinthLoading}
                  class="grid h-7 min-w-7 place-items-center rounded-lg bg-coal-800 px-2 text-xs font-semibold text-sand-300 transition-colors hover:bg-coal-700 hover:text-sand-50 disabled:cursor-not-allowed disabled:opacity-40"
                  aria-label="Следующая страница"
                >
                  →
                </button>
              </nav>
            {/if}
          </div>
        {/if}
      {/if}
    {/if}
  {/if}
</section>
