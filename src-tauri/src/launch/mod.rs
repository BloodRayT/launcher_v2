//! Запуск игры: построение classpath, аргументы JVM, spawn процесса Java,
//! стриминг stdout/stderr в UI через события Tauri.

pub mod process;
pub mod progress;

use std::time::Duration;

use tauri::AppHandle;

use self::progress::{emit, LaunchStatus};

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

/// Запуск выбранного профиля сборки.
///
/// Сейчас это каркас пайплайна: команда валидирует аргументы, проверяет Java
/// под версию Minecraft и стримит этапы `launch-progress` в UI. Реальный
/// запуск (манифест, classpath, spawn процесса) подключится через
/// `launch::process`.
#[tauri::command]
pub async fn launch_profile(
    app: AppHandle,
    profile_id: String,
    account_id: String,
) -> Result<(), String> {
    let profile_id = profile_id.trim();
    let account_id = account_id.trim();

    if profile_id.is_empty() || account_id.is_empty() {
        let message = "Не выбран профиль сборки или аккаунт".to_string();
        emit(&app, LaunchStatus::Error, 0, &message);
        return Err(message);
    }

    emit(&app, LaunchStatus::Preparing, 10, "Проверка Java и окружения…");

    // Автоподбор Java под версию сборки (1.21.x → 21, 26.x → 25).
    // Без подходящей Java запуск прерываем: игроку проще скачать JRE
    // (кнопка в настройках), чем ловить странные падения Java-процесса.
    let mc_version = mc_version_from_profile(profile_id).unwrap_or_default();
    if !mc_version.is_empty() {
        match crate::java::manager::check_java(mc_version.clone()).await {
            Ok(check) => {
                if let Some(found) = &check.recommended {
                    emit(
                        &app,
                        LaunchStatus::Preparing,
                        20,
                        format!("Java {} найдена: {}", found.version, found.path),
                    );
                } else {
                    let message = format!(
                        "Java {} не найдена. Установите её автоматически: Настройки → Java → «Проверить Java», \
                        или скачайте JRE {} вручную.",
                        check.required, check.required
                    );
                    emit(&app, LaunchStatus::Error, 0, &message);
                    return Err(message);
                }
            }
            Err(err) => {
                let message = format!("Не удалось проверить Java: {err}");
                emit(&app, LaunchStatus::Error, 0, &message);
                return Err(message);
            }
        }
    }

    tokio::time::sleep(Duration::from_millis(350)).await;

    // Синхронизация файлов сборки с бекендом (моды, конфиги, ресурс-паки,
    // шейдеры). «noProfile» — штатно (ваниль), «unavailable» — прерываем:
    // заходить на сервер с устаревшими файлами не стоит.
    emit(&app, LaunchStatus::Preparing, 30, "Синхронизация файлов сборки…");
    match crate::core::sync::sync_profile(app.clone(), profile_id.to_string()).await {
        Ok(report) => {
            match report.outcome {
                "noProfile" => {
                    emit(
                        &app,
                        LaunchStatus::Preparing,
                        45,
                        "Манифеста нет — ванильная сборка, синхронизация не требуется.",
                    );
                }
                "unavailable" => {
                    let detail = report.failed.first().map(String::as_str).unwrap_or("");
                    let message = format!(
                        "Сервер сборок недоступен и кэш пуст. {} Проверьте интернет и повторите запуск.",
                        detail
                    );
                    emit(&app, LaunchStatus::Error, 0, &message);
                    return Err(message);
                }
                _ => {
                    let cached = report.outcome == "cached";
                    let stage = format!(
                        "Синхронизация: скачано {}, пропущено {}, удалено модов {}{}.",
                        report.downloaded,
                        report.skipped,
                        report.removed_mods,
                        if cached { " (по кэшу)" } else { "" }
                    );
                    emit(&app, LaunchStatus::Downloading, 70, &stage);
                    if !report.failed.is_empty() {
                        let message = format!(
                            "При синхронизации не удалось скачать файлов: {}. Запускаем с тем, что есть.",
                            report.failed.join("; ")
                        );
                        emit(&app, LaunchStatus::Preparing, 75, &message);
                    }
                }
            }
        }
        Err(err) => {
            let message = format!("Синхронизация сборки не удалась: {err}");
            emit(&app, LaunchStatus::Error, 0, &message);
            return Err(message);
        }
    }

    // TODO: launch::process::launch(profile_id, account_id, ...) — реальный
    // пайплайн: classpath, spawn Java.
    let message = format!(
        "Запуск Minecraft ещё не подключён (профиль {profile_id}, аккаунт {account_id}): модуль launch::process в разработке"
    );
    emit(&app, LaunchStatus::Error, 0, &message);
    Err(message)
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
}
