//! Вход через Ely.by (протокол Yggdrasil) и хранение сессии.
//!
//! Пароль отправляется только на `authserver.ely.by` и нигде не сохраняется.
//! Успешная сессия (`accessToken`/`clientToken`/`uuid`/`username`) кладётся в
//! `app_data_dir/ely_session.json`; при запуске игры токен обновляется через
//! `/auth/refresh`, истёкшая сессия требует войти заново. Двухфакторную защиту
//! Ely.by обрабатываем отдельно: код дописывается к паролю как `пароль:код`,
//! а ответ сервера «two factor» превращается в `kind: "twoFactor"` для UI.

use std::fs;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::net::api;

const AUTHSERVER: &str = "https://authserver.ely.by";
const SESSION_FILE: &str = "ely_session.json";
const TWO_FACTOR_MARKER: &str = "two factor";

/// Сессия Ely.by: токен доступа привязан к clientToken этой установки.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElySession {
    pub access_token: String,
    pub client_token: String,
    pub uuid: String,
    pub username: String,
}

/// Ошибка входа в машиночитаемом виде для фронтенда.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElyError {
    /// "twoFactor" | "badCredentials" | "sessionExpired" | "network" | "server"
    pub kind: &'static str,
    pub message: String,
}

impl ElyError {
    fn new(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

/// Сетевые/дисковые ошибки превращаем в серверные: для игрока важно сообщение.
impl From<String> for ElyError {
    fn from(value: String) -> Self {
        ElyError::new("server", value)
    }
}

fn session_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|err| format!("Не удалось определить папку данных лаунчера: {err}"))
        .map(|dir| dir.join(SESSION_FILE))
}

fn parse_session(body: &Value, client_token: &str) -> Option<ElySession> {
    let profile = &body["selectedProfile"];
    Some(ElySession {
        access_token: body["accessToken"].as_str()?.to_string(),
        client_token: body["clientToken"]
            .as_str()
            .unwrap_or(client_token)
            .to_string(),
        uuid: profile["id"].as_str()?.to_string(),
        username: profile["name"].as_str()?.to_string(),
    })
}

/// Ошибка Ely.by в понятном игроку виде. Двухфакторную защиту обрабатываем отдельно.
fn login_error(status: u16, body: &Value) -> ElyError {
    let message = body["errorMessage"].as_str().unwrap_or_default();
    if message.to_lowercase().contains(TWO_FACTOR_MARKER) {
        return ElyError::new(
            "twoFactor",
            "Аккаунт защищён двухфакторной аутентификацией. Введите код из приложения-аутентификатора.",
        );
    }
    match status {
        401 | 403 => ElyError::new("badCredentials", "Неверный логин, пароль или код 2FA."),
        _ if message.is_empty() => ElyError::new("server", format!("Сервер Ely.by ответил {status}.")),
        _ => ElyError::new("server", message.to_string()),
    }
}

async fn post(url: &str, body: &Value) -> Result<(u16, Value), ElyError> {
    let client = api::client(Duration::from_secs(15))?;
    let response = client
        .post(url)
        .json(body)
        .send()
        .await
        .map_err(|_| ElyError::new("network", "Ely.by не отвечает. Проверьте интернет-соединение."))?;
    let status = response.status().as_u16();
    let json = response.json::<Value>().await.unwrap_or(Value::Null);
    Ok((status, json))
}

/// Вход по нику или почте и паролю. Код двухфакторной защиты дописывается
/// к паролю: `пароль:код`. Успешная сессия сохраняется на диск.
#[tauri::command]
pub async fn ely_login(
    app: AppHandle,
    login: String,
    password: String,
    totp: Option<String>,
) -> Result<ElySession, ElyError> {
    let login = login.trim();
    let password = password.trim_end();
    if login.chars().count() < 3 {
        return Err(ElyError::new("badCredentials", "Логин: минимум 3 символа."));
    }
    if password.chars().count() < 1 {
        return Err(ElyError::new("badCredentials", "Введите пароль."));
    }
    let password = match totp.as_deref().map(str::trim).filter(|code| !code.is_empty()) {
        Some(code) => format!("{password}:{code}"),
        None => password.to_string(),
    };

    // clientToken переиспользуем между входами: Ely.by связывает сессию с ним.
    let client_token = get_ely_session(app.clone())
        .map(|session| session.client_token)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let body = json!({
        "username": login,
        "password": password,
        "clientToken": client_token,
        "requestUser": false,
    });
    let url = format!("{AUTHSERVER}/auth/authenticate");
    let (status, json) = post(&url, &body).await?;
    if status != 200 {
        return Err(login_error(status, &json));
    }
    let session = parse_session(&json, &client_token)
        .ok_or_else(|| ElyError::new("server", "У аккаунта нет игрового профиля на Ely.by."))?;

    save_session(&app, &session)?;
    Ok(session)
}

/// Текущая сохранённая сессия Ely.by (если игрок входил).
#[tauri::command]
pub fn get_ely_session(app: AppHandle) -> Option<ElySession> {
    let path = session_path(&app).ok()?;
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str::<ElySession>(&text).ok()
}

fn save_session(app: &AppHandle, session: &ElySession) -> Result<(), String> {
    let path = session_path(app)?;
    let json = serde_json::to_string_pretty(session)
        .map_err(|err| format!("Не удалось сериализовать сессию: {err}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &json).map_err(|err| format!("Не удалось сохранить сессию: {err}"))?;
    fs::rename(&tmp, &path).map_err(|err| format!("Не удалось сохранить сессию: {err}"))?;
    Ok(())
}

/// Обновить токен. Истёкшая сессия требует войти заново; сбой сети — не повод
/// терять сессию (игра запустится без проверки аккаунта).
#[tauri::command]
pub async fn ely_refresh(app: AppHandle) -> Result<ElySession, ElyError> {
    let session = get_ely_session(app.clone())
        .ok_or_else(|| ElyError::new("sessionExpired", "Сессия Ely.by не найдена — войдите заново."))?;
    let body = json!({
        "accessToken": session.access_token,
        "clientToken": session.client_token,
        "requestUser": false,
    });
    let url = format!("{AUTHSERVER}/auth/refresh");
    let (status, json) = post(&url, &body).await?;
    match status {
        200 => {
            let session = parse_session(&json, &session.client_token)
                .ok_or_else(|| ElyError::new("sessionExpired", "Ely.by отдал пустой ответ на обновление."))?;
            save_session(&app, &session)?;
            Ok(session)
        }
        429 | 500..=599 => Err(ElyError::new(
            "network",
            "Ely.by перегружен — попробуем обновить токен при запуске игры.",
        )),
        _ => Err(ElyError::new(
            "sessionExpired",
            "Сессия Ely.by истекла — войдите заново.",
        )),
    }
}

/// Выйти из аккаунта Ely.by: отозвать токен на сервере (best effort) и удалить
/// локальную сессию.
#[tauri::command]
pub async fn ely_logout(app: AppHandle) -> Result<(), String> {
    if let Some(session) = get_ely_session(app.clone()) {
        let body = json!({ "accessToken": session.access_token, "clientToken": session.client_token });
        let url = format!("{AUTHSERVER}/auth/invalidate");
        // Ошибки отзыва не важны: локально сессия удаляется в любом случае.
        let _ = post(&url, &body).await;
    }
    let path = session_path(&app)?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("Не удалось удалить сессию: {err}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_is_read_from_the_authserver_reply() {
        let body = json!({
            "accessToken": "jwt",
            "clientToken": "client",
            "selectedProfile": { "id": "ffc8fdc95824509e8a57c99b940fb996", "name": "ErickSkrauch" }
        });

        assert_eq!(
            parse_session(&body, "client"),
            Some(ElySession {
                access_token: "jwt".to_string(),
                client_token: "client".to_string(),
                uuid: "ffc8fdc95824509e8a57c99b940fb996".to_string(),
                username: "ErickSkrauch".to_string(),
            })
        );
        assert_eq!(parse_session(&json!({ "accessToken": "jwt" }), "c"), None);
    }

    #[test]
    fn two_factor_and_bad_password_are_told_apart() {
        let two_factor = json!({
            "error": "ForbiddenOperationException",
            "errorMessage": "Account protected with two factor auth."
        });
        let wrong = json!({
            "error": "ForbiddenOperationException",
            "errorMessage": "Invalid credentials. Invalid email or password."
        });

        assert_eq!(login_error(401, &two_factor).kind, "twoFactor");
        assert_eq!(login_error(401, &wrong).kind, "badCredentials");
        assert_eq!(login_error(500, &json!({})).kind, "server");
    }

    #[test]
    fn generated_client_tokens_are_unique_v4_uuids() {
        let a = Uuid::new_v4().to_string();
        let b = Uuid::new_v4().to_string();
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        assert!(Uuid::parse_str(&a).is_ok());
    }
}