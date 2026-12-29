# update.md — журнал изменений FenixCraft Launcher v2

> **Назначение файла:** запись каждого действия агента (OpenCode) в репозиторий
> с датой и временем — чтобы помнить, что и зачем менялось, и при необходимости откатить.
> **Правило:** каждое новое действие дописывается новой записью в начале раздела «Журнал».
>
> - Репозиторий: https://github.com/BloodRayT/launcher_v2
> - Локальная копия: `C:\LLM\Development\launcher_v2` (ветка `main`)
> - База v1 (НЕ трогать): `X:\LLM\Разработка\launcher-1.0.18`
> - Основной проект v1: `X:\LLM\Разработка\launcher`
> - Бекенд: `https://fenixcraft.ru/api/launcher/` (общий с v1 — ломать v1-синхронизацию нельзя)

---

## Откат (шпаргалка)

| Что | Команда |
|---|---|
| Список версий | `git tag --list "v*"` / `git log --oneline` |
| Откатить весь релиз | `git checkout v0.11.0` (или `git revert <hash>`) |
| Откатить один коммит | `git revert <hash>` |
| Откатить конкретный файл | `git checkout <hash>~1 -- путь/к/файлу` |
| Пересобрать установщик | `git tag -f vX.Y.Z && git push -f origin vX.Y.Z` (CI соберёт заново) |

Теги релизов: `v0.1.0` → `v0.11.0` → `v0.12.0`.
Релизы собираются GitHub Actions (`.github/workflows/release.yml`, `tauri-action`) по тегам `v*`.

---

## Журнал

### 2026-12-30 01:10 — релиз v0.12.0

Версия поднята `0.11.0 → 0.12.0` в: `package.json`, `package-lock.json`,
`src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`,
`src/lib/stores/settings.svelte.ts` (FALLBACK_VERSION).
Коммит `release: v0.12.0`, тег `v0.12.0` → CI собирает установщики Windows/Linux/macOS.
Создан этот файл `update.md` (журнал изменений).

### 2026-12-29/30 01:00 — аватарки и фоны профиля, модалка запуска, Modrinth

Проверки: `npm run check` — 0 ошибок; `cargo test` — 64 passed / 0 failed;
`npm run build` — успешно; 20 ассетов попали в `build/img/`.

#### 1. Аватарки (новое меню профиля + везде вместо букв)

Проблема: во всех местах профиля рисовалась буква ника; аватарок не было вовсе.
Решение: 10 пиксель-портретов из `C:\LLM\Development\assets\avatar` → `static/img/avatars/1..10.webp`.

- `src/lib/data/catalog.ts`
  - `ShopItem` получил необязательное поле `image?: string` (CSS-`style` остался fallback).
  - Новый каталог `AVATARS` — 10 шт. (`avatar-1..avatar-10`), image `/img/avatars/N.webp`.
  - Цены: первая бесплатная, остальные 9 по 1500 FT coins.
- `src/lib/stores/profile.svelte.ts`
  - `avatarId` (default `avatar-1`), `ownedAvatars` (default `["avatar-1"]`).
  - `equipAvatar(id)`; покупка/экипировка/владение с kind `"avatar"`.
  - Аватарки в пуле кейса за игру (`openMysteryCase`) и промокейсов (`openPromoCase`).
  - Персистентность: `PersistedProfile`/`persistedSnapshot`/`loadPersistedProfile`.
  - Поле `itemImage` в `PromoReward` и `MysteryCaseReward` (чтобы модалки наград рисовали картинку).
- `src/lib/data/promo-cases.ts`
  - `PromoItemKind` расширен `"avatar"`; `findPromoItem` знает аватарки.
  - Платные аватарки добавлены в пулы эпического и платинового промокейсов.
- `src/lib/components/pages/ProfilePage.svelte`
  - Новая секция **«Аватарки»** между «Рамка аватара» и «Фон профиля» (10 плиток,
    купить/надеть, статусы «Надето/Есть/цена»).
  - Буквы заменены на `<img src={avatar.image}>` с fallback на букву: шапка,
    превью карточки, тайлы рамок, магазин, модалка предмета, награды кейса, промо-награды.
  - `ItemKind` = `"frame" | "avatar" | "background" | "gradient"`; `isEquipped`/`tryEquip`/`shopSections` — ветка avatar.
- `src/lib/components/TopNav.svelte`
  - Кнопка аккаунта: вместо буквы — картинка выбранной аватарки (`AVATARS.find(avatarId)`).

#### 2. Фоны профиля — картинки вместо CSS-градиентов

10 широких Minecraft-иллюстраций из `C:\LLM\Development\assets\fon` → `static/img/backgrounds/*.webp`.

- `catalog.ts`: `BACKGROUNDS` переписаны — 10 фонов с `image` и `style` (fallback).
  Цены похожи на старые: 1 бесплатно (`bg-fields`), 9 по 2500 FT coins.
- `ProfilePage.svelte`: фон-баннер превью, тайлы фона в секции «Фон профиля»,
  плитки магазина, модалки предмета и наград — `background-image: url(image)` с fallback на `style`.

#### 3. Модалка «Параметры запуска» — упрощена (по фидбеку пользователя)

- `src/lib/components/LaunchControl.svelte`
  - **Удалена** строка Java (индикатор + кнопки «Установить»/«Синхронизировать»):
    Java ставится автоматически при «Играть» (`ensure_java_for_launch` в Rust),
    синхронизация модов тоже выполняется при запуске (`core::sync`).
  - **Удалена** секция «Сервер» (4 кнопки + «Адрес: play.fenixcraft.ru»).
  - **Добавлена** секция «Режим запуска» — 2 кнопки:
    «Сервер сборки» (подпись — имя выбранной сборки) и «Одиночная игра» (без подключения).
  - Подпись: «Java, сервер и моды подгружаются автоматически при запуске».
- `src/lib/stores/launch.svelte.ts`
  - `launch.playMode: "build" | "solo"` (default `"build"`).
  - `serverForBuild(buildId)`: явное соответствие `DEFAULT_SERVER_FOR_BUILD`
    (1.21.1 → play.fenixcraft.ru, 26.2 → play2.fenixcraft.ru); для сборок Modrinth и
    прочих — по версии MC: `26.x → play2.fenixcraft.ru`, иначе `play.fenixcraft.ru`.
  - `startLaunch()` передаёт в `launch_profile` параметр `server`
    (пусто при «одиночной игре»); запись в журнал с сервером.

#### 4. Быстрый вход на сервер (quick play) — Rust

- `src-tauri/src/launch/process.rs`
  - `LaunchOptions.server: Option<String>` — адрес быстрого входа.
  - `supports_quick_play(version)`: MC ≥ 1.20 (minor ≥ 20) или major > 1 (26.x).
  - `build_args`: если сервер передан и версия поддерживает —
    `--quickPlayMultiplayer host[:25565]` (порт по умолчанию 25565, как в v1).
  - Тест `quick_play_support_matches_minecraft_versions`.
- `src-tauri/src/launch/mod.rs`
  - `launch_profile(..., server: Option<String>)` — трим и фильтр пустых; проброс в `LaunchOptions`.

#### 5. Modrinth — починен каталог + строковые ошибки

- `src-tauri/src/core/modrinth.rs`
  - **Баг:** `search_facets` строил плоский JSON-массив `["project_type:modpack"]`
    вместо вложенного `[["project_type:modpack"]]` → Modrinth API отвечал HTTP 400
    («Не удалось загрузить каталог Modrinth»). Исправлено + 2 теста.
  - Живой-тест: total=19663, hits=18 — каталог отвечает.
- `src/lib/components/pages/BuildsPage.svelte`
  - `modrinthErrorMessage`: добавлена ветка `typeof err === "string"`
    (Tauri invoke отклоняется строкой — текст ошибки Rust теперь показывается).

#### 6. Промокод (ранее в этой же сессии, не закоммичен до этого момента)

- `ProfilePage.svelte`: окно промокода восстановлено полностью из `cce4107^`
  (кнопка, модалки, обработчики, Escape) — было удалено коммитом polish `cce4107`.

---

## История релизов

### v0.11.0 — 2026-12-29 (коммит `b9bf106`, тег `v0.11.0`)

- `cce4107` polish: авто-Java без кнопки «Установить», прогресс загрузки только при
  запуске/скачивании сборки, каталог скинов с бекенда (`GET /skins/catalog`, кэш
  `cosmetics.json`, fallback bundled), иконка приложения fenix (`npx tauri icon app-icon.png`),
  удалены окна «Обратная связь» и «Промокод» (промокод возвращён 2026-12-29/30).
- `59ab79e` ci: release-сборка Windows/Linux/macOS по тегам `v*` (tauri-action).
- Релиз: 9 ассетов, CI ≈ 9m39s. Пользователь установил v0.11.0.

### v0.1.0 — первый публичный релиз

- 9 ассетов, CI успешно.

---

## Дерево файлов (источники, без node_modules/target/.svelte-kit/build)

```
launcher_v2/
├── .github/workflows/release.yml      # CI: сборка установщиков по тегам v* (tauri-action)
├── .gitignore
├── .vscode/                           # extensions.json, settings.json
├── README.md                          # написан пользователем — агентом НЕ трогать
├── app-icon.png                       # исходник иконки (fenix)
├── package.json / package-lock.json   # версия приложения (SvelteKit + Svelte 5)
├── tsconfig.json / vite.config.js
├── update.md                          # этот журнал
│
├── design/reference/                  # референсы дизайна (01-main-screen … 05-news-badges)
│
├── static/
│   ├── favicon.png / svelte.svg / tauri.svg / vite.svg
│   ├── img/                           # статика, раздаётся как /img/...
│   │   ├── phoenix.webp, hero-background.webp, ... (старые ассеты)
│   │   ├── avatars/1..10.webp         # НОВОЕ: 10 аватарок (пиксель-портреты)
│   │   └── backgrounds/*.webp         # НОВОЕ: 10 фонов профиля (Minecraft-иллюстрации)
│
├── src/
│   ├── app.css / app.html
│   ├── routes/                        # +layout.svelte, +layout.ts, +page.svelte
│   ├── lib/
│   │   ├── components/
│   │   │   ├── AccountModal.svelte        # вход Ely.by OAuth2 (+2FA) / офлайн
│   │   │   ├── BackgroundLayer.svelte     # фоновый слой (/img/hero-background.webp)
│   │   │   ├── CoinsModal.svelte          # FT coins
│   │   │   ├── DeveloperQrModal.svelte
│   │   │   ├── LaunchControl.svelte       # split-кнопка «Играть» + попап параметров
│   │   │   │                              #   (сборка + режим запуска; Java/сервер — авто)
│   │   │   ├── NewsCard.svelte
│   │   │   ├── SkinPreview.svelte         # 3D-превью скина/плаща
│   │   │   ├── StatusBar.svelte
│   │   │   ├── TelegramLinkModal.svelte
│   │   │   ├── TopNav.svelte              # вкладки + кнопка аккаунта (аватарка-картинка)
│   │   │   └── pages/
│   │   │       ├── BuildsPage.svelte      # сборки: официальные, Modrinth, сообщество
│   │   │       ├── ClanPage.svelte / EventsPage.svelte / FriendsPage.svelte
│   │   │       ├── JournalPage.svelte     # журнал событий
│   │   │       ├── ProfileManager.svelte  # управление профилями (installProfile и т.д.)
│   │   │       ├── ProfilePage.svelte     # профиль: рамка, АВATARКИ, фон, градиенты,
│   │   │       │                          #   магазин, кейсы, промокод
│   │   │       └── SettingsPage.svelte
│   │   ├── data/
│   │   │   ├── catalog.ts               # ShopItem(+image), AVATARS, BACKGROUNDS,
│   │   │   │                            #   FRAMES, NICK_GRADIENTS, CASES, findShopItem
│   │   │   ├── cosmetics.ts             # скины/плащи (бекенд /skins/catalog + кэш)
│   │   │   ├── promo-cases.ts           # 5 уровней промокейсов (+kind "avatar")
│   │   │   └── social.ts                # ссылки соцсетей
│   │   ├── stores/
│   │   │   ├── journal.svelte.ts        # журнал (журнал в UI)
│   │   │   ├── launch.svelte.ts         # состояние запуска: BUILDS, SERVERS,
│   │   │   │                            #   playMode, serverForBuild, startLaunch→invoke
│   │   │   ├── nav.svelte.ts            # вкладки/секции
│   │   │   ├── profile.svelte.ts        # аватарки/фоны/рамки/градиенты, FT coins,
│   │   │   │                            #   кейсы, промокод, персистентность
│   │   │   ├── servers.svelte.ts        # пинг серверов (PREVIEW_SERVERS)
│   │   │   └── settings.svelte.ts       # launcher.json / localStorage, FALLBACK_VERSION
│   │   └── utils/
│   │       ├── platform.ts              # isTauri-обвязки, errorText, openExternal
│   │       └── promo.ts                 # проверка промокода (браузерный fallback YAML)
│
└── src-tauri/
    ├── Cargo.toml / Cargo.lock         # версия (0.12.0), reqwest (rustls), и пр.
    ├── build.rs / tauri.conf.json      # tauri: версия, bundle,windows-инсталлятор
    ├── capabilities/default.json       # разрешения Tauri
    ├── resources/promocodes.yaml       # промокоды (уровни simple→platinum)
    ├── icons/                          # сгенерированы: npx tauri icon app-icon.png
    │   ├── icon.ico / icon.icns / icon.png / *Logo.png
    │   ├── android/mipmap-*/           # мipmap-наборы
    │   └── ios/                        # AppIcon-наборы
    └── src/
        ├── main.rs / lib.rs            # entry, регистрация команд Tauri
        ├── auth/                       # ely.rs (OAuth2+2FA), offline.rs, mod.rs
        ├── core/
        │   ├── admin.rs / community.rs / config.rs / cosmetics.rs / events.rs
        │   ├── feedback.rs             # команды обратной связи (остались в Rust, UI удалён)
        │   ├── gameskins.rs            # authlib-injector (скины в игре)
        │   ├── install.rs / instances.rs / loaders.rs / mod.rs
        │   ├── modrinth.rs             # поиск Modrinth (исправлены фасеты 2026-12-29/30)
        │   ├── mrpack.rs               # установка .mrpack
        │   ├── news.rs / notify.rs / paths.rs / profiles.rs / progress.rs
        │   ├── promo.rs                # промокоды (YAML)
        │   ├── social.rs / sync.rs     # синхронизация файлов сборок с бекенда
        │   ├── telegram.rs / versions.rs  # версии, ResolvedVersion(root_id), inheritsFrom
        ├── java/manager.rs             # поиск/скачивание Java (ensure_java)
        ├── launch/
        │   ├── mod.rs                  # launch_profile(+server), cancel_launch, авто-Java,
        │   │                           #   ensure_vanilla/loaders, sync official-сборок
        │   ├── process.rs              # build_args, --quickPlayMultiplayer, spawn, stop
        │   └── progress.rs             # событие launch-progress
        ├── net/                        # api.rs, backend.rs, download.rs, pin.rs, status.rs
        ├── security/                   # dpapi.rs (секреты Windows), integrity.rs (SHA-256, id)
        └── updater/                    # self-update
```

---

## Запланировано (сделано или в очереди)

- [ ] Проверить v0.12.0 в игре: quick play на play.fenixcraft.ru (MC 1.21.1) —
      должно само открывать сервер после запуска; «Одиночная игра» — без подключения.
- [ ] Проверить аватарки/фоны в собранном приложении (в браузерном превью /img/ работает).
- [ ] (возможно) persist `playMode` в настройки (сейчас не сохраняется между запусками —
      требует поля в Rust `LauncherConfig`).
- [ ] (возможно) аватарки в магазин `CASES` (каталог за FT coins) — сейчас участвуют
      только в кейсах за игру и промокейсах.
- [ ] (возможно) сервер Modrinth-сборок по MC-версии — трактовка предварительная
      (26.x → play2, иначе play); уточнить у пользователя.

## Постоянные правила работы

- Отвечать по-русски.
- `README.md` не трогать (написан пользователем).
- `X:\LLM\Разработка\launcher-1.0.18` (база v1) не трогать никогда.
- Не ломать Ely.by OAuth2 + 2FA, v1-синхронизацию на общем бекенде, текущий дизайн.
- Прогресс/мониторинг — показывать только при «Играть» или скачивании сборки.
- Каждое действие дописывать в этот журнал с датой и временем.
- PowerShell: stderr от git/cargo даёт ложный exit 1 — проверять фактический результат.
- Контекст7: `resolve-library-id` требует оба параметра (`query` + `libraryName`).