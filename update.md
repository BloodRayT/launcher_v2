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

Теги релизов: `v0.1.0` → `v0.11.0` → `v0.12.0` → `v0.13.0`.
Релизы собираются GitHub Actions (`.github/workflows/release.yml`, `tauri-action`) по тегам `v*`.

---

## Журнал
### 2026-12-31 06:22 — релиз v0.14.0
- Версия поднята `0.13.0 → 0.14.0` в: `package.json`, `package-lock.json`,
  `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`,
  `src/lib/stores/settings.svelte.ts` (FALLBACK_VERSION).
- `RELEASE_NOTES.md` переписан под 0.14.0: автообновление, тикеты обращений,
  квадратное оформление и значки, ивенты с призами, друзья/кланы/чат, вход Microsoft;
  промокоды убраны (уже вышли в 0.13.0 — не дублируем).
- `release.yml`: добавлен env `FENIX_MS_CLIENT_ID` (Client ID Azure-приложения для
  входа Microsoft). Пока secret не задан в репозитории, вкладка «Microsoft» честно
  показывает «вход не настроен в этой сборке» (`option_env!` → None).
- Проверки перед тегом: `cargo check` exit 0 (единственное предупреждение —
  пресуществующее `unused dependency serde_yaml`), `npm run check` — 0/0.
- Коммит `release: v0.14.0` (`fd3988c`), тег `v0.14.0` (лайтвейт, как у 0.13.0) →
  CI собрал все 4 платформы (windows/ubuntu/macos x2) **успешно**; GitHub Release
  опубликован (не draft) с 9 установщиками (exe/msi, AppImage/deb/rpm, dmg/tar.gz).
- Бэкенд жив: `/api/launcher/health` → 200; `/news` → 200 `{"success":false,"posts":[]}`
  (пустая лента: в админке нет новостей + не задан `VK_TOKEN` — это не ошибка).

### 2026-12-31 06:17 — MixAuth в v2: вход Microsoft (device code), CustomSkinLoader, --xuid/--userType (задача 8)
- Новый модуль `src-tauri/src/auth/microsoft.rs`: полный порт device-code входа из v1
  (`core/src/microsoft.rs`) — request_device_code, poll_device_login (короткие сбои сети
  не прерывают вход), refresh_microsoft_tokens, XBOX→XSTS→`login_with_xbox`
  (`XBL3.0 x={uhs};{token}`), проверка профиля Minecraft (404 → «нет Java Edition»),
  понятные ошибки XSTS (2148916227/…/2148916238). Ошибки — `String` (в v2 нет LauncherError),
  сетевые начинаются с префикса «Сеть недоступна» (`NET_ERROR`).
- Refresh-токен Microsoft хранится в `launcher.json` запечатанным DPAPI
  (`security::dpapi::protect`/`unprotect`, формат `dpapi:<base64>`); токен Minecraft —
  только в памяти до запуска. Новые поля конфига: `ms_username`, `ms_uuid`,
  `ms_refresh_token`; `normalized` знает режим `"microsoft"` (тест обновлён).
- Команды `ms_login_available` / `ms_login_start` / `ms_login_cancel` / `ms_logout`
  (по образцу v1 `accounts.rs`): generation-счётчик против устаревших входов, события
  `ms:login-done` (новый конфиг) / `ms:login-failed` (текст). Client ID берётся из
  `option_env!("FENIX_MS_CLIENT_ID")` — до установки переменной репозитория и env в
  `release.yml` кнопка честно показывает «вход не настроен».
- `launch/mod.rs`: `resolve_auth` стал async + ветка `microsoft` — refresh → XBOX →
  XSTS → Minecraft при каждом запуске; без сети игра запускается под сохранённым ником
  (warning в прогрессе). `launch/process.rs`: `AuthInfo.xuid`, подстановка `${auth_xuid}`;
  user_type: offline → `legacy`, ely → `mojang`, microsoft → `msa`.
- Новый модуль `src-tauri/src/core/skinloader.rs` (порт v1 `skin_loader.rs`): конфиг
  CustomSkinLoader пишется в инстанс при каждом запуске (FenixCraft → ElyBy → Mojang →
  LocalSkin), мод ставится сам лаунчер через Modrinth API (манифесты сборок моды не
  раздают; universal jar 15.x, поддерживает 1.21.1 и 26.2), флаг
  `-Dcustomskinloader.ignorePatchFailure=true` в JVM-аргументах. `sync.rs`:
  keep-list — jar `customskinloader*` не удаляется `remove_foreign_mods`.
  `version_marker_jar` НЕ перенесён (classpath всегда содержит ванильный клиент).
- Фронтенд: режим `"microsoft"` в типах `AccountMode`/`LauncherConfig`/`authMode`;
  вкладка «Microsoft» в `AccountModal.svelte` (код устройства + открытие страницы
  входа, ожидание подтверждения, сессия с выходом, честное «не настроен»);
  `settings.config` обновляется из события `ms:login-done` (save_config не затрёт
  сессию); ники/подписи — TopNav, ProfilePage, BuildsPage, ClanPage, SettingsPage;
  `initFirstRun` в `+page.svelte` узнаёт сохранённый аккаунт Microsoft.
- Проверка: `cargo check` ok, `cargo test --lib` — 71 passed / 0 failed (3 новых теста
  microsoft, 2 skinloader), `npm run check` — 0 errors / 0 warnings.

### 2026-12-31 05:45 — мост префиксов кланов на VDS: теги в LuckPerms
- `clan-prefix-bridge.py` на сервере (89.34.219.72): каждые 2 минуты (cron + flock)
  тянет `GET /social/bridge/clan-prefixes?token=…` (EVENTS_BRIDGE_TOKEN) и через
  `screen -S fenix-mc -X stuff` выставляет/снимает префиксы `meta setprefix 100
  &6[ТЕГ]&r` (вес 100 — выше групповых 0); при выходе/распуске префикс снимается.
- Задеплоен, `py_compile` ок, ручные прогоны rc=0; crontab дополнен второй строкой.

### 2026-12-31 05:30 — клиент социалки v2: друзья, кланы, чат (задача 7, клиентская часть)
- Rust: `core/social.rs` (18 команд к `/social/*` через identity-заголовки),
  `economy.rs` + DELETE (заявки в друзья), регистрация в `lib.rs`.
- Стор `social.svelte.ts`, переписанные `FriendsPage.svelte` (заявки, поиск по нику,
  блок/разблок, чат) и `ClanPage.svelte` (создание/приглашения/состав/звания/чат клана),
  тег клана рядом с ником в `TopNav.svelte`. Коммит `360fe56` (10 файлов, +948/−645).
- Проверка: `npm run check` 0/0, `cargo check` Finished.

### 2026-12-31 05:12 — бэкенд социалки: друзья, кланы, чат (задача 7, серверная часть)
- Новый модуль `backend/social.py` (роутер `/api/launcher/social`): друзья
  (заявка/принять/отклонить/удалить), блокировка (расторгает дружбу и убирает
  сообщения из чата), кланы (создание с тегом 2–6 латиниц/цифр, приглашение,
  принятие, кик, выход с передачей лидерства старейшему, распускание при последнем
  выходе, звания глава/куратор/боец), чат с комнатами `all`/`clan` (тег клана
  в сообщении, антифлуд 1 сообщение/2 с, пагинация по id, скрытие заблокированных).
- Identity — общий контракт экономики: Bearer JWT Ely.by или `X-Offline-Nick`;
  публичный список кланов доступен и анонимам (`joined=false`).
- Мост игровых префиксов: `GET /social/bridge/clan-prefixes?token=…` (тот же
  EVENTS_BRIDGE_TOKEN, что у призов) — состав кланов для скрипта на VDS, который
  будет выставлять теги в LuckPerms (префикс в чате/табе сервера).
- Схема БД (`store.py`): таблицы friends, blocks, clans, clan_members,
  clan_invites, chat_messages; роутер подключён в `app.py`.
- Тесты `tests/test_social.py` (5): полный жизненный цикл друзей, блок и чат,
  клан (создание→кик→наследие→распуск), комнаты чата и антифлуд, мост префиксов.
  Вся сюита: **107 passed**.
- v1 коммит `2b0cdbb`; задеплоено на fenixcraft.ru (пересборка контейнера),
  смоук-тест: /events 200, /social/clans — пустой список, /social/friends — ок.

### 2026-12-31 04:30 — ивенты в лаунчере v2: живые карточки, участие, админка (задача 10, клиент)
- `EventsPage.svelte` переписан с мёртвых демо-работ (EventWork/EVENT_WORKS
  удалены из catalog.ts) на реальные карточки из бэкенда: картинка события
  (h-36 object-cover + заглушка), бейдж, призы, счётчик участников, кнопки
  вступить/выйти, состояния загрузки/пустоты/ошибки.
- Новый стор `stores/events.svelte.ts` (список, joined, участие/выход).
- `AdminCabinet.svelte`: вкладка «Ивенты» — полный CRUD событий (название,
  бейдж, текст, приз-монеты, приз-предмет, активность), загрузка картинки
  (base64 ≤6 МБ), список участников, выдача приза (монеты + предметы в очередь
  моста на игровом VDS).
- Проверено: `npm run check` — 0 ошибок; `cargo check` — ок.
- v2 коммит `8942e27` (6 файлов, +522/−154), локально до релиза 0.14.

### 2026-12-31 02:14 — автоматическая проверка обновлений: окно «Вышло обновление лаунчера!»
- Новый UpdateModal.svelte: при запуске (через 4 с, если в настройках включено
  «Обновлять автоматически при запуске») зовёт check_update_prefer_server
  (version.json на бекенде → откат на GitHub Releases); при новой версии показывает
  окно: логотип, версии, список нововведений (текст релиза) и кнопку «Обновить» —
  скачивает установщик для платформы (SHA-256) и запускает install_update.
  Закрытие (X) — до следующего запуска. Смонтирован в +page.svelte под окном бана.
  Настройка autoUpdate раньше была «мёртвой» — теперь управляет автопроверкой.
- release.yml: шаг «Read release notes» (паттерн v1): верхний раздел RELEASE_NOTES.md
  (до следующего `## `) + инструкция по установке становятся текстом релиза (releaseBody).
- Новый RELEASE_NOTES.md: список изменений по версиям для workflow релизов.
- Проверено: svelte-check — 0 ошибок/0 предупреждений. Примечание: fenixcraft.ru/version.json
  отдаёт 404 (на бекенде такого эндпоинта нет) — проверка обновлений работает через откат на GitHub.

### 2026-12-31 01:54 — обращения игроков: форма вместо QR, окно ответа администрации, склейка тикетов
- «Написать разработчику» (DeveloperQrModal → DeveloperContactModal): вместо QR-кода —
  форма тикета (категория: Баг/Проблема, Предложение, Вопрос + текст + «Отправить»),
  отправка через feedback_send → POST /api/launcher/feedback.
- Новый AdminReplyModal («Сообщение от администрации», в стиле окна бана): при запуске
  лаунчера проверяет feedback_mine и показывает первый ответ с новостями; окно НЕ исчезает
  кликом мимо/Escape — только «Закрыть»/«Отправить сообщение», после чего id тикета
  добавляется в profile.readFeedbackIds (персистентно, profile.svelte.ts) и ответ
  больше не всплывает. Игрок может ответить прямо из окна — ответ уходит в тот же тикет
  (feedback_send с ticketId).
- Rust feedback.rs: категория «баг» + параметр ticketId в feedback_send.
- Бэкенд v1 (dmin_panel.py): все сообщения от одного launcher-id (или аккаунта, если
  id нет) склеиваются в один открытый тикет (— Сообщение игрока —), пока админ не
  закроет его; FeedbackRequest.ticketId — ответ игрока из попапа. Тест
  	est_feedback_threads_same_launcher_ticket.
- Удалено мёртвое поле «Ely.by Client ID»: SettingsPage.svelte, settings.svelte.ts,
  config.rs (старые конфиги с лишним ключом читаются без ошибок — serde default).
- Проверки: svelte-check 0/0, cargo test 66/0, backend pytest 95/95.

### 2026-12-31 01:23 — промокоды: лаунчер переведён на серверную экономику

- Причина жалобы: коды создаются в админ-панели (БД `promo_codes`), а модалка
  «Промокод» в лаунчере проверяла их по старому `promocodes.yaml` → «Промокод не найден».
- `ProfilePage.svelte`: модалка промокода теперь зовёт `redeemServerPromo`
  (`POST /economy/promo` с идентичностью Ely.by или пиратского ника); экран успеха
  показывает награду — предмет (из серверного каталога косметики) или «+N FT coins»;
  подсказка обновлена (ссылка на promocodes.yaml убрана); задание «Активировать
  промокод» (`bumpTask("promo")`) засчитывается как раньше.
- `economy.svelte.ts`: `redeemServerPromo` возвращает результат активации
  (`itemKey` + новый баланс) вместо просто «успех/ошибка».
- Удалён мёртвый YAML-путь: `src/lib/utils/promo.ts`, `src-tauri/src/core/promo.rs`,
  `src-tauri/resources/promocodes.yaml`, регистрация `redeem_promo` в `lib.rs`,
  `openPromoCase`/`PromoOpenResult`/`PromoReward` в `profile.svelte.ts`.
  (`promo-cases.ts` оставлен: `findPromoItem`/`PromoItemKind` нужны мистерий-кейсам.)
- Проверка: `svelte-check` — 0 ошибок; `cargo test` — 66 passed / 0 failed
  (3 теста удалённого `promo.rs` убрались из 69 — ожидаемо).

### 2026-12-31 01:40 — повторная проверка бана после входа; диагностика жалоб

- `ban.svelte.ts`: добавлена `recheckBan()` — повторная регистрация установки на сервере.
- `AccountModal.svelte`: после успешного входа (офлайн и Ely.by) проверка доступа
  (`check_access`) выполняется заново: сервер сразу видит новый ник, а статус бана
  проверяется для новой идентичности (раньше — только при старте, до входа;
  забаненный Ely-аккаунт блокировался лишь после перезапуска).
- Диагностика двух жалоб (окно логина вместо аккаунта; пустая админ-панель): оба
  исправления входят в v0.13.0, а на машине пользователя стоит v0.12.0 — в ней нет
  ни карточки сессии с кнопками «Выйти»/«Сменить на пиратку», ни вызова
  `/api/launcher/economy/register` (поэтому таблица «Запуски лаунчера» пуста:
  живая проверка эндпоинта на сервере прошла, строка создавалась и удалялась).
  Решение: установить новый билд v0.13.0 (CI). Проверки: `svelte-check` — 0 ошибок.

### 2026-12-31 01:10 — окно аккаунта: выход/пиратка; реальный IP при регистрации (сервер)

- `AccountModal.svelte`: при уже выполненном входе через Ely.by окно больше не
  показывает форму логина — карточка «Текущий аккаунт» и кнопки «Выйти из аккаунта»
  (`ely_logout` + сброс авторизации, форма возвращается) и «Сменить на пиратку»
  (офлайн-профиль с тем же ником). Проверки: `svelte-check` — 0 ошибок.
- Сервер: Apache передаёт бэкенду `X-Forwarded-For` (три vhost с ProxyPass),
  `TRUSTED_PROXIES` дополнены docker-мостами `172.17.0.0/16`, `172.18.0.0/16`.
  Таблица `launchers` теперь хранит реальный IP игрока вместо `172.18.0.1`
  (проверено тестовой регистрацией, строка удалена).
- Причина «id и ник не видны в админ-панели»: установленная v0.12.0 не вызывает
  `POST /api/launcher/economy/register` (код регистрации появился после тега v0.12.0);
  v0.13.0 регистрирует установку (launcher-ID, ник, ПК, IP) при старте.

### 2026-12-31 00:06 — релиз v0.13.0

Версия поднята `0.12.0 → 0.13.0` в: `package.json`, `package-lock.json`,
`src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`,
`src/lib/stores/settings.svelte.ts` (FALLBACK_VERSION).
Коммит `release: v0.13.0`, тег `v0.13.0` → CI собирает установщики Windows/Linux/macOS.

Что вошло с v0.12.0:
- Админ-система (v2): бан-экран, скрытый кабинет (пароль + 2FA), серверная экономика.
- Магазин: пиксель-рамки и 20 значков с превью (FramePreview), значки перед ником.
- Форма поддержки в «Настройках»; окно бана по скриншоту; инфо о ПК при регистрации.

### 2026-12-31 00:06 — деплой исправлений безопасности + обвязка Apache (сервер)

На fenixcraft.ru задеплоена версия бэкенда с исправлениями аудита (коммит v1 `2cc1b85`):
журнал входов, хэш главного пароля, одноразовые ссылки сброса. Пароль
`admin_password.txt` переведён в PBKDF2-хэш (`deploy/hash_admin_password.py`,
бэкап в `.bak`); проверено: вход по хэшу + 2FA — 200, неверный пароль — 401,
журнал пишет события. Apache: редирект HTTP→HTTPS (301) для fenixcraft.ru,
HSTS (max-age=31536000, includeSubDomains) на 443/8443, `Options -Indexes`
(листинг каталогов — 403), удалён `index.nginx-debian.html`;
`theme_editor_password.txt` и бэкап-архив — права 600. API по IP-домену
(94.156.237.182) оставлен как есть — резервный путь лаунчера.

### 2026-12-30 20:27 — аудит безопасности: хэш главного пароля, журнал входов, сброс по ссылке

Полная проверка по чеклисту (сайт, админ-панель, лаунчер). Изменения в бэкенде v1
(`X:\LLM\Разработка\launcher\backend`), тесты: 94 passed (+4 новых).

- `store.py`: таблицы `admin_reset_tokens` (одноразовые ссылки сброса, токен хэшем,
  TTL 30 мин) и `security_events` (журнал безопасности, хранятся последние 5000 записей).
- `admin_panel.py`:
  - главный пароль может храниться в `ADMIN_PASSWORD_FILE` как PBKDF2-хэш
    (`_master_matches`, `_write_password_file`); старый открытый текст поддержан обратно;
  - `POST /panel/master-password` — смена главного пароля (старые сессии гасятся);
  - `POST /panel/admins/{id}/reset-link` (только master) + публичный
    `POST /panel/reset-password` с лимитом 10/5 мин — одноразовая ссылка сброса пароля
    доп. админа;
  - журнал: `_log_security()` пишется при неудачных входах (пароль/логин/2FA), срабатывании
    лимита, выдаче и использовании ссылок сброса, смене главного пароля, успешных входах;
    `GET /panel/security-events` для вкладки «🛡 Журнал»;
  - входов в админ-панель: логирование `login_ok`.
- `admin_ui/index.html`: вкладка «🛡 Журнал», кнопка «🔗 Ссылка» у учёток (выдача
  одноразовой ссылки + копирование), форма смены главного пароля, экран сброса пароля
  по ссылке `?reset=<token>` (отдельная карточка, валидация, возврат ко входу).
- `deploy/hash_admin_password.py` — скрипт миграции файла пароля plaintext → pbkdf2
  (бэкап в `.bak`, права 600). На сервере запускать после деплоя этой версии.

Итоги аудита (что уже было хорошо): серверные сессии (хэш токена, TTL 12ч), 2FA TOTP,
PBKDF2 для доп. админов, rate-limiter'ы (вход 8/5мин, публичные 240/мин, запись 120/мин,
обращения 10/мин, сброс 10/5мин), CSP + заголовки безопасности, trusted proxies для
X-Forwarded-For, цены и списание монет только на сервере (BEGIN IMMEDIATE), PNG-сигнатура
и 512 КБ на косметику, LimitRequestBody 2 МБ на Apache, БД не отдаётся по HTTP (404),
git-история чистая (PAT/паролей нет), pip-audit 0 / npm audit 0, все пакеты используются.

Открытые пункты (нужны действия на сервере/решения пользователя): ротация GitHub PAT из
`.env`, HSTS + редирект HTTP→HTTPS, `chmod 600 theme_editor_password.txt`,
`Options Indexes` и дефолтная страница nginx на сайте, миграция пароля в хэш.
(Выполнено 2026-12-31: всё, кроме ротации PAT — см. запись выше.)

### 2026-12-30 10:20 — бэкап-система: еженедельный архив в /opt + автоустановка на новом сервере

- **`backend/deploy/backup.sh`:** бэкап бэкенда + админ-панели (`/opt/fenixcraft/backend`,
  включая data/admin.db, пароли, 2FA-ключ, каталог косметики, моды storage/, сборки
  updates/, .env), сайта (`/var/www/html`), конфиги Apache (три винта) и сертификаты
  Let's Encrypt. Вручную → архив с датой; `--weekly` → `/opt/fenixcraft-backup-weekly.tar.gz`
  (старый затирается). Первый архив: 1.2G, 1032 файла.
- **Cron:** воскресенье 04:17, `/opt/fenixcraft/backend/deploy/backup.sh --weekly`,
  лог `/var/log/fenixcraft-backup.log` (запись идемпотентная).
- **`backend/deploy/install-fenixcraft.sh`:** развёртывание на новом сервере одной
  командой — распаковка архива, установка зависимостей (apache2 + модули, docker.io,
  docker-compose-v2, certbot), перевод Apache с старых IP на все интерфейсы,
  выпуск сертификата при отсутствии, сборка и запуск контейнера, health-проверки.
  Коммит v1 `54d0f94`.

### 2026-12-30 10:12 — деплой бэкенда на fenixcraft.ru (бан-лист, темы, каталог косметики)

- По команде пользователя: scp кода бэкенда (`*.py`, `admin_ui/index.html`,
  Dockerfile, compose-файлы) в `/opt/fenixcraft/backend` + `docker compose up -d --build`.
- Доправлен каталог: `data/cosmetics.json` и PNG-картинки `data/cosmetics/` (50
  предметов) — раньше на сервере каталог был пуст.
- Проверка на живом сервере: `/health` ok; в отдаваемой панели 3 упоминания
  «Бан-лист»; `/panel/bans` без токена 401, с токеном (вход с 2FA-кодом из
  `data/totp.key`) — `{"players":[],"launchers":[]}`; `/economy/cosmetics`
  отдаёт предметы с imageUrl на fenixcraft.ru.

### 2026-12-30 10:03 — форма поддержки в «Настройках» + бан-система (окно бана, бан-лист, инфо о ПК)

- **Поддержка (`src/lib/components/SupportCard.svelte`, `pages/SettingsPage.svelte`):**
  на странице «Настройки» блок «Поддержка» заменён формой как в панели v1, но в
  нашей палитре: табы «Написать» / «Мои сообщения», чипы «Вопрос / Предложение /
  Ошибка», поле сообщения, поле связи, чекбокс «приложить журнал» (журнал
  очищается от личных данных в `core::feedback`), подпись с ником аккаунта,
  кнопка «Отправить»; QR-контактов переехал в кнопку «QR контактов». Ответы
  администрации показываются во вкладке «Мои сообщения» блоком «Администрация: …».
- **Rust (`src-tauri/src/core/feedback.rs`, `economy.rs`, `lib.rs`):** только
  `feedback_send` / `feedback_mine` + команды журнала; launcher-id установки
  уходит в теле обращения, ник — заголовками личности; `economy::call` открыт
  как `pub(crate)`.
- **Бан-система (бэкенд v1 `store.py`, `admin_panel.py`, `admin_ui/index.html`):**
  новая таблица `launchers` (launcher-id + ник + IP + описание ПК + версия +
  бан-поля); `register` пишет установку и учитывает бан установки; бан игрока
  зеркалится на все его установки; `POST /panel/launchers/ban` — бан/разбан по
  launcher-id и/или нику (гасит и аккаунт); `GET /panel/bans` — бан-лист.
  В админке новая вкладка «🚫 Бан-лист»: форма бана по id/нику со сроком,
  таблицы забаненных игроков и установок с кнопками «Разбанить».
- **Лаунчер v2 (`src-tauri/src/core/ban.rs`, `src/lib/components/BanModal.svelte`):**
  при регистрации на сервер уходит краткая информация о ПК (ОС, разрядность,
  имя компьютера, потоки CPU); окно бана переделано под скриншот: затемнение,
  «Вас забанили!», «До разбана: …» / «навсегда», причина, QR «Отсканируй для
  связи с разработчиком», ссылка t.me и единственная кнопка «Закрыть» (выход
  из приложения; при следующем запуске проверка бана повторяется).
- **Тесты:** бэкенд 90 passed (новые: запись ПК установки, бан по id, бан по
  нику на все установки, бан-лист + разбан); svelte-check 0/0, cargo check ок.

### 2026-12-30 09:23 — админка: выдача монет, категории косметики, окно «Темы» (бэкенд)

- **Монеты (`backend/admin_panel.py`, `admin_ui/index.html`):** на вкладке «Монеты»
  форма ручной выдачи/снятия: цель — ник или launcher id (подсказки из
  `/panel/players`), сумма, причина; новый `POST /panel/coins/grant`
  (транзакция kind `admin`, actor `admin`, баланс не уходит ниже нуля).
- **Косметика:** категория «значки» (`kind: icon`) в `COSMETIC_KINDS` и форме;
  на вкладке — чипы-фильтры «Все / Аватарки / Фоны / Рамки / Значки» со
  счётчиками; при создании категория подставляется из активного фильтра.
- **Сид каталога (`backend/seed_cosmetics.py`, новый):** 50 предметов из
  каталога v2 (10 аватарок, 10 рамок, 20 значков, 10 фонов) — webp
  конвертированы в PNG (лимит 512 КБ; для пиксель-арта — палитра 256 цветов),
  легли в `data/cosmetics/` + `data/cosmetics.json`; существующие id не затираются.
- **Темы (`/panel/themes*`):** новая вкладка «🎨 Темы» — тестовое окно: список
  тем, загрузка из .json-файла или ручной сбор (id/название/база + JSON-поля),
  удаление; эндпоинты переиспользуют хранилище `theme_editor` под авторизацией
  админки. Темы — только оформление, на функционал лаунчера не влияют.
- **Тесты:** 86 passed (добавлены: ручная выдача монет, категория icon,
  окно тем). В рабочем дереве также остаётся готовый, но не задеплоенный
  support-бэкенд (`launcher_id` в feedback) — он же уехал в этот коммит.
- Локальный коммит в `X:\LLM\Разработка\launcher`, без пуша; деплой — по команде.

### 2026-12-30 05:20 — магазин: пользовательские рамки и значки с превью (v2)

- **Рамки аватара:** каталог `FRAMES` переписан под пиксель-рамки из
  `assets/ramka` (скопированы в `static/img/frames/1..10.webp`, 1024×1024
  RGBA с прозрачным отверстием). `frame-basic` («Аквамарин», бесплатный, id сохранён
  для старых сейвов) + 9 платных по 1500 FT. Старые градиентные рамки
  (Феникс/Бездна/…) заменены.
- **Значки профиля:** `assets/ikon/1.webp` и `2.webp` оказались спрайт-листами
  5×2 — скриптом вырезано 20 отдельных значков `static/img/icons/b11..b210.webp`
  (меч, кирка, сердце, корона, зелье, молния, крыло и т.д., по 1000 FT).
  В сторе: kind `"badge"`, `ownedBadges`/`equippedBadges` (максимум 3,
  `toggleBadge`), персист в localStorage с валидацией id.
- **Новый компонент `FramePreview.svelte`:** рисует аватар внутри пиксель-рамки
  (картинка-оверлей + аватар по центру, ~60% размера), с градиентным кольцом
  как фолбэком. Используется в шапке, превью профиля, сетках и модалке.
- **UI:** секция «Значки» на вкладке «Оформление» (сетка + счётчик «Надето
  N из 3»), значки в магазине (секция между рамками и аватарками) и в карточке
  товара; надетые значки показываются **перед ником** в шапке и в превью;
  в списке оформления добавлена строка «Значки».
- Проверено: svelte-check 0/0, `npm run build` ок. Локальный коммит, без пуша.

### 2026-12-30 04:10 — анти-флуд: счётчик секунд + подсказка про логин (бэкенд)

- Пользователь ввёл свой ник «BloodRayT» в поле логина и получил
  «Неверный логин или пароль», затем упёрся в лимит 8 попыток/5 мин (429).
- **429 теперь говорит, когда можно снова:** «Повторите через N с»
  (`_allow_login` возвращает остаток окна; все 4 точки входа — login,
  2fa/enroll/confirm/disable).
- **Подсказка на экране входа:** при вводе логина появляется строка
  «Вход как доп. администратор «X». Главный админ — оставь поле пустым…».
- Проверено: главный пароль (без логина) → 200, subject=master; подсказка
  показывается/скрывается. Тесты 81/81. Задеплоено, контейнер пересобран
  (заодно сброшен лимитер в памяти — блокировка пользователя снята).

### 2026-12-30 03:40 — QR-код 2FA + учётки доп. администраторов (бэкенд)

- **Проблема:** в модалке 2FA панели был только секрет и otpauth-ссылка,
  хотя текст обещал QR — сканировать было нечего.
- **Решение:** бэкенд генерирует QR сам (`qrcode==8.3.1`, SVG без PIL):
  новый `POST /api/launcher/panel/2fa/qrcode` (секрет → SVG). Панель рисует
  картинку как data:-URI (CSP панели это разрешает). Проверено в браузере:
  QR виден в шаге 2 модалки «2FA → Начать настройку».
- **Учётки админов:** новый раздел «Админы» (только для главного пароля):
  создать/сменить пароль/выключить/включить/удалить доп. администратора.
  Вход в панели теперь умеет логин+пароль (`LoginRequest.login`), пароли
  доп. админов — PBKDF2 в таблице `admin_users`.
- **Сессии переведены на серверные** (таблица `admin_sessions`, токен —
  случайный, хранится хэшем): смена пароля, выключение или удаление учётки
  гасит её сессии; кнопка «Выйти» убивает сессию на сервере (`/panel/logout`,
  `/panel/me`). Старые HMAC-токены перестали работать — нужен один повторный вход.
- **Тесты:** 81/81 (добавлены: QR-эндпоинт, CRUD учёток + гашение сессий,
  валидация логина/пароля). Деплой: scp + `docker compose up -d --build`,
  панель 200 по IP и домену, проверено скриншотами (QR + вкладка «Админы»).
- Лаунчер v2 совместим без изменений (токен непрозрачный, срок — из `expiresAt`).

### 2026-12-30 02:05 — деплой админ-системы на сервер + презентация

- **Бэкенд развёрнут** (94.156.237.182, `/opt/fenixcraft`): скопированы
  `admin_panel.py`, `store.py`, `ely_auth.py`, `totp.py`, `app.py`,
  `requirements.txt`, `docker-compose.yml`, `.env.example`, `admin_ui/`,
  тесты; `docker compose up -d --force-recreate` — контейнер healthy.
- **Пароль администратора** сгенерирован в `/opt/fenixcraft/backend/admin_password.txt`
  (chmod 600; вместо ошибочной пустой папки). Выдан пользователю в отчёте.
- **Apache**: новый vhost `fenixcraft-ip.conf` — панель по IP
  `http://94.156.237.182/api/launcher/panel/ui` (200 OK); на доменных vhostах
  (443/8443) `LimitRequestBody` поднят 16 КБ → 2 МБ (загрузка PNG косметики).
- **Smoke-тесты**: health OK; вход с верным паролем → токен; неверный → 401;
  `/panel/stats`, `/panel/cases`, `/panel/2fa/status`, `/panel/cosmetics` — OK.
- **Коммиты (без пуша)**: launcher_v2 — «Админ-система: бан-экран, скрытый
  кабинет, серверная экономика»; launcher (v1) — «Бэкенд: админ-система».
- **Презентация**: `docs/admin-system-presentation.html` (7 слайдов, стрелки/клик).
- 2FA на сервере выключена — пользователь включит сам утром (QR в веб-панели).

### 2026-12-30 01:56 — лаунчер v2: скрытый админ-кабинет + серверная экономика (фронтенд)

Фронтенд и Rust-команды для админ-системы (в continuation записи 01:44):

- **Rust `core/economy.rs`** — команды игрока: `economy_me`, `economy_daily`,
  `economy_redeem`, `economy_cases`, `economy_open_case`, `economy_cosmetics`,
  `economy_buy`. Идентичность как в `ban.rs`: JWT Ely.by или `X-Offline-Nick`.
  Сервер недоступен → `{"available": false, "error": …}` (UI не блокируется).
  `cargo test --lib`: 69 passed, 0 warnings. Команды зарегистрированы в `lib.rs`.
- **Rust `core/ban.rs`** — `load_or_create_launcher_id` / `offline_nick_for`
  стали `pub(crate)` (переиспользуются экономикой).
- **Стор `stores/admin.svelte.ts`** — сессия кабинета: вход пароль (+код 2FA при 403),
  токен в localStorage до истечения, `panelRequest()` через Rust-прокси `panel_request`
  (Bearer), авто-сброс сессии на 401.
- **Стор `stores/economy.svelte.ts`** — состояние серверной экономики: баланс,
  ежедневка, инвентарь, объявления, кейсы, каталог косметики; действия
  (daily/promo/open/buy) с обработкой ошибок. Локальный магазин НЕ тронут —
  серверная экономика подключается к UI позже.
- **`AdminCabinet.svelte`** — оверлей (z-90): экран входа (пароль + 2FA),
  вкладки Обзор / Игроки / Монеты / Промокоды / Кейсы / Косметика / Новости /
  Обращения; карточка игрока (баланс, подарок, бан/разбан, роли, инвентарь,
  транзакции); CRUD промокодов, новостей, объявлений, ответы на обращения;
  панель 2FA. Полный CRUD кейсов/косметики — в веб-панели.
- **Скрытый вход**: 7 кликов по номеру версии в `StatusBar` (за 3 c) →
  `nav.adminOpen = true` (поле добавлено в `nav.svelte.ts`).
- **`+page.svelte`** — рендер `<AdminCabinet />` при `nav.adminOpen`.
- Проверка: `npm run check` — 0 ошибок; `npm run build` — успешно.

### 2026-12-30 01:44 — бэкенд: админ-система FenixCraft (2FA, кейсы, косметика, экономика)

Расширение FastAPI-бэкенда v1 (`X:\LLM\Разработка\launcher\backend`, НЕ закоммичено):

- **`totp.py`** — свой TOTP (RFC 6238, HMAC-SHA1, 6 цифр, шаг 30 c, окно ±1 шаг),
  без внешних зависимостей; base32-секрет в `data/totp.key` (файл есть = 2FA включена),
  `otpauth://`-ссылка для Google Authenticator/Authy/Яндекс.Ключа.
- **`admin_panel.py`** — 2FA во вход: `/panel/login` требует код, когда секрет настроен
  (403 без кода, 401 при неверном); `/panel/2fa/enroll|confirm|disable|status`
  (enroll выдаёт секрет, confirm сохраняет только после верного кода, disable — пароль+код).
- **Кейсы**: `GET/POST /panel/cases` — CRUD поверх `data/cases.json` с валидацией
  (id, title, cost, prizes с весами; монеты > 0, itemKey обязателен); игрок видит
  изменения через `/economy/cases` сразу.
- **Косметика**: `/panel/cosmetics` GET/POST + DELETE — метаданные в `data/cosmetics.json`,
  PNG (base64, проверка сигнатуры `\x89PNG`, ≤512 КБ) в `data/cosmetics/`; itemKey =
  `kind:id`. Игровые: `GET /economy/cosmetics` (каталог + owned + баланс),
  `POST /economy/buy` (списание монет → inventory, 409 повтор, 403 бан, BEGIN IMMEDIATE).
- **`app.py`** — статик-маунт `/api/launcher/cosmetics` (PNG из data/), раздача
  веб-панели `GET /api/launcher/panel/ui` (`admin_ui/index.html`, FileResponse, no-cache).
- **Тесты**: `tests/test_admin_panel.py` расширен (TOTP roundtrip/окно/мусор, полный
  2FA-flow enroll→confirm→login→disable, сохранение/замена кейсов + невалидные,
  CRUD косметики + покупка/бан/удаление, защита токеном). **pytest: 77 passed.**

### 2026-12-30 01:40 — лаунчер v2: система банов (Rust + UI)

- **`src-tauri/src/core/ban.rs`** — `check_access` (POST `/economy/register`: launcher-ID
  UUID v4 в `launcher_identity.json`, ely JWT или `X-Offline-Nick`; fail-open — бан только
  при точном 200+banned=true), `exit_launcher` (закрывает всё приложение), юнит-тесты.
  Зарегистрирован в `core/mod.rs` и `invoke_handler` (`lib.rs`).
- **Фронтенд**: `stores/ban.svelte.ts` (стор checkBan/banExpiryText), `BanModal.svelte`
  (экран «Доступ к лаунчеру закрыт»: причина/срок, QR «Связаться с разработчиком»,
  закрытие окна = выход), рендер в `+page.svelte` (checkBan в onMount до firstAuthOpen),
  guard в `startLaunch` (`launch.svelte.ts`) — забаненный не может запустить игру.

### 2026-12-30 01:15 — исследование Texel (валюта/админка) + план админ-панели FenixCraft

Прочитан `X:\LLM\Разработка\TEXEL_FUNCTIONS.md` и декомпилированные модули Texel
(`%TEMP%\opencode\texel-re\decompiled2`: `app.py`, `packs.py`, `roles.py`), UI —
`C:\Games\Texel\_internal\ui\app.js`. Выводы:

- **Валюта Texel хранится только на сервере `playtexel.top`** (монеты `coins`,
  ежедневка `daily`, кейсы `cases`, победы `wins`): клиент получает баланс через
  `GET /api/coins`, ежедневный бонус — `POST /api/coins/daily`, покупки/кейсы —
  `POST /api/shop/buy`, `POST /api/cases/buy|open` (выдачу выигрыша делает сервер).
  Лаунчер лишь кэширует баланс в состоянии (`self.coins`) — подделки на клиенте
  не существует как таковой: списание и начисление проверяет сервер по Bearer-токену.
- **Админка Texel — не отдельный сайт, а встроенная вкладка «Админка» в самом
  лаунчере** (`app.js`: объект `adm` с вкладками players/roles/news/notices).
  Вкладка видна только если сервер в `GET /api/me` вернул `developer: true`
  (проверяется в `check_feedback()`). Все действия — RPC к `/api/admin/*`
  (online, roles, news, notices, join) с токеном разработчика; **вся авторизация
  и данные — на стороне playtexel.top**, клиент их не хранит.
- У FenixCraft аналог уже заложен: `src-tauri/src/core/admin.rs` ходит в
  `/api/launcher/admin/*` (онлайн, объявления, роли, новости), но на бекенде
  эти эндпоинты ещё не развёрнуты (404). Живые сейчас: `/news`, `/skins/catalog`,
  `/updates`, `/twitch`, админ-вход редактора тем (`/api/launcher/admin/login`).

Задействий в код лаунчера не внесено — подготовлен план админ-панели (см. ответ
ассистента пользователю). CI v0.12.0 (run 52623756111) — в очереди GitHub Actions.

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