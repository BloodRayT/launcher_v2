//! Проверка доступа: регистрация launcher-ID установки и статус бана.
//!
//! Контракт `POST /api/launcher/economy/register` (бекенд fenixcraft.ru):
//! личность берётся из JWT Ely.by (заголовок Authorization) либо из пиратского
//! ника (заголовок X-Offline-Nick). Ответ содержит banned/banReason/banExpires.
//!
//! Fail-open: если сервер недоступен или раздел ещё не развёрнут, игрок НЕ
//! блокируется — забанить можно только точным ответом сервера.
//!
//! Launcher-ID — уникальный UUID установки (генерируется один раз и хранится
//! в `launcher_identity.json` рядом с сессией Ely.by).

use std::fs;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::AppHandle;
use uuid::Uuid;

use crate::auth::ely;
use crate::core::config;
use crate::net::api;

const IDENTITY_FILE: &str = "launcher_identity.json";

/// Локальная идентичность установки: уникальный launcher-ID.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    launcher_id: String,
}

/// Итог проверки доступа для фронтенда (camelCase).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessStatus {
    /// Сервер ответил и раздел развёрнут (иначе блокировать нельзя).
    pub available: bool,
    /// Аккаунт забанен — лаунчер блокируется полностью.
    pub banned: bool,
    /// Причина бана (может быть пустой).
    pub reason: String,
    /// Unix-время окончания бана; 0 — бессрочный.
    pub expires: i64,
    /// "ely" | "offline" — тип аккаунта по ответу сервера.
    pub account: String,
    /// Ник игрока на сервере.
    pub username: String,
    /// Launcher-ID этой установки.
    pub launcher_id: String,
}

fn identity_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    config::app_data_dir(app).map(|dir| dir.join(IDENTITY_FILE))
}

/// Проверить формат launcher-ID: 8–64 символа [A-Za-z0-9_-] (как на бекенде).
fn valid_launcher_id(value: &str) -> bool {
    let len = value.len();
    (8..=64).contains(&len)
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Прочитать launcher-ID установки; при первом запуске — создать и сохранить.
pub(crate) fn load_or_create_launcher_id(app: &AppHandle) -> Result<String, String> {
    let path = identity_path(app)?;
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(identity) = serde_json::from_str::<Identity>(&text) {
            if valid_launcher_id(&identity.launcher_id) {
                return Ok(identity.launcher_id);
            }
        }
    }
    let launcher_id = Uuid::new_v4().to_string();
    let dir = path.parent().ok_or("Не удалось определить папку данных лаунчера")?;
    fs::create_dir_all(dir).map_err(|err| format!("Не удалось создать папку данных: {err}"))?;
    let json = serde_json::to_string_pretty(&Identity {
        launcher_id: launcher_id.clone(),
    })
    .map_err(|err| format!("Не удалось сериализовать launcher-ID: {err}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|err| format!("Не удалось записать launcher-ID: {err}"))?;
    fs::rename(&tmp, &path).map_err(|err| format!("Не удалось сохранить launcher-ID: {err}"))?;
    Ok(launcher_id)
}

/// Ник пиратского входа: game_nick, иначе offline_nick из конфига.
pub(crate) fn offline_nick_for(config: &config::LauncherConfig) -> String {
    let nick = if !config.game_nick.trim().is_empty() {
        config.game_nick.trim()
    } else {
        config.offline_nick.trim()
    };
    if nick.is_empty() {
        "Player".to_string()
    } else {
        nick.to_string()
    }
}

fn unavailable(launcher_id: String) -> AccessStatus {
    AccessStatus {
        available: false,
        banned: false,
        reason: String::new(),
        expires: 0,
        account: String::new(),
        username: String::new(),
        launcher_id,
    }
}

/// Краткая информация о ПК установки: ОС, разрядность, имя компьютера,
/// число потоков CPU. Уходит на сервер в register (поле `pc`) и видна в
/// админ-панели в бан-листе.
fn pc_info() -> String {
    let mut parts = vec![format!(
        "{} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    )];
    if let Ok(host) = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")) {
        let host = host.trim();
        if !host.is_empty() {
            parts.push(format!("ПК {host}"));
        }
    }
    if let Ok(threads) = std::thread::available_parallelism() {
        parts.push(format!("CPU {} потоков", threads));
    }
    parts.join(", ")
}

/// Проверить доступ: зарегистрировать установку на сервере и узнать статус бана.
///
/// Вызывается при старте лаунчера и вручную. При недоступности сервера игрок не
/// блокируется (fail-open). Забаненный игрок получает banned=true — UI показывает
/// окно блокировки и не даёт ничего сделать.
#[tauri::command]
pub async fn check_access(app: AppHandle) -> AccessStatus {
    let launcher_id = load_or_create_launcher_id(&app)
        .unwrap_or_else(|_| Uuid::new_v4().to_string());

    // Идентичность: сессия Ely.by (JWT) либо пиратский ник из конфига.
    let config = config::load_config_inner(&app);
    let session = ely::get_ely_session(app.clone());
    let client = match api::client(Duration::from_secs(15)) {
        Ok(client) => client,
        Err(_) => return unavailable(launcher_id),
    };
    let mut request = client
        .post(format!("{}/economy/register", api::backend_base()))
        .json(&json!({
            "launcherId": launcher_id,
            "version": env!("CARGO_PKG_VERSION"),
            "pc": pc_info(),
        }));
    match &session {
        // X-Player-Nick: настоящий ник из профиля Ely.by (см. core::economy::call).
        Some(session) => request = request
            .bearer_auth(&session.access_token)
            .header("X-Player-Nick", &session.username),
        None => request = request.header("X-Offline-Nick", offline_nick_for(&config)),
    };
    let response = match request.send().await {
        Ok(response) => response,
        Err(_) => return unavailable(launcher_id),
    };
    let status = response.status().as_u16();
    // Раздел не развёрнут / сервер ошибается — не блокируем игрока.
    if status != 200 {
        return unavailable(launcher_id);
    }
    let body = response.json::<serde_json::Value>().await.unwrap_or_default();
    AccessStatus {
        available: true,
        banned: body.get("banned").and_then(|v| v.as_bool()).unwrap_or(false),
        reason: body
            .get("banReason")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        expires: body
            .get("banExpires")
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
        account: body
            .get("account")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        username: body
            .get("username")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        launcher_id,
    }
}

/// Закрыть лаунчер целиком (кнопка «Закрыть лаунчер» в окне блокировки).
#[tauri::command]
pub fn exit_launcher(app: AppHandle) {
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_id_format_matches_backend_rule() {
        assert!(valid_launcher_id("abcd1234"));
        assert!(valid_launcher_id(&Uuid::new_v4().to_string()));
        assert!(!valid_launcher_id("short"));
        assert!(!valid_launcher_id(&"x".repeat(65)));
        assert!(!valid_launcher_id("bad id!"));
        assert!(!valid_launcher_id("русский-ник-тут"));
    }

    #[test]
    fn offline_nick_prefers_game_nick() {
        let mut config = config::LauncherConfig::default();
        config.game_nick = "MainNick".into();
        config.offline_nick = "Player".into();
        assert_eq!(offline_nick_for(&config), "MainNick");

        config.game_nick = "  ".into();
        assert_eq!(offline_nick_for(&config), "Player");

        config.offline_nick = "  ".into();
        assert_eq!(offline_nick_for(&config), "Player");
    }
}