//! Админ-кабинет лаунчера: скрытый вход по паролю + 2FA и прокси-запросы к
//! серверному админ-API (`/api/launcher/panel/*` и `/api/launcher/admin/*`).
//!
//! Почему через Rust, а не прямой fetch из веб-вью: CORS бекенда разрешает
//! только GET с origin fenixcraft.ru, поэтому POST/DELETE и заголовки
//! Authorization из WebView не проходят. Здесь токен админ-сессии (HMAC,
//! выдаёт `/panel/login`) добавляется к каждому запросу; ошибки возвращаются
//! фронту объектом `{status, detail}` — по status UI показывает поле 2FA (403),
//! сброс сессии (401) или текст ошибки (400).

use serde_json::{json, Value};

use crate::net::backend;

/// Разрешены только разделы админки: /panel/… и /admin/… (без обхода пути и подмены).
fn panel_path(path: &str) -> Result<String, Value> {
    let path = path.trim();
    let allowed = path.starts_with("/panel/") || path.starts_with("/admin/");
    if !allowed || path.starts_with("//") || path.contains("..") || path.contains('\\') {
        return Err(json!({"status": 400, "detail": "Недопустимый путь админ-API."}));
    }
    Ok(path.to_string())
}

/// Ошибка HTTP бекенда → фронт: `{status, detail}` (detail — текст с сервера).
fn http_error(status: u16, body: &Value) -> Value {
    let detail = body
        .get("detail")
        .and_then(Value::as_str)
        .or_else(|| body.get("error").and_then(Value::as_str))
        .unwrap_or("Сервер отклонил запрос.")
        .to_string();
    json!({"status": status, "detail": detail})
}

/// Вход в админ-кабинет: пароль + (если 2FA включена) код из аутентификатора.
/// Успех: `{token, expiresAt, twoFa}`; 403 — нужен код 2FA, 401 — неверные данные.
#[tauri::command]
pub async fn panel_login(password: String, code: String) -> Result<Value, Value> {
    match backend::call_auth(
        "POST",
        "/panel/login",
        Some(json!({"password": password, "code": code.trim()})),
        None,
        15,
    )
    .await
    {
        Err(err) => Err(json!({"status": 0, "detail": format!("Сервер недоступен: {err}")})),
        Ok(resp) if resp.status >= 400 => Err(http_error(resp.status, &resp.body)),
        Ok(resp) => Ok(resp.body),
    }
}

/// Универсальный прокси админ-API с Bearer-токеном.
/// `method` — GET/POST/DELETE; `path` — /panel/… или /admin/…;
/// `body` — JSON-тело (для GET — null).
#[tauri::command]
pub async fn panel_request(
    method: String,
    path: String,
    token: String,
    body: Option<Value>,
) -> Result<Value, Value> {
    let path = panel_path(&path)?;
    let token = token.trim();
    if token.is_empty() {
        return Err(json!({"status": 401, "detail": "Нет токена админ-сессии."}));
    }
    match backend::call_auth(&method, &path, body, Some(token), 25).await {
        Err(err) => Err(json!({"status": 0, "detail": format!("Сервер недоступен: {err}")})),
        // 404/405/501 backend::call помечает как «раздел не подключён» —
        // текст ошибки придёт из body.error и уйдёт фронту как есть.
        Ok(resp) if resp.status >= 400 => Err(http_error(resp.status, &resp.body)),
        Ok(resp) => Ok(resp.body),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_admin_sections_allowed() {
        assert!(panel_path("/panel/stats").is_ok());
        assert!(panel_path("/admin/online").is_ok());
        assert!(panel_path("/panel/players/abc").is_ok());
        assert!(panel_path("/economy/buy").is_err());
        assert!(panel_path("/panel/../skins").is_err());
        assert!(panel_path("//evil.example/x").is_err());
        assert!(panel_path("panel/stats").is_err());
        assert!(panel_path("/panel\\stats").is_err());
    }

    #[test]
    fn error_carries_status_and_detail() {
        let err = http_error(403, &json!({"detail": "Введите код из приложения-аутентификатора."}));
        assert_eq!(err["status"], 403);
        assert_eq!(err["detail"], "Введите код из приложения-аутентификатора.");
        let fallback = http_error(500, &json!({}));
        assert_eq!(fallback["detail"], "Сервер отклонил запрос.");
    }
}