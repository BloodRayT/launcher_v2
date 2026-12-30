<script lang="ts">
  // Раздел «Профиль»: оформление, кейсы за игру, магазин за FT coins и скин.
  // Скин/плащ: каталог с бэкенда (list_cosmetics), свой PNG, Ely.by (fetch_ely_skin).
  // Промокоды: promocodes.yaml (Rust redeem_promo / встроенная копия в браузере).
  import { onMount } from "svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import {
    AVATARS,
    BACKGROUNDS,
    FRAMES,
    ICONS,
    NICK_GRADIENTS,
    type ShopItem,
  } from "#lib/data/catalog.ts";
  import {
    BUNDLED_COSMETICS,
    type CloakCatalogItem,
    type CosmeticsCatalog,
    type SkinCatalogItem,
  } from "#lib/data/cosmetics.ts";
  import { SITE_URL } from "#lib/data/social.ts";
  import FramePreview from "#lib/components/FramePreview.svelte";
  import SkinPreview from "#lib/components/SkinPreview.svelte";
  import { launch } from "#lib/stores/launch.svelte.ts";
  import { journalInfo } from "#lib/stores/journal.svelte.ts";
  import {
    CASE_FREE_MINUTES,
    CASE_PAID_PRICE,
    CASE_RARITIES,
    MAX_EQUIPPED_BADGES,
    MAX_FREE_CASES_PER_DAY,
    advanceCaseProgress,
    buyShopItem,
    equipAvatar,
    equipBackground,
    equipCatalogSkin,
    equipCustomSkin,
    equipElySkin,
    equipFrame,
    equipGradient,
    openMysteryCase,
    openPromoCase,
    ownsItem,
    profile,
    refreshCaseDay,
    setCloak,
    toggleBadge,
    type MysteryCaseReward,
    type ProfileTab,
    type PromoOpenResult,
  } from "#lib/stores/profile.svelte.ts";
  import { errorText, openExternal } from "#lib/utils/platform.ts";
  import { redeemPromo } from "#lib/utils/promo.ts";

  type ItemKind = "frame" | "avatar" | "background" | "gradient" | "badge";
  type ShopEntry = { kind: ItemKind; item: ShopItem; owned: boolean; active: boolean };

  interface ElySkinResponse {
    nick: string;
    uuid: string;
    skin: number[];
    cloak: number[] | null;
    skinPath: string;
    cloakPath: string | null;
  }

  let notice = $state<{ kind: "ok" | "error"; text: string } | null>(null);
  let itemModal = $state<{ kind: ItemKind; item: ShopItem } | null>(null);
  let caseReward = $state<MysteryCaseReward | null>(null);

  // --- Промокоды ---
  let promoOpen = $state(false);
  let promoCode = $state("");
  let promoError = $state<string | null>(null);
  let promoBusy = $state(false);
  let promoResult = $state<PromoOpenResult | null>(null);

  // --- Скин ---
  let catalog = $state<CosmeticsCatalog>(BUNDLED_COSMETICS);
  let catalogNote = $state<string | null>(null);
  let skinBusy = $state(false);
  let skinError = $state<string | null>(null);
  let skinMessage = $state<string | null>(null);
  let elyNick = $state("");
  let fileInput: HTMLInputElement | undefined = $state();

  const nick = $derived(launch.accountMode === "ely" ? launch.elyNick : launch.offlineNick);
  const letter = $derived((nick.trim()[0] ?? "F").toUpperCase());
  const frame = $derived(FRAMES.find((f) => f.id === profile.frameId) ?? FRAMES[0]);
  const avatar = $derived(AVATARS.find((a) => a.id === profile.avatarId) ?? AVATARS[0]);
  const background = $derived(BACKGROUNDS.find((b) => b.id === profile.backgroundId) ?? BACKGROUNDS[0]);
  const gradient = $derived(
    profile.gradientId ? (NICK_GRADIENTS.find((g) => g.id === profile.gradientId) ?? null) : null,
  );
  const accountLabel = $derived(launch.accountMode === "ely" ? "Аккаунт Ely.by" : "Офлайн-профиль");

  const tabs: Array<{ id: ProfileTab; label: string }> = [
    { id: "design", label: "Оформление" },
    { id: "cases", label: "Кейсы" },
    { id: "shop", label: "Магазин" },
    { id: "skin", label: "Скин" },
  ];

  // --- Оформление ---
  const frameItems = $derived(
    FRAMES.map((item) => ({
      item,
      owned: ownsItem("frame", item.id),
      active: profile.frameId === item.id,
    })),
  );
  const avatarItems = $derived(
    AVATARS.map((item) => ({
      item,
      owned: ownsItem("avatar", item.id),
      active: profile.avatarId === item.id,
    })),
  );
  const backgroundItems = $derived(
    BACKGROUNDS.map((item) => ({
      item,
      owned: ownsItem("background", item.id),
      active: profile.backgroundId === item.id,
    })),
  );
  const gradientItems = $derived(
    NICK_GRADIENTS.map((item) => ({
      item,
      owned: ownsItem("gradient", item.id),
      active: profile.gradientId === item.id,
    })),
  );
  const badgeItems = $derived(
    ICONS.map((item) => ({
      item,
      owned: ownsItem("badge", item.id),
      active: profile.equippedBadges.includes(item.id),
    })),
  );

  // --- Магазин (секции как в макете: только за FT coins) ---
  const shopSections = $derived.by(() => {
    const build = (kind: ItemKind, list: ShopItem[]): ShopEntry[] =>
      list
        .filter((item) => item.price > 0)
        .map((item) => ({
          kind,
          item,
          owned: ownsItem(kind, item.id),
          active:
            kind === "frame"
              ? profile.frameId === item.id
              : kind === "avatar"
                ? profile.avatarId === item.id
                : kind === "background"
                  ? profile.backgroundId === item.id
                  : kind === "badge"
                    ? profile.equippedBadges.includes(item.id)
                    : profile.gradientId === item.id,
        }));
    return [
      { id: "frame", title: "Рамки аватара", note: "только за FT coins", entries: build("frame", FRAMES) },
      { id: "badge", title: "Значки", note: "только за FT coins · до трёх", entries: build("badge", ICONS) },
      { id: "avatar", title: "Аватарки", note: "только за FT coins", entries: build("avatar", AVATARS) },
      { id: "background", title: "Фоны профиля", note: "только за FT coins", entries: build("background", BACKGROUNDS) },
      { id: "gradient", title: "Градиенты ника", note: "только за FT coins", entries: build("gradient", NICK_GRADIENTS) },
    ];
  });

  /** Надетые сейчас значки профиля (в порядке надевания). */
  const equippedBadgeItems = $derived(
    profile.equippedBadges
      .map((id) => ICONS.find((i) => i.id === id))
      .filter((i): i is ShopItem => !!i),
  );

  // --- Кейсы ---
  const hasOnlineFriend = $derived(profile.friends.some((f) => f.online));
  const freeCaseReady = $derived(
    profile.caseMinutes >= CASE_FREE_MINUTES && profile.casesToday < MAX_FREE_CASES_PER_DAY,
  );
  const freeCasesDone = $derived(profile.casesToday >= MAX_FREE_CASES_PER_DAY);
  const caseRemainingTotal = $derived(CASE_RARITIES.reduce((sum, r) => sum + profile.rarityLeft[r.key], 0));
  const missingPaidCoins = $derived(Math.max(0, CASE_PAID_PRICE - profile.coins));
  const todayCases = $derived(
    Array.from({ length: MAX_FREE_CASES_PER_DAY }, (_, i) => ({ i, open: i < profile.casesToday })),
  );
  const rarityRows = $derived(
    CASE_RARITIES.map((rarity) => ({
      ...rarity,
      left: profile.rarityLeft[rarity.key],
    })),
  );
  const caseProgressPct = $derived(
    Math.min(100, (profile.caseMinutes / CASE_FREE_MINUTES) * 100),
  );

  // --- Скин ---
  const myCatalogSkin = $derived(
    profile.skinSource === "catalog"
      ? (catalog.skins.find((s) => s.id === profile.skinId) ?? catalog.skins[0] ?? null)
      : null,
  );
  const myTexture = $derived(
    profile.skinSource === "custom"
      ? (profile.customSkin?.dataUrl ?? null)
      : profile.skinSource === "ely"
        ? (profile.elySkin?.skinDataUrl ?? null)
        : profile.skinSource === "catalog"
          ? (myCatalogSkin?.url ?? null)
          : null,
  );
  const skinChosen = $derived(profile.skinSource !== null);
  const mySkinLabel = $derived.by(() => {
    if (profile.skinSource === "catalog") return myCatalogSkin?.name ?? "Скин из каталога";
    if (profile.skinSource === "custom") return profile.customSkin?.name ?? "Свой скин";
    if (profile.skinSource === "ely") return `Ely.by · ${profile.elySkin?.nick ?? nick}`;
    return "Скин ещё не выбран";
  });
  const activeCloak = $derived(catalog.cloaks.find((c) => c.id === profile.cloakId) ?? null);
  const elyCloak = $derived(
    profile.cloakId === null && profile.skinSource === "ely" ? (profile.elySkin?.cloakDataUrl ?? null) : null,
  );

  const tabClass = (active: boolean) =>
    `rounded-xl border px-4 py-2 text-sm font-semibold transition-colors ${
      active
        ? "glass-active border-ember-400/60 bg-coal-700 text-sand-50"
        : "border-white/10 bg-coal-800 text-sand-300 hover:border-white/20 hover:text-sand-50"
    }`;

  function selectTab(next: ProfileTab) {
    profile.tab = next;
    notice = null;
  }

  function isEquipped(kind: ItemKind, id: string): boolean {
    if (kind === "frame") return profile.frameId === id;
    if (kind === "avatar") return profile.avatarId === id;
    if (kind === "background") return profile.backgroundId === id;
    if (kind === "badge") return profile.equippedBadges.includes(id);
    return profile.gradientId === id;
  }

  function tryEquip(kind: ItemKind, item: ShopItem, fromModal = false) {
    notice = null;
    if (!ownsItem(kind, item.id)) {
      const err = buyShopItem(kind, item.id, item.price, item.name);
      if (err) {
        notice = { kind: "error", text: err };
        return;
      }
    }
    if (kind === "badge") {
      const err = toggleBadge(item.id);
      if (err) {
        notice = { kind: "error", text: err };
        return;
      }
      notice = { kind: "ok", text: profile.equippedBadges.includes(item.id) ? `Надето: ${item.name}` : `Значок снят: ${item.name}` };
      if (fromModal) itemModal = null;
      return;
    }
    if (kind === "frame") equipFrame(item.id);
    else if (kind === "avatar") equipAvatar(item.id);
    else if (kind === "background") equipBackground(item.id);
    else equipGradient(item.id);
    notice = { kind: "ok", text: `Надето: ${item.name}` };
    if (fromModal) itemModal = null;
  }

  function clearGradient() {
    notice = null;
    equipGradient(null);
    notice = { kind: "ok", text: "Градиент ника снят" };
  }

  // --- Кейсы: открытие ---
  function openCaseClick(free: boolean) {
    notice = null;
    const res = openMysteryCase(free);
    if (!res.ok) {
      notice = { kind: "error", text: res.error };
      return;
    }
    caseReward = res.reward;
  }

  // --- Скин: каталог с бэкенда, свой файл, Ely.by ---
  async function loadCatalog() {
    if (!isTauri()) {
      catalog = BUNDLED_COSMETICS;
      catalogNote = "Встроенный каталог (в настольной версии подгружается с бэкенда)";
      return;
    }
    try {
      const remote = await invoke<CosmeticsCatalog>("list_cosmetics");
      if (remote.skins.length > 0) {
        catalog = remote;
        catalogNote = remote.source === "backend" ? "Каталог загружен с бэкенда" : "Встроенный каталог лаунчера";
      }
    } catch (err) {
      catalog = BUNDLED_COSMETICS;
      catalogNote = `Встроенный каталог: ${errorText(err, "бэкенд недоступен")}`;
    }
  }

  function pickCatalogSkin(item: SkinCatalogItem) {
    skinError = null;
    equipCatalogSkin(item.id);
    skinMessage = `Выбран скин «${item.name}»`;
  }

  function pickCloak(item: CloakCatalogItem) {
    skinMessage = profile.cloakId === item.id ? "Плащ снят" : `Выбран плащ «${item.name}»`;
    setCloak(profile.cloakId === item.id ? null : item.id);
  }

  function bytesToDataUrl(bytes: Uint8Array): string {
    let binary = "";
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
      binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
    }
    return `data:image/png;base64,${btoa(binary)}`;
  }

  /** Проверка PNG 64×64 или 64×32 (как в Rust core::cosmetics). */
  function validateSkinPng(bytes: Uint8Array): { width: number; height: number } {
    if (bytes.length > 1024 * 1024) throw new Error("Скин слишком большой: максимум 1 МБ");
    const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    if (bytes.length < 24 || !sig.every((b, i) => bytes[i] === b)) {
      throw new Error("Файл не является PNG-изображением");
    }
    const tag = String.fromCharCode(bytes[12]!, bytes[13]!, bytes[14]!, bytes[15]!);
    if (tag !== "IHDR") throw new Error("Повреждённый PNG: нет заголовка IHDR");
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const width = view.getUint32(16);
    const height = view.getUint32(20);
    if (!((width === 64 && height === 64) || (width === 64 && height === 32))) {
      throw new Error(`Нужен скин Minecraft 64×64 или 64×32 пикселя, а получено ${width}×${height}`);
    }
    return { width, height };
  }

  async function onSkinFileChange(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    skinError = null;
    skinMessage = null;
    skinBusy = true;
    try {
      if (file.size > 1024 * 1024) throw new Error("Скин слишком большой: максимум 1 МБ");
      const bytes = new Uint8Array(await file.arrayBuffer());
      validateSkinPng(bytes);
      if (isTauri()) {
        await invoke("upload_skin", { fileName: file.name, data: Array.from(bytes) });
      }
      equipCustomSkin({ name: file.name, dataUrl: bytesToDataUrl(bytes) });
      skinMessage = `Скин «${file.name}» загружен и выбран`;
      journalInfo("skin", `Загружен свой скин: ${file.name}`);
    } catch (err) {
      skinError = errorText(err, "Не удалось загрузить скин");
    } finally {
      skinBusy = false;
    }
  }

  async function loadElySkin() {
    skinError = null;
    skinMessage = null;
    const value = elyNick.trim();
    if (!/^[A-Za-z0-9_]{3,16}$/.test(value)) {
      skinError = "Ник: 3–16 символов — латиница, цифры и _";
      return;
    }
    if (!isTauri()) {
      skinError = "Загрузка скина с Ely.by работает в настольном лаунчере (в браузере запрос блокирует CORS).";
      return;
    }
    skinBusy = true;
    try {
      const res = await invoke<ElySkinResponse>("fetch_ely_skin", { nick: value });
      equipElySkin({
        nick: res.nick,
        skinDataUrl: bytesToDataUrl(Uint8Array.from(res.skin)),
        cloakDataUrl: res.cloak ? bytesToDataUrl(Uint8Array.from(res.cloak)) : null,
      });
      skinMessage = `Скин Ely.by для ${res.nick} загружен${res.cloak ? " (с плащом)" : ""}`;
      journalInfo("skin", `Загружен скин с Ely.by: ${res.nick}`);
    } catch (err) {
      skinError = errorText(err, "Не удалось загрузить скин с Ely.by");
    } finally {
      skinBusy = false;
    }
  }

  /**
   * Автоматическая подгрузка скина Ely.by при входе через Ely.by.
   * Тихая: ошибки не показываем (только журнал), вручную выбранный скин
   * из каталога/свой PNG не перезаписываем.
   */
  async function loadElySkinAuto(): Promise<void> {
    if (!isTauri() || launch.accountMode !== "ely") return;
    const value = launch.elyNick || nick;
    if (!/^[A-Za-z0-9_]{3,16}$/.test(value)) return;
    if (profile.skinSource !== null && profile.skinSource !== "ely") return;
    elyNick = value;
    skinBusy = true;
    try {
      const res = await invoke<ElySkinResponse>("fetch_ely_skin", { nick: value });
      equipElySkin({
        nick: res.nick,
        skinDataUrl: bytesToDataUrl(Uint8Array.from(res.skin)),
        cloakDataUrl: res.cloak ? bytesToDataUrl(Uint8Array.from(res.cloak)) : null,
      });
      journalInfo("skin", `Скин Ely.by загружен автоматически: ${res.nick}`);
    } catch (err) {
      journalInfo("skin", `Автзагрузка скина Ely.by не удалась: ${errorText(err, "ошибка")}`);
    } finally {
      skinBusy = false;
    }
  }

  // --- Промокоды ---
  function openPromo() {
    promoOpen = true;
    promoCode = "";
    promoError = null;
    promoResult = null;
  }

  function closePromo() {
    if (promoBusy) return;
    promoOpen = false;
    promoResult = null;
    promoError = null;
  }

  async function submitPromo() {
    if (promoBusy) return;
    promoError = null;
    promoBusy = true;
    try {
      const res = await redeemPromo(promoCode);
      if (!res.ok) {
        promoError = res.error;
        return;
      }
      const opened = openPromoCase(res.redeem);
      if (!opened.ok) {
        promoError = opened.error;
        return;
      }
      promoResult = opened.result;
      promoCode = "";
    } catch (err) {
      promoError = errorText(err, "Не удалось проверить промокод");
    } finally {
      promoBusy = false;
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    if (promoOpen) {
      closePromo();
      return;
    }
    if (itemModal) {
      itemModal = null;
      return;
    }
    if (caseReward) caseReward = null;
  }

  onMount(() => {
    void loadCatalog();
    refreshCaseDay();
    // Скины Ely.by подгружаются автоматически: заданы на сайте ely.by.
    void loadElySkinAuto();
    // Пока игра запущена, копим минуты к бесплатному кейсу (с другом в мире — вдвое быстрее).
    const timer = window.setInterval(() => {
      if (launch.status === "running") advanceCaseProgress(1, hasOnlineFriend);
    }, 60_000);
    return () => window.clearInterval(timer);
  });

  const inputClass =
    "glass-input min-w-0 flex-1 rounded-xl px-4 py-2.5 text-sm text-sand-50 placeholder:text-sand-500/60";
  const secondaryBtn =
    "rounded-xl bg-coal-800 px-4 py-2.5 text-sm font-semibold text-sand-200 transition-colors hover:bg-coal-700 hover:text-sand-50";
</script>

<svelte:window onkeydown={onKeyDown} />

<section class="flex min-h-0 flex-1 flex-col px-8 pt-2 pb-3">
  <!-- Шапка профиля -->
  <div class="mb-4 flex shrink-0 flex-wrap items-center gap-4">
    <div class="flex min-w-0 items-center gap-3">
      <FramePreview {frame} avatarImage={avatar.image ?? null} {letter} size={60} />
      <div class="min-w-0">
        <div class="flex items-center gap-1.5">
          {#each equippedBadgeItems as badge (badge.id)}
            {#if badge.image}
              <img
                src={badge.image}
                alt={badge.name}
                title={badge.name}
                class="h-5 w-5 shrink-0 [image-rendering:pixelated]"
              />
            {/if}
          {/each}
          <h1
            class="truncate text-2xl leading-tight font-extrabold {gradient
              ? 'bg-clip-text text-transparent'
              : 'text-sand-50'}"
            style={gradient ? `background-image: ${gradient.style}` : undefined}
          >
            {nick}
          </h1>
        </div>
        <p class="text-[11px] text-sand-500">{accountLabel}</p>
      </div>
    </div>

    <div class="flex items-center gap-2">
      {#each tabs as tab (tab.id)}
        <button type="button" class={tabClass(profile.tab === tab.id)} onclick={() => selectTab(tab.id)}>
          {tab.label}
        </button>
      {/each}
    </div>

    <!-- Баланс FT coins — только в TopNav; здесь дубликата нет -->
    <div class="ml-auto flex shrink-0 items-center gap-2">
      <button
        type="button"
        onclick={openPromo}
        class="rounded-xl border border-white/10 bg-coal-800 px-4 py-2 text-sm font-semibold text-sand-100 transition-colors hover:border-ember-400/50 hover:bg-coal-700"
      >
        Промокод
      </button>
    </div>
  </div>

  {#if notice}
    <p
      class="mb-3 shrink-0 rounded-xl border px-3 py-2 text-xs font-medium {notice.kind === 'ok'
        ? 'border-online/30 bg-online/10 text-online'
        : 'border-offline/30 bg-offline/10 text-offline'}"
      role={notice.kind === "error" ? "alert" : "status"}
    >
      {notice.text}
    </p>
  {/if}

  <div class="thin-scroll min-h-0 flex-1 overflow-y-auto pr-2">
    {#if profile.tab === "design"}
      <div class="grid grid-cols-[minmax(280px,340px)_1fr] gap-5 pb-2">
        <!-- Превью профиля -->
        <div class="glass overflow-hidden rounded-2xl">
          {#if background.image}
            <div class="h-28 w-full bg-cover bg-center" style="background-image: url('{background.image}')"></div>
          {:else}
            <div class="h-28 w-full" style="background-image: {background.style}"></div>
          {/if}
          <div class="px-5 pb-5">
            <div class="-mt-10 mb-3 inline-block">
              <FramePreview {frame} avatarImage={avatar.image ?? null} {letter} size={112} glow />
            </div>
            <div class="flex items-center gap-1.5">
              {#each equippedBadgeItems as badge (badge.id)}
                {#if badge.image}
                  <img src={badge.image} alt={badge.name} title={badge.name} class="h-5 w-5 shrink-0 [image-rendering:pixelated]" />
                {/if}
              {/each}
              <div
                class="truncate text-xl font-extrabold {gradient ? 'bg-clip-text text-transparent' : 'text-sand-50'}"
                style={gradient ? `background-image: ${gradient.style}` : undefined}
              >
                {nick}
              </div>
            </div>
            <p class="mt-0.5 text-xs text-sand-500">{accountLabel}</p>

            <dl class="mt-4 space-y-1.5 border-t border-white/10 pt-3 text-xs text-sand-400">
              <div class="flex justify-between gap-3">
                <dt>Рамка</dt>
                <dd class="truncate font-semibold text-sand-100">{frame.name}</dd>
              </div>
              <div class="flex justify-between gap-3">
                <dt>Фон</dt>
                <dd class="truncate font-semibold text-sand-100">{background.name}</dd>
              </div>
              <div class="flex justify-between gap-3">
                <dt>Градиент ника</dt>
                <dd class="truncate font-semibold text-sand-100">{gradient ? gradient.name : "нет"}</dd>
              </div>
              <div class="flex justify-between gap-3">
                <dt>Значки</dt>
                <dd class="truncate font-semibold text-sand-100">
                  {equippedBadgeItems.length ? equippedBadgeItems.map((b) => b.name).join(", ") : "нет"}
                </dd>
              </div>
            </dl>
          </div>
        </div>

        <!-- Выбор оформления -->
        <div class="space-y-4">
          <div class="glass rounded-2xl p-4">
            <h2 class="mb-2.5 text-sm font-bold text-sand-50">Рамка аватара</h2>
            <div class="grid grid-cols-4 gap-2">
              {#each frameItems as entry (entry.item.id)}
                <button
                  type="button"
                  onclick={() => tryEquip("frame", entry.item)}
                  class="rounded-xl border p-2 text-center transition-colors {entry.active
                    ? 'border-ember-400/70 bg-ember-500/10'
                    : 'border-white/10 bg-coal-800/60 hover:border-white/20'}"
                  title={entry.owned ? `Надеть: ${entry.item.name}` : `Купить за ${entry.item.price} FT coins`}
                >
                  <span class="flex justify-center">
                    <FramePreview frame={entry.item} avatarImage={avatar.image ?? null} {letter} size={52} />
                  </span>
                  <span class="mt-1.5 block truncate text-[11px] font-semibold text-sand-100">{entry.item.name}</span>
                  <span
                    class="block text-[10px] {entry.active
                      ? 'text-ember-300'
                      : entry.owned
                        ? 'text-sand-500'
                        : 'text-amber-400'}">{entry.active ? "Надето" : entry.owned ? "Есть" : `${entry.item.price} FT`}</span
                  >
                </button>
              {/each}
            </div>
          </div>

          <div class="glass rounded-2xl p-4">
            <h2 class="mb-2.5 text-sm font-bold text-sand-50">Аватарки</h2>
            <div class="grid grid-cols-5 gap-2">
              {#each avatarItems as entry (entry.item.id)}
                <button
                  type="button"
                  onclick={() => tryEquip("avatar", entry.item)}
                  class="rounded-xl border p-2 text-center transition-colors {entry.active
                    ? 'border-ember-400/70 bg-ember-500/10'
                    : 'border-white/10 bg-coal-800/60 hover:border-white/20'}"
                  title={entry.owned ? `Надеть: ${entry.item.name}` : `Купить за ${entry.item.price} FT coins`}
                >
                  <span class="mx-auto block h-12 w-12 rounded-full p-0.5" style="background-image: {entry.item.style}">
                    {#if entry.item.image}
                      <img
                        src={entry.item.image}
                        alt="Аватарка «{entry.item.name}»"
                        class="h-full w-full rounded-full bg-coal-800 object-cover [image-rendering:pixelated] {entry.owned
                          ? ''
                          : 'opacity-60'}"
                      />
                    {:else}
                      <span
                        class="grid h-full w-full place-items-center rounded-full bg-coal-800 text-[11px] font-bold text-sand-200"
                        >{letter}</span
                      >
                    {/if}
                  </span>
                  <span class="mt-1.5 block truncate text-[11px] font-semibold text-sand-100">{entry.item.name}</span>
                  <span
                    class="block text-[10px] {entry.active
                      ? 'text-ember-300'
                      : entry.owned
                        ? 'text-sand-500'
                        : 'text-amber-400'}">{entry.active ? "Надето" : entry.owned ? "Есть" : `${entry.item.price} FT`}</span
                  >
                </button>
              {/each}
            </div>
          </div>

          <div class="glass rounded-2xl p-4">
            <h2 class="mb-2.5 text-sm font-bold text-sand-50">Фон профиля</h2>
            <div class="grid grid-cols-4 gap-2">
              {#each backgroundItems as entry (entry.item.id)}
                <button
                  type="button"
                  onclick={() => tryEquip("background", entry.item)}
                  class="rounded-xl border p-1.5 text-left transition-colors {entry.active
                    ? 'border-ember-400/70 bg-ember-500/10'
                    : 'border-white/10 bg-coal-800/60 hover:border-white/20'}"
                  title={entry.owned ? `Надеть: ${entry.item.name}` : `Купить за ${entry.item.price} FT coins`}
                >
                  {#if entry.item.image}
                    <span
                      class="block h-12 w-full rounded-lg bg-cover bg-center"
                      style="background-image: url('{entry.item.image}')"
                    ></span>
                  {:else}
                    <span class="block h-12 w-full rounded-lg" style="background-image: {entry.item.style}"></span>
                  {/if}
                  <span class="mt-1.5 flex items-center justify-between gap-1 px-0.5">
                    <span class="truncate text-[11px] font-semibold text-sand-100">{entry.item.name}</span>
                    <span
                      class="shrink-0 text-[10px] {entry.active
                        ? 'text-ember-300'
                        : entry.owned
                          ? 'text-sand-500'
                          : 'text-amber-400'}">{entry.active ? "Надет" : entry.owned ? "Есть" : entry.item.price}</span
                    >
                  </span>
                </button>
              {/each}
            </div>
          </div>

          <div class="glass rounded-2xl p-4">
            <h2 class="mb-2.5 text-sm font-bold text-sand-50">Градиент ника</h2>
            <div class="grid grid-cols-3 gap-2">
              <button
                type="button"
                onclick={clearGradient}
                class="rounded-xl border px-2 py-2.5 text-center transition-colors {profile.gradientId === null
                  ? 'border-ember-400/70 bg-ember-500/10'
                  : 'border-white/10 bg-coal-800/60 hover:border-white/20'}"
              >
                <span class="block truncate text-sm font-extrabold text-sand-100">{nick}</span>
                <span class="mt-1 block text-[10px] text-sand-500">Без градиента</span>
              </button>
              {#each gradientItems as entry (entry.item.id)}
                <button
                  type="button"
                  onclick={() => tryEquip("gradient", entry.item)}
                  class="rounded-xl border px-2 py-2.5 text-center transition-colors {entry.active
                    ? 'border-ember-400/70 bg-ember-500/10'
                    : 'border-white/10 bg-coal-800/60 hover:border-white/20'}"
                  title={entry.owned ? `Надеть: ${entry.item.name}` : `Купить за ${entry.item.price} FT coins`}
                >
                  <span
                    class="block truncate bg-clip-text text-sm font-extrabold text-transparent"
                    style="background-image: {entry.item.style}">{nick}</span
                  >
                  <span class="mt-1 block truncate text-[11px] font-semibold text-sand-100">{entry.item.name}</span>
                  <span
                    class="block text-[10px] {entry.active
                      ? 'text-ember-300'
                      : entry.owned
                        ? 'text-sand-500'
                        : 'text-amber-400'}">{entry.active ? "Надет" : entry.owned ? "Есть" : `${entry.item.price} FT`}</span
                  >
                </button>
              {/each}
            </div>
          </div>

          <div class="glass rounded-2xl p-4">
            <h2 class="mb-2.5 text-sm font-bold text-sand-50">Значки</h2>
            <p class="mb-2.5 text-[11px] text-sand-500">
              Надето {equippedBadgeItems.length} из {MAX_EQUIPPED_BADGES} — значки показываются перед ником.
            </p>
            <div class="grid grid-cols-5 gap-2">
              {#each badgeItems as entry (entry.item.id)}
                <button
                  type="button"
                  onclick={() => tryEquip("badge", entry.item)}
                  class="rounded-xl border p-2 text-center transition-colors {entry.active
                    ? 'border-ember-400/70 bg-ember-500/10'
                    : 'border-white/10 bg-coal-800/60 hover:border-white/20'}"
                  title={entry.owned ? (entry.active ? "Снять значок" : `Надеть: ${entry.item.name}`) : `Купить за ${entry.item.price} FT coins`}
                >
                  <span class="mx-auto block h-10 w-10">
                    {#if entry.item.image}
                      <img
                        src={entry.item.image}
                        alt="Значок «{entry.item.name}»"
                        class="h-full w-full object-contain [image-rendering:pixelated] {entry.owned
                          ? ''
                          : 'opacity-60'}"
                      />
                    {:else}
                      <span
                        class="grid h-full w-full place-items-center rounded-full bg-coal-800 text-[11px] font-bold text-sand-200"
                        >{entry.item.name.charAt(0)}</span
                      >
                    {/if}
                  </span>
                  <span class="mt-1.5 block truncate text-[11px] font-semibold text-sand-100">{entry.item.name}</span>
                  <span
                    class="block text-[10px] {entry.active
                      ? 'text-ember-300'
                      : entry.owned
                        ? 'text-sand-500'
                        : 'text-amber-400'}">{entry.active ? "Надет" : entry.owned ? "Есть" : `${entry.item.price} FT`}</span
                  >
                </button>
              {/each}
            </div>
          </div>
        </div>
      </div>
    {:else if profile.tab === "cases"}
      <!-- Кейсы: бесплатный за игру и покупка за FT coins -->
      <div class="grid grid-cols-1 gap-4 pb-2 lg:grid-cols-[1.15fr_0.85fr]">
        <!-- Левая карточка с сундуком -->
        <div
          class="glass relative flex min-h-[430px] flex-col items-center justify-center overflow-hidden rounded-2xl px-6 py-8 text-center"
          style="background-image: repeating-conic-gradient(from 0deg at 50% 42%, rgb(124 58 237 / 0.24) 0deg 9deg, transparent 9deg 18deg);"
        >
          <!-- Сундук -->
          <div class="relative h-44 w-56 drop-shadow-[0_18px_28px_rgba(0,0,0,0.55)]" aria-hidden="true">
            <div class="absolute inset-x-0 top-0 h-24 rounded-t-[30px] border-4 border-amber-950 bg-gradient-to-b from-amber-500 via-amber-700 to-amber-900"></div>
            <div class="absolute inset-x-0 bottom-0 h-24 rounded-b-2xl border-4 border-amber-950 bg-gradient-to-b from-amber-700 to-amber-950"></div>
            <div class="absolute top-12 left-3 h-24 w-4 rounded bg-gradient-to-b from-yellow-200 via-amber-400 to-amber-700"></div>
            <div class="absolute top-12 right-3 h-24 w-4 rounded bg-gradient-to-b from-yellow-200 via-amber-400 to-amber-700"></div>
            <div class="absolute inset-x-0 top-[86px] h-4 border-y-2 border-amber-950 bg-gradient-to-b from-yellow-200 via-amber-400 to-amber-600"></div>
            <div
              class="absolute top-[68px] left-1/2 grid h-14 w-14 -translate-x-1/2 place-items-center rounded-xl border-4 border-amber-950 bg-gradient-to-br from-yellow-200 via-amber-400 to-amber-600 text-xl font-black text-amber-950"
            >
              F
            </div>
          </div>

          <h2 class="mt-6 text-2xl font-extrabold text-sand-50">
            {freeCaseReady ? "Кейс готов!" : freeCasesDone ? "На сегодня всё" : "Кейсов пока нет"}
          </h2>

          <div class="mt-4 flex flex-wrap items-center justify-center gap-3">
            <button
              type="button"
              onclick={() => openCaseClick(true)}
              disabled={!freeCaseReady}
              class="rounded-xl border border-white/10 bg-coal-800/80 px-5 py-3 text-sm font-bold text-sand-100 transition-colors hover:border-white/20 hover:bg-coal-700 disabled:cursor-not-allowed disabled:opacity-45"
            >
              Открыть кейс
            </button>
            <button
              type="button"
              onclick={() => openCaseClick(false)}
              disabled={missingPaidCoins > 0 || caseRemainingTotal === 0}
              class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-3 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-not-allowed disabled:opacity-50"
            >
              Купить за {CASE_PAID_PRICE}
            </button>
          </div>

          <p class="mt-3 text-xs text-sand-400">
            {#if freeCaseReady}
              Бесплатный кейс за игру готов — забирайте награду.
            {:else if freeCasesDone}
              Сегодня бесплатные кейсы за игру уже получены. Возвращайтесь завтра.
            {:else if missingPaidCoins > 0}
              У вас {profile.coins} FT coins, не хватает {missingPaidCoins}.
            {:else}
              У вас {profile.coins} FT coins — можно купить кейс.
            {/if}
          </p>
          {#if hasOnlineFriend}
            <p class="mt-1 text-[11px] font-semibold text-ember-300">
              Друг в сети: кейс копится вдвое быстрее (30 минут) и достанется обоим.
            </p>
          {/if}
        </div>

        <!-- Правая колонка: таймер и шансы -->
        <div class="space-y-4">
          <div class="glass rounded-2xl p-4">
            <div class="flex items-baseline justify-between gap-3">
              <h3 class="text-sm font-bold text-sand-50">До следующего кейса</h3>
              <span class="text-xs font-semibold text-sand-300 tabular-nums">
                {profile.caseMinutes} из {CASE_FREE_MINUTES} минут
              </span>
            </div>
            <div class="mt-2 h-2 overflow-hidden rounded-full bg-coal-800">
              <div
                class="h-full rounded-full bg-gradient-to-r from-amber-300 to-amber-500 transition-all"
                style="width: {caseProgressPct}%"
              ></div>
            </div>
            <p class="mt-3 text-xs leading-relaxed text-sand-400">
              Один — кейс за {CASE_FREE_MINUTES} минут. С другим в одном мире — за 30, и кейс получают оба.
            </p>

            <div class="mt-3 flex items-center justify-between gap-3">
              <span class="text-xs text-sand-400">Сегодня за игру</span>
              <div class="flex items-center gap-1.5">
                {#each todayCases as item (item.i)}
                  <span
                    class="grid h-7 w-7 place-items-center rounded-lg border text-sm transition-colors {item.open
                      ? 'border-amber-400/70 bg-amber-500/20'
                      : 'border-white/10 bg-coal-800/70 opacity-55'}"
                    title={item.open ? "Кейс получен" : "Ещё не открыт"}
                    aria-hidden="true"
                  >
                    🧰
                  </span>
                {/each}
              </div>
            </div>
            <p class="mt-3 text-[11px] leading-relaxed text-sand-500">
              Ускорение работает, когда друг заходит к вам через FenixCraft (вкладка «Друзья»). Игра по локальной сети его не
              даёт.
            </p>
          </div>

          <div class="glass rounded-2xl p-4">
            <h3 class="text-sm font-bold text-sand-50">Ещё не открыто вещей: {caseRemainingTotal}</h3>
            <p class="mt-1 text-[11px] text-sand-500">Шанс выпадения из одного кейса:</p>
            <div class="mt-3 space-y-2.5">
              {#each rarityRows as row (row.key)}
                <div class="grid grid-cols-[88px_1fr_36px_74px] items-center gap-2 text-xs">
                  <span class="flex items-center gap-1 font-semibold" style="color: {row.color}">
                    {row.label}
                    <span
                      class="grid h-3.5 w-3.5 place-items-center rounded-full border border-current text-[8px] opacity-70"
                      title="Шанс выпадения и сколько вещей этой редкости ещё не открыто"
                      aria-hidden="true">?</span
                    >
                  </span>
                  <span class="h-1.5 overflow-hidden rounded-full bg-coal-800">
                    <span class="block h-full rounded-full" style="width: {Math.min(100, row.chance * 1.6)}%; background: {row.color}"></span>
                  </span>
                  <span class="text-right font-bold tabular-nums" style="color: {row.color}">{row.chance}%</span>
                  <span class="text-right text-[10px] text-sand-500 tabular-nums">осталось {row.left}</span>
                </div>
              {/each}
            </div>
          </div>
        </div>
      </div>
    {:else if profile.tab === "shop"}
      <!-- Магазин: предметы только за FT coins -->
      <div class="space-y-5 pb-2">
        {#each shopSections as section (section.id)}
          <div>
            <div class="mb-2.5 flex flex-wrap items-baseline gap-2">
              <h2 class="text-base font-bold text-sand-50">{section.title}</h2>
              <span class="text-[10px] font-semibold tracking-wider text-sand-500 uppercase">{section.note}</span>
            </div>
            <div class="grid grid-cols-2 gap-3 md:grid-cols-4 xl:grid-cols-6">
              {#each section.entries as entry (entry.kind + entry.item.id)}
                <button
                  type="button"
                  onclick={() => (itemModal = { kind: entry.kind, item: entry.item })}
                  class="glass glass-hover flex flex-col items-center rounded-2xl p-3 text-center"
                  title="Открыть карточку предмета"
                >
                  {#if entry.kind === "frame"}
                    <div class="grid h-24 w-full place-items-center rounded-xl bg-coal-800/60">
                      <FramePreview frame={entry.item} avatarImage={avatar.image ?? null} {letter} size={72} />
                    </div>
                  {:else if entry.kind === "badge"}
                    <div class="grid h-24 w-full place-items-center rounded-xl bg-coal-800/60">
                      {#if entry.item.image}
                        <img
                          src={entry.item.image}
                          alt="Значок «{entry.item.name}»"
                          class="h-16 w-16 object-contain [image-rendering:pixelated] {entry.owned
                            ? ''
                            : 'opacity-60'}"
                        />
                      {:else}
                        <span
                          class="grid h-16 w-16 place-items-center rounded-full bg-coal-800 text-xl font-bold text-sand-200"
                          >{entry.item.name.charAt(0)}</span
                        >
                      {/if}
                    </div>
                  {:else if entry.kind === "avatar"}
                    <div class="grid h-24 w-full place-items-center rounded-xl bg-coal-800/60">
                      <img
                        src={entry.item.image}
                        alt="Аватарка «{entry.item.name}»"
                        class="h-16 w-16 rounded-full object-cover [image-rendering:pixelated]"
                      />
                    </div>
                  {:else if entry.kind === "background"}
                    {#if entry.item.image}
                      <div
                        class="h-24 w-full rounded-xl bg-cover bg-center"
                        style="background-image: url('{entry.item.image}')"
                      ></div>
                    {:else}
                      <div class="h-24 w-full rounded-xl" style="background-image: {entry.item.style}"></div>
                    {/if}
                  {:else}
                    <div class="grid h-24 w-full place-items-center rounded-xl bg-coal-800/60 px-2">
                      <span
                        class="truncate bg-clip-text text-xl font-extrabold text-transparent"
                        style="background-image: {entry.item.style}">{nick}</span
                      >
                    </div>
                  {/if}
                  <div class="mt-2.5 w-full truncate text-sm font-bold text-sand-50">{entry.item.name}</div>
                  <div class="mt-1 flex items-center justify-center gap-1.5 text-xs font-bold text-amber-400">
                    {#if entry.owned}
                      <span class="text-online">{entry.active ? "Надето" : "Есть"}</span>
                    {:else}
                      <span>{entry.item.price} FT</span>
                    {/if}
                  </div>
                </button>
              {/each}
            </div>
          </div>
        {/each}
        <p class="text-[11px] text-sand-500">
          Все предметы магазина продаются только за FT coins и из кейсов не выпадают. FT coins начисляются за ежедневный вход,
          задания, игру и кланы.
        </p>
      </div>
    {:else}
      <!-- Вкладка «Скин» -->
      <div class="grid grid-cols-1 gap-4 pb-2 lg:grid-cols-[240px_1fr]">
        <!-- Мой скин -->
        <div class="glass flex flex-col rounded-2xl p-4">
          <h2 class="text-center text-sm font-bold text-sand-50">Мой скин</h2>
          <div class="mt-3 grid min-h-[180px] flex-1 place-items-center rounded-2xl bg-gradient-to-b from-coal-700 to-coal-900 p-3">
            {#if skinChosen}
              <div class="relative flex h-40 w-full items-end justify-center">
                {#if activeCloak}
                  {#if activeCloak.url}
                    <img
                      src={activeCloak.url}
                      alt="Плащ: {activeCloak.name}"
                      class="absolute top-3 right-2 h-28 w-9 rounded-b-lg border border-white/15 object-cover opacity-90 [image-rendering:pixelated]"
                      title="Плащ: {activeCloak.name}"
                    />
                  {:else}
                    <div
                      class="absolute top-3 right-2 h-28 w-9 rounded-b-lg border border-white/15 opacity-90 shadow-lg"
                      style="background-image: {activeCloak.style}"
                      title="Плащ: {activeCloak.name}"
                    ></div>
                  {/if}
                {:else if elyCloak}
                  <img
                    src={elyCloak}
                    alt="Плащ Ely.by"
                    class="absolute top-3 right-2 h-28 w-9 rounded-b-lg border border-white/15 object-cover opacity-90 [image-rendering:pixelated]"
                  />
                {/if}
                <div class="relative z-10 h-36 w-[72px] drop-shadow-[0_10px_24px_rgba(0,0,0,0.55)]">
                  <SkinPreview
                    variant={profile.skinId === "alex" ? "alex" : "steve"}
                    palette={myCatalogSkin?.palette}
                    texture={myTexture}
                  />
                </div>
              </div>
            {:else}
              <p class="text-xs text-sand-500">Скин ещё не выбран</p>
            {/if}
          </div>
          <p class="mt-3 text-center text-xs font-semibold text-sand-200">{mySkinLabel}</p>
          {#if activeCloak}
            <p class="mt-1 text-center text-[11px] text-sand-500">Плащ: {activeCloak.name}</p>
          {:else if profile.skinSource === "ely" && profile.elySkin?.cloakDataUrl}
            <p class="mt-1 text-center text-[11px] text-sand-500">Плащ: Ely.by</p>
          {/if}
        </div>

        <div class="space-y-4">
          <!-- Свой скин -->
          <div class="glass rounded-2xl p-4">
            <h2 class="text-sm font-bold text-sand-50">Свой скин</h2>
            <p class="mt-1 text-xs leading-relaxed text-sand-400">
              Добавить свой файл или нарисовать скин можно на сайте. Войдите там под тем же аккаунтом. Поддерживается PNG
              64×64 или 64×32 до 1 МБ.
            </p>
            <div class="mt-3 flex flex-wrap items-center gap-2">
              <input
                bind:this={fileInput}
                type="file"
                accept="image/png,.png"
                class="hidden"
                onchange={onSkinFileChange}
              />
              <button
                type="button"
                onclick={() => fileInput?.click()}
                disabled={skinBusy}
                class="rounded-xl bg-coal-700 px-4 py-2.5 text-sm font-semibold text-sand-50 transition-colors hover:bg-coal-600 disabled:cursor-progress disabled:opacity-60"
              >
                Добавить свой скин
              </button>
              <button
                type="button"
                onclick={() => void openExternal(SITE_URL)}
                class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105"
              >
                Перейти на сайт
              </button>
              {#if profile.skinSource === "custom"}
                <span class="rounded-lg bg-coal-800 px-3 py-1.5 text-[11px] font-semibold text-online">Свой скин выбран</span>
              {/if}
            </div>
          </div>

          <!-- Скин с Ely.by -->
          <div class="glass rounded-2xl p-4">
            <h2 class="text-sm font-bold text-sand-50">Скин с Ely.by</h2>
            <p class="mt-1 text-xs leading-relaxed text-sand-400">
              При входе через Ely.by скин подгружается автоматически — он задаётся на сайте ely.by. Лаунчер также загрузит
              плащ (если он надет) и сохранит их в папку скинов.
            </p>
            <form
              class="mt-3 flex flex-wrap items-center gap-2"
              onsubmit={(event) => {
                event.preventDefault();
                void loadElySkin();
              }}
            >
              <input
                bind:value={elyNick}
                maxlength="16"
                placeholder="Ник на Ely.by"
                aria-label="Ник на Ely.by"
                class="{inputClass} max-w-[240px]"
              />
              <button
                type="submit"
                disabled={skinBusy}
                class="shrink-0 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-4 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-progress disabled:opacity-60"
              >
                {skinBusy ? "Загружаем…" : "Загрузить скин"}
              </button>
              <button
                type="button"
                disabled={skinBusy || !elyNick.trim()}
                onclick={() => void loadElySkin()}
                class="shrink-0 rounded-xl bg-coal-700 px-4 py-2.5 text-sm font-semibold text-sand-50 transition-colors hover:bg-coal-600 disabled:cursor-not-allowed disabled:opacity-60"
                title="Обновить скин с ely.by"
              >
                Обновить
              </button>
              {#if profile.skinSource === "ely"}
                <span class="rounded-lg bg-coal-800 px-3 py-1.5 text-[11px] font-semibold text-online">
                  Выбран: {profile.elySkin?.nick}
                </span>
              {/if}
            </form>
            {#if skinError}
              <p class="mt-2 rounded-lg border border-offline/30 bg-offline/10 px-3 py-2 text-[11px] text-offline" role="alert">
                {skinError}
              </p>
            {/if}
            {#if skinMessage}
              <p class="mt-2 rounded-lg border border-online/30 bg-online/10 px-3 py-2 text-[11px] text-online" role="status">
                {skinMessage}
              </p>
            {/if}
          </div>

          <!-- Мои скины (каталог с бэкенда) -->
          <div class="glass rounded-2xl p-4">
            <div class="flex flex-wrap items-baseline justify-between gap-2">
              <h2 class="text-sm font-bold text-sand-50">Мои скины</h2>
              {#if catalogNote}
                <span class="text-[10px] text-sand-500">{catalogNote}</span>
              {/if}
            </div>
            <div class="thin-scroll mt-3 flex max-h-[280px] flex-wrap gap-2.5 overflow-y-auto pr-1">
              {#each catalog.skins as item (item.id)}
                <button
                  type="button"
                  onclick={() => pickCatalogSkin(item)}
                  class="flex w-[104px] shrink-0 flex-col items-center rounded-xl border p-2 text-center transition-colors {profile.skinSource ===
                    'catalog' && profile.skinId === item.id
                    ? 'border-ember-400/70 bg-ember-500/10'
                    : 'border-white/10 bg-coal-800/60 hover:border-white/20'}"
                  title="Надеть скин «{item.name}»"
                >
                  <div class="h-28 w-14">
                    <SkinPreview palette={item.palette} texture={item.url ?? null} />
                  </div>
                  <span class="mt-1.5 w-full truncate text-[11px] font-semibold text-sand-100">{item.name}</span>
                  <span class="text-[10px] {profile.skinSource === 'catalog' && profile.skinId === item.id ? 'text-ember-300' : 'text-sand-500'}">
                    {profile.skinSource === "catalog" && profile.skinId === item.id ? "Выбран" : "Надеть"}
                  </span>
                </button>
              {/each}
            </div>

            <!-- Плащи (каталог с бэкенда) -->
            <div class="mt-4 border-t border-white/10 pt-3">
              <div class="flex items-baseline justify-between gap-2">
                <h3 class="text-sm font-bold text-sand-50">Мои плащи</h3>
                {#if profile.cloakId}
                  <button
                    type="button"
                    onclick={() => setCloak(null)}
                    class="text-[11px] font-semibold text-sand-400 hover:text-sand-50"
                  >
                    Снять плащ
                  </button>
                {/if}
              </div>
              <div class="mt-2.5 grid grid-cols-2 gap-2 sm:grid-cols-3 xl:grid-cols-6">
                {#each catalog.cloaks as cloak (cloak.id)}
                  <button
                    type="button"
                    onclick={() => pickCloak(cloak)}
                    class="rounded-xl border p-2 text-center transition-colors {profile.cloakId === cloak.id
                      ? 'border-ember-400/70 bg-ember-500/10'
                      : 'border-white/10 bg-coal-800/60 hover:border-white/20'}"
                    title="Надеть плащ «{cloak.name}»"
                  >
                    {#if cloak.url}
                      <img
                        src={cloak.url}
                        alt="Плащ «{cloak.name}»"
                        class="mx-auto block h-14 w-10 rounded-b-lg border border-white/10 object-cover [image-rendering:pixelated]"
                      />
                    {:else}
                      <span class="mx-auto block h-14 w-10 rounded-b-lg border border-white/10" style="background-image: {cloak.style}"></span>
                    {/if}
                    <span class="mt-1.5 block truncate text-[11px] font-semibold text-sand-100">{cloak.name}</span>
                    <span class="block text-[10px] {profile.cloakId === cloak.id ? 'text-ember-300' : 'text-sand-500'}">
                      {profile.cloakId === cloak.id ? "Выбран" : "Надеть"}
                    </span>
                  </button>
                {/each}
              </div>
            </div>

            <p class="mt-3 text-[11px] leading-relaxed text-sand-500">
              Скин появится в игре со следующего запуска в офлайн-режиме. Его видите вы и друзья, зашедшие в ваш мир.
            </p>
          </div>
        </div>
      </div>
    {/if}
  </div>
</section>

<!-- Модалка предмета магазина (04.jpg) -->
{#if itemModal}
  <div
    class="fixed inset-0 z-[70] flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm"
    role="presentation"
    onclick={(event) => {
      if (event.target === event.currentTarget) itemModal = null;
    }}
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="shop-item-title"
      class="glass w-full max-w-[430px] rounded-2xl p-6 text-center shadow-2xl"
    >
      <h2 id="shop-item-title" class="w-full text-left text-lg font-extrabold text-sand-50">{itemModal.item.name}</h2>

      <div class="mt-4 grid min-h-[170px] place-items-center rounded-2xl bg-coal-900/50 p-4">
        {#if itemModal.kind === "frame"}
          <FramePreview frame={itemModal.item} avatarImage={avatar.image ?? null} {letter} size={144} />
        {:else if itemModal.kind === "badge"}
          {#if itemModal.item.image}
            <img
              src={itemModal.item.image}
              alt="Значок «{itemModal.item.name}»"
              class="h-32 w-32 object-contain [image-rendering:pixelated] {ownsItem("badge", itemModal.item.id)
                ? ''
                : 'opacity-60'}"
            />
          {:else}
            <span
              class="grid h-32 w-32 place-items-center rounded-full bg-coal-800 text-4xl font-bold text-sand-200"
              >{itemModal.item.name.charAt(0)}</span
            >
          {/if}
        {:else if itemModal.kind === "avatar"}
          <img
            src={itemModal.item.image}
            alt="Аватарка «{itemModal.item.name}»"
            class="h-32 w-32 rounded-full object-cover [image-rendering:pixelated]"
          />
        {:else if itemModal.kind === "background"}
          {#if itemModal.item.image}
            <div
              class="h-32 w-full max-w-[300px] rounded-xl bg-cover bg-center"
              style="background-image: url('{itemModal.item.image}')"
            ></div>
          {:else}
            <div class="h-32 w-full max-w-[300px] rounded-xl" style="background-image: {itemModal.item.style}"></div>
          {/if}
        {:else}
          <span
            class="block max-w-full truncate bg-clip-text text-3xl font-extrabold text-transparent"
            style="background-image: {itemModal.item.style}">{nick}</span
          >
        {/if}
      </div>

      <p class="mt-4 text-xs leading-relaxed text-sand-300">
        Только за FT coins, из кейсов не выпадает. У вас {profile.coins} FT coins.
      </p>

      <div class="mt-4 flex items-center justify-center gap-2.5">
        {#if isEquipped(itemModal.kind, itemModal.item.id)}
          <button
            type="button"
            disabled
            class="rounded-xl bg-coal-700 px-5 py-2.5 text-sm font-bold text-ember-300 opacity-80"
          >
            Надето
          </button>
        {:else if ownsItem(itemModal.kind, itemModal.item.id)}
          <button
            type="button"
            onclick={() => {
              if (itemModal) tryEquip(itemModal.kind, itemModal.item, true);
            }}
            class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105"
          >
            Надеть
          </button>
        {:else if profile.coins < itemModal.item.price}
          <button
            type="button"
            disabled
            class="cursor-not-allowed rounded-xl bg-amber-900/40 px-5 py-2.5 text-sm font-bold text-amber-200/70"
          >
            Не хватает {itemModal.item.price - profile.coins}
          </button>
        {:else}
          <button
            type="button"
            onclick={() => {
              if (itemModal) tryEquip(itemModal.kind, itemModal.item, true);
            }}
            class="flex items-center gap-2 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105"
          >
            Купить за {itemModal.item.price}
          </button>
        {/if}
        <button
          type="button"
          onclick={() => (itemModal = null)}
          class="rounded-xl bg-coal-800 px-5 py-2.5 text-sm font-bold text-sand-100 transition-colors hover:bg-coal-700"
        >
          Закрыть
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- Модалка награды из кейса -->
{#if caseReward}
  <div
    class="fixed inset-0 z-[75] flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm"
    role="presentation"
    onclick={(event) => {
      if (event.target === event.currentTarget) caseReward = null;
    }}
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="case-reward-title"
      class="glass w-full max-w-[420px] rounded-2xl p-6 text-center shadow-2xl"
    >
      <p class="text-[11px] font-bold tracking-[0.18em] uppercase" style="color: {caseReward.rarityColor}">
        {caseReward.rarityLabel} · {caseReward.free ? "кейс за игру" : "купленный кейс"}
      </p>
      <h2 id="case-reward-title" class="mt-1 text-xl font-extrabold text-sand-50">
        {caseReward.itemName ? "Вам выпало" : "Компенсация FT coins"}
      </h2>

      <div class="mt-4 grid min-h-[170px] place-items-center rounded-2xl bg-coal-900/50 p-4">
        {#if caseReward.itemKind === "frame"}
          <span class="block h-32 w-32 rounded-full p-2" style="background-image: {caseReward.itemStyle}">
            {#if avatar.image}
              <img
                src={avatar.image}
                alt=""
                class="h-full w-full rounded-full bg-coal-800 object-cover [image-rendering:pixelated]"
              />
            {:else}
              <span class="grid h-full w-full place-items-center rounded-full bg-coal-800 text-3xl font-extrabold text-sand-100">
                {letter}
              </span>
            {/if}
          </span>
        {:else if caseReward.itemKind === "avatar"}
          {#if caseReward.itemImage}
            <img
              src={caseReward.itemImage}
              alt="Аватарка «{caseReward.itemName}»"
              class="h-32 w-32 rounded-full object-cover [image-rendering:pixelated]"
            />
          {:else}
            <span class="grid h-32 w-32 place-items-center rounded-full bg-coal-800 text-3xl font-extrabold text-sand-100">
              {letter}
            </span>
          {/if}
        {:else if caseReward.itemKind === "background"}
          {#if caseReward.itemImage}
            <div
              class="h-32 w-full max-w-[300px] rounded-xl bg-cover bg-center"
              style="background-image: url('{caseReward.itemImage}')"
            ></div>
          {:else}
            <div class="h-32 w-full max-w-[300px] rounded-xl" style="background-image: {caseReward.itemStyle}"></div>
          {/if}
        {:else if caseReward.itemKind === "gradient"}
          <span
            class="block max-w-full truncate bg-clip-text text-3xl font-extrabold text-transparent"
            style="background-image: {caseReward.itemStyle}">{nick}</span
          >
        {:else}
          <span class="text-4xl font-black text-amber-400">+{caseReward.coins} FT coins</span>
        {/if}
      </div>

      <p class="mt-4 text-sm font-bold text-sand-50">{caseReward.itemName ?? `${caseReward.coins} FT coins на баланс`}</p>
      {#if caseReward.itemName}
        <p class="mt-1 text-[11px] text-sand-500">Надеть предмет можно в «Магазине» или «Оформлении».</p>
      {/if}

      <button
        type="button"
        onclick={() => (caseReward = null)}
        class="mt-4 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-6 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105"
      >
        Забрать
      </button>
    </div>
  </div>
{/if}

<!-- Модалка промокода (06.jpg) и открытия кейса по промокоду -->
{#if promoOpen}
  <div
    class="fixed inset-0 z-[80] flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm"
    role="presentation"
    onclick={(event) => {
      if (event.target === event.currentTarget) closePromo();
    }}
  >
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="promo-title"
      class="glass w-full max-w-[470px] rounded-2xl p-6 shadow-2xl"
    >
      {#if promoResult}
        <div class="text-center">
          <p class="text-[11px] font-bold tracking-[0.18em] text-amber-300 uppercase">
            Промокод {promoResult.code} · {promoResult.tierLabel} кейс
          </p>
          <h2 id="promo-title" class="mt-1 text-2xl font-extrabold text-sand-50">Кейс открыт!</h2>

          <div
            class="mx-auto mt-4 grid min-h-[170px] w-full place-items-center rounded-2xl p-4"
            style="background-image: {promoResult.tierStyle}; "
          >
            <div class="grid min-h-[150px] w-full place-items-center rounded-xl bg-coal-950/65 p-4">
              {#if promoResult.reward.kind === "item"}
                {#if promoResult.reward.itemKind === "frame"}
                  <span class="block h-28 w-28 rounded-full p-1.5" style="background-image: {promoResult.reward.itemStyle}">
                    {#if avatar.image}
                      <img
                        src={avatar.image}
                        alt=""
                        class="h-full w-full rounded-full bg-coal-800 object-cover [image-rendering:pixelated]"
                      />
                    {:else}
                      <span class="grid h-full w-full place-items-center rounded-full bg-coal-800 text-2xl font-extrabold text-sand-100">
                        {letter}
                      </span>
                    {/if}
                  </span>
                {:else if promoResult.reward.itemKind === "avatar"}
                  {#if promoResult.reward.itemImage}
                    <img
                      src={promoResult.reward.itemImage}
                      alt="Аватарка «{promoResult.reward.itemName}»"
                      class="h-28 w-28 rounded-full object-cover [image-rendering:pixelated]"
                    />
                  {:else}
                    <span class="grid h-28 w-28 place-items-center rounded-full bg-coal-800 text-2xl font-extrabold text-sand-100">
                      {letter}
                    </span>
                  {/if}
                {:else if promoResult.reward.itemKind === "background"}
                  {#if promoResult.reward.itemImage}
                    <div
                      class="h-28 w-full max-w-[280px] rounded-xl bg-cover bg-center"
                      style="background-image: url('{promoResult.reward.itemImage}')"
                    ></div>
                  {:else}
                    <div class="h-28 w-full max-w-[280px] rounded-xl" style="background-image: {promoResult.reward.itemStyle}"></div>
                  {/if}
                {:else}
                  <span
                    class="block max-w-full truncate bg-clip-text text-3xl font-extrabold text-transparent"
                    style="background-image: {promoResult.reward.itemStyle}">{nick}</span
                  >
                {/if}
              {:else}
                <span class="text-3xl font-black text-amber-300">+{promoResult.reward.amount} FT coins</span>
              {/if}
            </div>
          </div>

          <p class="mt-4 text-base font-bold text-sand-50">
            {promoResult.caseName}{#if promoResult.reward.kind === "item"}: «{promoResult.reward.itemName}»{:else}: {promoResult.reward.amount} FT coins{/if}
          </p>
          {#if promoResult.bonusCoins > 0}
            <p class="mt-1 text-xs font-semibold text-amber-300">+ {promoResult.bonusCoins} бонусных FT coins</p>
          {/if}
          {#if promoResult.description}
            <p class="mt-1 text-[11px] text-sand-500">{promoResult.description}</p>
          {/if}
          <p class="mt-1 text-[11px] text-sand-500">
            Кейс «{promoResult.caseName}» ({promoResult.tierLabel.toLowerCase()}) — награда уже на балансе.
          </p>

          <button
            type="button"
            onclick={closePromo}
            class="mt-4 rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-6 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105"
          >
            Забрать
          </button>
        </div>
      {:else}
        <h2 id="promo-title" class="text-sm font-extrabold tracking-wider text-sand-50 uppercase">Промокод</h2>
        <form
          class="mt-3"
          onsubmit={(event) => {
            event.preventDefault();
            void submitPromo();
          }}
        >
          <input
            bind:value={promoCode}
            placeholder="ВВЕДИТЕ ПРОМОКОД"
            aria-label="Промокод"
            autocomplete="off"
            class="glass-input w-full rounded-xl px-4 py-3.5 text-sm tracking-wide text-sand-50 uppercase placeholder:text-sand-500/60"
          />
          {#if promoError}
            <p class="mt-2 rounded-lg border border-offline/30 bg-offline/10 px-3 py-2 text-xs text-offline" role="alert">
              {promoError}
            </p>
          {/if}
          <div class="mt-3 flex items-center gap-2.5">
            <button
              type="submit"
              disabled={promoBusy}
              class="rounded-xl bg-gradient-to-b from-amber-300 to-amber-500 px-5 py-2.5 text-sm font-bold text-amber-950 transition hover:brightness-105 disabled:cursor-progress disabled:opacity-60"
            >
              {promoBusy ? "Проверяем…" : "Получить"}
            </button>
            <button
              type="button"
              onclick={closePromo}
              disabled={promoBusy}
              class="rounded-xl bg-coal-800 px-5 py-2.5 text-sm font-bold text-sand-100 transition-colors hover:bg-coal-700 disabled:opacity-60"
            >
              Отмена
            </button>
          </div>
          <p class="mt-3 text-[11px] leading-relaxed text-sand-500">
            Промокод открывает один кейс от простого до платинового. Список кодов — в promocodes.yaml.
          </p>
        </form>
      {/if}
    </div>
  </div>
{/if}

