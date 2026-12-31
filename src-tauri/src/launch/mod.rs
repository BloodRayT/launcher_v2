//! Запуск игры: проверка Java, установка версии и загрузчика, синхронизация
//! сборки, сборка classpath/аргументов JVM, spawn процесса Java и стриминг
//! stdout/stderr в UI через события Tauri.

pub mod process;
pub mod progress;

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use tauri::{AppHandle, Manager, State};

use self::process::{AuthInfo, LaunchOptions, LaunchState};
use self::progress::{emit, LaunchStatus};
use crate::core::config::load_config_inner;
use crate::core::instances;
use crate::core::profiles;
use crate::core::progress::Reporter;
use crate::core::versions;
use crate::net::download::is_cancelled_error;

/// Получить путь к `java.exe` по аккаунту или настройке.
pub async fn ensure_java_for_launch(
    app: &AppHandle,
    mc: &str,
    config: &crate::core::config::LauncherConfig,
    download: &Arc<crate::net::download::DownloadState>,
    rep: &Reporter,
) -> Result<PathBuf, String> {
    let game_dir = PathBuf::from(&config.game_dir);
    crate::java::manager::ensure_java_inner(app, mc, config, download, rep, &game_dir).await
}

/// Аккаунт для запуска игры из конфигурации: офлайн, лицензия Microsoft или сессия Ely.by.
/// Пиратка и Ely.by идут с `--userType mojang` (как в v1): серверный MixAuth пускает
/// офлайн-профиль по паролю `/register` / `/login`, а подтверждённый Ely.by — без пароля.
async fn resolve_auth(app: &AppHandle, config: &crate::core::config::LauncherConfig) -> Result<AuthInfo, String> {
    let nick_override = config.game_nick.trim();
    if config.account_mode == "offline" {
        let nick = if !nick_override.is_empty() {
            nick_override.to_string()
        } else {
            config.offline_nick.trim().to_string()
        };
        if nick.is_empty() {
            return Err("Не указан ник для офлайн-режима".into());
        }
        if !crate::auth::offline::valid_nick(&nick) {
            return Err("Ник: 3–16 символов — латиница, цифры и _".into());
        }
        return Ok(AuthInfo {
            uuid: process::offline_uuid(&nick),
            username: nick,
            access_token: crate::auth::offline::OFFLINE_ACCESS_TOKEN.into(),
            user_type: crate::auth::offline::USER_TYPE.into(),
            xuid: "0".into(),
            ely_agent: false,
        });
    }
    if config.account_mode == "microsoft" {
        return resolve_microsoft(app, config, nick_override).await;
    }
    // Ely.by: токен обновляем перед запуском (как в v1). Без связи с Ely.by игра
    // запускается под сохранённым ником без проверки аккаунта (без authlib-injector).
    let session = crate::auth::ely::get_ely_session(app.clone())
        .ok_or_else(|| "Сессия Ely.by не найдена — войдите в аккаунт".to_string())?;
    let saved_username = if nick_override.is_empty() {
        session.username.clone()
    } else {
        nick_override.to_string()
    };
    match crate::auth::ely::ely_refresh(app.clone()).await {
        Ok(fresh) => Ok(AuthInfo {
            username: if nick_override.is_empty() {
                fresh.username
            } else {
                nick_override.to_string()
            },
            uuid: fresh.uuid,
            access_token: fresh.access_token,
            user_type: "mojang".into(),
            xuid: "0".into(),
            ely_agent: true,
        }),
        Err(err) if err.kind == "network" => {
            emit(
                app,
                LaunchStatus::Preparing,
                78,
                "Нет связи с Ely.by — запуск без проверки аккаунта.",
            );
            Ok(AuthInfo {
                username: saved_username,
                uuid: session.uuid,
                access_token: crate::auth::offline::OFFLINE_ACCESS_TOKEN.into(),
                user_type: "mojang".into(),
                xuid: "0".into(),
                ely_agent: false,
            })
        }
        Err(err) => Err(err.message),
    }
}

/// Лицензионная сессия Microsoft. Без сети игра запускается под тем же именем,
/// но серверы с проверкой лицензии такого игрока не пустят.
async fn resolve_microsoft(
    app: &AppHandle,
    config: &crate::core::config::LauncherConfig,
    nick_override: &str,
) -> Result<AuthInfo, String> {
    let saved_nick = config.ms_username.trim();
    if nick_override.is_empty() && saved_nick.is_empty() {
        return Err("Не указан ник аккаунта Microsoft — войдите заново".into());
    }
    let display_nick = || {
        if nick_override.is_empty() {
            saved_nick.to_string()
        } else {
            nick_override.to_string()
        }
    };
    match crate::auth::microsoft::login_session(app, config).await {
        Ok(account) => Ok(AuthInfo {
            username: if nick_override.is_empty() {
                account.username
            } else {
                nick_override.to_string()
            },
            uuid: account.uuid,
            access_token: account.access_token,
            user_type: "msa".into(),
            xuid: account.xuid,
            ely_agent: false,
        }),
        Err(err) if err.starts_with(crate::auth::microsoft::NET_ERROR) => {
            if config.ms_uuid.trim().is_empty() {
                return Err(err);
            }
            emit(
                app,
                LaunchStatus::Preparing,
                78,
                "Нет связи с Microsoft — запуск без проверки лицензии.",
            );
            Ok(AuthInfo {
                username: display_nick(),
                uuid: config.ms_uuid.clone(),
                access_token: "0".into(),
                user_type: "mojang".into(),
                xuid: "0".into(),
                ely_agent: false,
            })
        }
        Err(err) => Err(err),
    }
}

/// Запуск выбранного профиля сборки.
#[tauri::command]
pub async fn launch_profile(
    app: AppHandle,
    state: State<'_, Arc<LaunchState>>,
    download: State<'_, Arc<crate::net::download::DownloadState>>,
    profile_id: String,
    account_id: String,
    // Адрес быстрого входа на сервер (сервер выбранной сборки); None — одиночная игра.
    server: Option<String>,
) -> Result<(), String> {
    let profile_id = profile_id.trim().to_string();
    let account_id = account_id.trim().to_string();
    let server = server
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let fail = |message: String| -> Result<(), String> {
        emit(&app, LaunchStatus::Error, 0, &message);
        Err(message)
    };
    if profile_id.is_empty() || account_id.is_empty() {
        return fail("Не выбран профиль сборки или аккаунт".into());
    }
    if state.is_running() {
        return fail("Игра уже запущена".into());
    }
    download.reset();
    let rep = Reporter::new(app.clone());

    let config = load_config_inner(&app);
    let game_dir = PathBuf::from(&config.game_dir);
    if let Err(err) = std::fs::create_dir_all(&game_dir) {
        return fail(format!("Не удалось создать папку игры: {err}"));
    }

    // Профиль: официальная сборка или локальный профиль.
    let mut profile = profiles::get_profile(&app, &profile_id).unwrap_or_else(|| {
        // Совместимость: если профиля нет в profiles.json, создаём из имени.
        profiles::PackProfile {
            id: profile_id.clone(),
            name: profile_id.clone(),
            mc: mc_version_from_profile(&profile_id).unwrap_or_default(),
            loader: "vanilla".into(),
            source: "local".into(),
            ..Default::default()
        }
    });
    if profile.mc.trim().is_empty() {
        profile.mc = mc_version_from_profile(&profile_id).unwrap_or_default();
    }
    if profile.mc.is_empty() {
        return fail("Не удалось определить версию Minecraft для сборки".into());
    }
    let mc = profile.mc.clone();
    let loader = profile.loader.clone();

    emit(&app, LaunchStatus::Preparing, 5, format!("Проверка Java для Minecraft {mc}…"));
    let java = match ensure_java_for_launch(&app, &mc, &config, download.inner(), &rep).await {
        Ok(path) => path,
        Err(err) => {
            if is_cancelled_error(&err) {
                return fail("Запуск отменён".into());
            }
            return fail(format!("Java не найдена: {err}"));
        }
    };
    emit(
        &app,
        LaunchStatus::Preparing,
        12,
        format!("Java: {}", java.display()),
    );

    // Версия Minecraft: ванильный клиент, библиотеки, ассеты и загрузчик.
    // ensure_vanilla идемпотентна: файлы с верной суммой пропускаются, недостающие
    // докачиваются — запуск сам восстанавливает прерванную установку (как в v1).
    if let Err(err) = versions::ensure_vanilla(&game_dir, &mc, &rep, download.inner()).await {
        if is_cancelled_error(&err) {
            return fail("Запуск отменён".into());
        }
        return fail(format!("Не удалось установить Minecraft {mc}: {err}"));
    }
    let version_ready = !profile.resolved_version.is_empty()
        && versions::resolve_version(&game_dir, &profile.resolved_version).is_ok();
    let resolved_id = if version_ready {
        profile.resolved_version.clone()
    } else {
        // Проверяем Java уже по фактической версии (например, 26.x → 25).
        let java = match ensure_java_for_launch(&app, &mc, &config, download.inner(), &rep).await {
            Ok(path) => path,
            Err(err) => return fail(format!("Java не найдена: {err}")),
        };
        let id = if loader == "vanilla" || loader.is_empty() {
            mc.clone()
        } else {
            match crate::core::loaders::ensure_loader(
                &game_dir,
                &mc,
                &loader,
                &profile.loader_version,
                &java,
                download.inner(),
                &rep,
            )
            .await
            {
                Ok(id) => id,
                Err(err) => {
                    if is_cancelled_error(&err) {
                        return fail("Запуск отменён".into());
                    }
                    return fail(format!("Не удалось установить загрузчик: {err}"));
                }
            }
        };
        profile.resolved_version = id.clone();
        let mut all = profiles::load_profiles(&app);
        if let Some(slot) = all.iter_mut().find(|p| p.id == profile.id) {
            slot.resolved_version = id.clone();
            let _ = profiles::save_profiles(&app, &all);
        }
        id
    };
    let resolved = match versions::resolve_version(&game_dir, &resolved_id) {
        Ok(value) => value,
        Err(err) => return fail(format!("Версия {resolved_id} не готова: {err}")),
    };

    // Синхронизация файлов официальной сборки (моды, конфиги, ресурс-паки).
    if profile.source == "official" {
        emit(&app, LaunchStatus::Preparing, 62, "Синхронизация файлов сборки…");
        match crate::core::sync::sync_profile(app.clone(), profile_id.clone()).await {
            Ok(report) => match report.outcome {
                "noProfile" => {}
                "unavailable" => {
                    emit(
                        &app,
                        LaunchStatus::Preparing,
                        66,
                        "Сервер сборок недоступен — запускаем с локальными файлами.",
                    );
                }
                _ => {
                    emit(
                        &app,
                        LaunchStatus::Downloading,
                        72,
                        format!(
                            "Синхронизация: скачано {}, пропущено {}, удалено модов {}.",
                            report.downloaded, report.skipped, report.removed_mods
                        ),
                    );
                }
            },
            Err(err) => {
                return fail(format!("Синхронизация сборки не удалась: {err}"));
            }
        }
    }

    let auth = match resolve_auth(&app, &config).await {
        Ok(auth) => auth,
        Err(err) => return fail(err),
    };

    // authlib-injector: для подтверждённой сессии Ely.by — `-javaagent:…=ely.by`
    // (как в v1: вход и скины идут через Ely.by, и серверный MixAuth пускает без
    // пароля); иначе, если настроен сервер скинов, — он.
    let mut extra_jvm_args = Vec::new();
    if auth.ely_agent {
        emit(&app, LaunchStatus::Preparing, 80, "Подготовка authlib-injector для Ely.by…");
        match crate::core::config::app_data_dir(&app) {
            Ok(dir) => match crate::core::gameskins::ensure_jar(&dir, download.inner()).await {
                Ok(jar) => extra_jvm_args.push(crate::core::gameskins::ely_javaagent_arg(&jar)),
                Err(err) => {
                    if is_cancelled_error(&err) {
                        return fail("Запуск отменён".into());
                    }
                    emit(
                        &app,
                        LaunchStatus::Preparing,
                        82,
                        format!(
                            "authlib-injector недоступен ({err}) — вход на сервер может потребовать пароль."
                        ),
                    );
                }
            },
            Err(err) => emit(
                &app,
                LaunchStatus::Preparing,
                82,
                format!("Папка данных лаунчера недоступна ({err}) — authlib-injector не подключён."),
            ),
        }
    } else if !config.authlib_url.trim().is_empty() {
        emit(&app, LaunchStatus::Preparing, 80, "Подготовка authlib-injector…");
        match crate::core::gameskins::jvm_args(&app, &config.authlib_url, download.inner()).await {
            Ok(args) => extra_jvm_args = args,
            Err(err) => {
                if is_cancelled_error(&err) {
                    return fail("Запуск отменён".into());
                }
                emit(
                    &app,
                    LaunchStatus::Preparing,
                    82,
                    format!("authlib-injector недоступен ({err}) — запуск без скинов."),
                );
            }
        }
    }
    // Патчи CustomSkinLoader не должны ронять запуск на новых версиях игры.
    extra_jvm_args.push(crate::core::skinloader::IGNORE_PATCH_FAILURE_FLAG.to_string());
    if download.is_cancelled() {
        return fail("Запуск отменён".into());
    }

    let instance_dir = match instances::prepare_instance(&game_dir, &profile_id) {
        Ok(dir) => dir,
        Err(err) => return fail(err),
    };

    // Настройки игры по умолчанию и Iris (как в v1): русский язык, диктор выключен,
    // все ресурспаки из папки сборки, шейдеры включены с первым шейдерпаком.
    if let Err(err) = ensure_default_game_options(&instance_dir) {
        emit(
            &app,
            LaunchStatus::Preparing,
            78,
            format!("Настройки игры по умолчанию не записаны ({err}) — шейдеры включите вручную."),
        );
    }

    // Скины и плащи в игре: CustomSkinLoader. Манифесты сборок моды не раздаёт,
    // поэтому мод ставит лаунчер сам; при неудаче игра запустится без скинов лаунчера.
    if let Err(err) = crate::core::skinloader::ensure_skin_mod(
        &instance_dir.join("mods"),
        &mc,
        &loader,
        download.inner(),
    )
    .await
    {
        emit(
            &app,
            LaunchStatus::Preparing,
            76,
            format!("CustomSkinLoader не установлен ({err}) — в игре будут обычные скины."),
        );
    }
    if let Err(err) =
        crate::core::skinloader::write_loader_config(&instance_dir, &crate::net::api::backend_base())
    {
        emit(
            &app,
            LaunchStatus::Preparing,
            76,
            format!("Конфиг скинов не записан: {err}"),
        );
    }

    let memory_mb = if profile.memory_mb > 0 {
        profile.memory_mb
    } else {
        config.memory_mb
    };
    let opts = LaunchOptions {
        java_exe: java.clone(),
        game_dir: game_dir.clone(),
        instance_dir,
        version_id: resolved_id,
        root_id: resolved.root_id.clone(),
        resolved,
        auth,
        memory_mb,
        jvm_args: config.jvm_args.clone(),
        extra_jvm_args,
        width: config.window_width,
        height: config.window_height,
        fullscreen: config.fullscreen,
        server,
        loader,
    };

    emit(&app, LaunchStatus::Launching, 94, format!("Запуск {}…", profile.name));
    if let Err(err) = process::spawn(&app, &opts, state.inner().clone()).await {
        return fail(err);
    }
    emit(&app, LaunchStatus::Running, 100, "Игра запущена");

    // Свернуть лаунчер при запуске игры (настройка).
    if config.minimize_on_launch {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.minimize();
        }
    }
    let _ = account_id;
    Ok(())
}

/// Отменить запуск/загрузку или остановить запущенную игру.
#[tauri::command]
pub async fn cancel_launch(
    app: AppHandle,
    state: State<'_, Arc<LaunchState>>,
    download: State<'_, Arc<crate::net::download::DownloadState>>,
) -> Result<(), String> {
    download.cancel();
    let stopped = process::stop(state.inner()).await?;
    if stopped {
        use tauri::Emitter;
        let _ = app.emit(
            process::EVENT_GAME_EXITED,
            process::GameExited {
                code: None,
                success: false,
            },
        );
        emit(&app, LaunchStatus::Preparing, 0, "Игра остановлена");
    }
    Ok(())
}

/// Идёт ли сейчас игра (для индикатора в UI).
#[tauri::command]
pub fn is_game_running(state: State<'_, Arc<LaunchState>>) -> bool {
    state.running.load(Ordering::SeqCst)
}

/// Вытащить версию Minecraft из имени сборки: первый фрагмент `X.Y(.Z)`
/// (например, `fenix-1.21.1` → `1.21.1`, `26.2-neoforge-iris` → `26.2`).
pub fn mc_version_from_profile(profile: &str) -> Option<String> {
    for token in profile.split(['-', '_', ' ', '/']) {
        let token = token.trim();
        let version_like = token.contains('.')
            && !token.starts_with('.')
            && !token.ends_with('.')
            && !token.contains("..")
            && token
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.');
        if !version_like {
            continue;
        }
        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() >= 2 && parts.iter().all(|p| !p.is_empty() && p.parse::<u32>().is_ok()) {
            return Some(token.to_string());
        }
    }
    None
}

/// Разрешить путь к папке игры (для команд, которым нужен корень).
pub fn resolve_game_dir(config: &crate::core::config::LauncherConfig) -> PathBuf {
    PathBuf::from(&config.game_dir)
}

/// Проверка, что путь к файлу версии существует (helper для тестов/диагностики).
pub fn version_file_exists(game_dir: &Path, version_id: &str) -> bool {
    game_dir
        .join("versions")
        .join(version_id)
        .join(format!("{version_id}.json"))
        .is_file()
}

/// Настройки игры по умолчанию при первом запуске (порт v1 `ensure_default_game_options`):
/// русский язык, выключенный диктор и все ресурспаки из папки сборки. Существующий
/// `options.txt` не перезаписывается — только выключается диктор. Затем `iris.properties`.
fn ensure_default_game_options(instance_dir: &Path) -> std::io::Result<()> {
    let options = instance_dir.join("options.txt");
    let contents = match std::fs::read_to_string(&options) {
        Ok(existing) => with_narrator_off(&existing),
        Err(_) => default_options_text(instance_dir),
    };
    std::fs::write(&options, contents)?;
    ensure_iris_properties(instance_dir)
}

fn default_options_text(instance_dir: &Path) -> String {
    let mut packs = vec!["\"vanilla\"".to_string(), "\"mod_resources\"".to_string()];
    for entry in std::fs::read_dir(instance_dir.join("resourcepacks"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.ends_with(".zip") {
            packs.push(format!("\"file/{name}\""));
        }
    }
    format!(
        "lang:ru_ru\nnarrator:0\nguiScale:0\nmaxFps:260\nenableVsync:false\nrenderDistance:12\nsimulationDistance:10\ngamma:0.5\ntutorialStep:none\njoinedFirstServer:true\nresourcePacks:[{}]\n",
        packs.join(",")
    )
}

fn with_narrator_off(existing: &str) -> String {
    let mut lines: Vec<String> = existing
        .lines()
        .map(|line| {
            if line.starts_with("narrator:") {
                "narrator:0".to_string()
            } else {
                line.to_string()
            }
        })
        .collect();
    if !lines.iter().any(|line| line == "narrator:0") {
        lines.push("narrator:0".to_string());
    }
    lines.join("\n") + "\n"
}

/// `config/iris.properties` с включёнными шейдерами и первым шейдерпаком.
/// Существующий файл не перезаписываем — выбор игрока сохраняет Iris сама.
/// Без мода Iris файл игнорируется, поэтому пишем его для любой сборки.
fn ensure_iris_properties(instance_dir: &Path) -> std::io::Result<()> {
    let config_dir = instance_dir.join("config");
    let iris = config_dir.join("iris.properties");
    if iris.exists() {
        return Ok(());
    }
    let shader = std::fs::read_dir(instance_dir.join("shaderpacks"))
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .find(|name| name.ends_with(".zip"))
        })
        .unwrap_or(None);
    let contents = match shader {
        Some(name) => format!("enableShaders=true\nshaderPack={name}\n"),
        None => "enableShaders=true\n".to_string(),
    };
    std::fs::create_dir_all(&config_dir)?;
    std::fs::write(iris, contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minecraft_version_is_extracted_from_build_names() {
        assert_eq!(mc_version_from_profile("fenix-1.21.1").as_deref(), Some("1.21.1"));
        assert_eq!(mc_version_from_profile("26.2-neoforge-iris").as_deref(), Some("26.2"));
        assert_eq!(mc_version_from_profile("latest-vanilla"), None);
        assert_eq!(mc_version_from_profile(""), None);
    }

    #[test]
    fn default_options_are_created_and_existing_keep_settings() {
        let dir = std::env::temp_dir().join(format!("fenix-options-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("resourcepacks")).unwrap();
        std::fs::write(dir.join("resourcepacks").join("pack.zip"), "").unwrap();
        ensure_default_game_options(&dir).unwrap();
        let options = dir.join("options.txt");
        let text = std::fs::read_to_string(&options).unwrap();
        assert!(text.contains("lang:ru_ru"));
        assert!(text.contains("narrator:0"));
        assert!(text.contains("file/pack.zip"));
        assert!(dir.join("config").join("iris.properties").is_file());
        // Существующий options.txt не перезаписываем — только выключаем диктора.
        std::fs::write(&options, "lang:en_us\nnarrator:1\nfov:0.5\n").unwrap();
        ensure_default_game_options(&dir).unwrap();
        let text = std::fs::read_to_string(&options).unwrap();
        assert!(text.contains("lang:en_us"));
        assert!(text.contains("narrator:0"));
        assert!(!text.contains("narrator:1"));
        assert!(text.ends_with('\n'));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn iris_properties_gets_first_shader_and_is_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("fenix-iris-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("shaderpacks")).unwrap();
        std::fs::write(dir.join("shaderpacks").join("a.zip"), "").unwrap();
        std::fs::write(dir.join("shaderpacks").join("b.txt"), "").unwrap();
        ensure_iris_properties(&dir).unwrap();
        let iris = dir.join("config").join("iris.properties");
        let contents = std::fs::read_to_string(&iris).unwrap();
        assert!(contents.contains("enableShaders=true"));
        assert!(contents.contains("shaderPack=a.zip"));
        // Существующий конфиг не трогаем.
        std::fs::write(&iris, "enableShaders=false\n").unwrap();
        ensure_iris_properties(&dir).unwrap();
        assert_eq!(std::fs::read_to_string(&iris).unwrap(), "enableShaders=false\n");
        // Без шейдерпаков — просто включение.
        let dir2 = std::env::temp_dir().join(format!("fenix-iris-test2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir2);
        ensure_iris_properties(&dir2).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir2.join("config").join("iris.properties")).unwrap(),
            "enableShaders=true\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }
}
