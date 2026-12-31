//! Серверная экономика игрока FenixCraft: баланс, ежедневный бонус, промокоды,
//! кейсы и магазин косметики.
//!
//! Контракт `GET/POST /api/launcher/economy/...` (бекенд fenixcraft.ru).
//! Идентичность — та же, что у [`crate::core::ban`]: JWT Ely.by (заголовок
//! Authorization) либо пиратский ник (заголовок X-Offline-Nick).
//!
//! Ошибки отдаются фронту JSON-ом:
//! - `{"available": false, "error": ...}` — сервер недоступен/раздел не развёрнут;
//! - `{"success": false, "error": ..., "status": n}` — сервер ответил ошибкой
//!   (недостаточно монет, промокод исчерпан, бан и т.п.).

use std::time::Duration;

use serde_json::{json, Value};
use tauri::AppHandle;

use crate::auth::ely;
use crate::core::{ban, config};
use crate::net::api;

/// Ответ «сервер недоступен» — UI показывает заметку и не блокирует локальный режим.
fn unavailable(error: &str) -> Value {
    json!({ "available": false, "error": error })
}

/// Собрать запрос с личностью игрока и отправить на бэкенд.
/// Используется и экономикой, и обращениями в поддержку ([`crate::core::feedback`]).
pub(crate) async fn call(
    app: &AppHandle,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<Value, Value> {
    let config = config::load_config_inner(app);
    let session = ely::get_ely_session(app.clone());
    let client = match api::client(Duration::from_secs(15)) {
        Ok(client) => client,
        Err(err) => return Err(unavailable(&format!("Сеть недоступна: {err}"))),
    };
    let url = format!("{}{}", api::backend_base(), path);
    let mut request = match method {
        "GET" => client.get(&url),
        "POST" => client.post(&url),
        "DELETE" => client.delete(&url),
        _ => return Err(unavailable("Неподдерживаемый метод.")),
    };
    match &session {
        // X-Player-Nick: настоящий ник из профиля Ely.by — бэкенд сохраняет его,
        // когда в JWT Ely.by поля ника нет (иначе в БД оседает фолбэк «Игрок…»).
        Some(session) => request = request
            .bearer_auth(&session.access_token)
            .header("X-Player-Nick", &session.username),
        None => request = request.header("X-Offline-Nick", ban::offline_nick_for(&config)),
    };
    if let Some(payload) = body {
        request = request.json(&payload);
    }
    let response = match request.send().await {
        Ok(response) => response,
        Err(err) => return Err(unavailable(&format!("Сервер недоступен: {err}"))),
    };
    let status = response.status().as_u16();
    let body = response.json::<Value>().await.unwrap_or_default();
    if status >= 400 {
        let detail = body
            .get("detail")
            .and_then(Value::as_str)
            .unwrap_or("Сервер отклонил запрос.")
            .to_string();
        return Err(json!({ "success": false, "error": detail, "status": status }));
    }
    Ok(body)
}

/// Состояние экономики игрока: баланс, инвентарь, транзакции, объявления.
#[tauri::command]
pub async fn economy_me(app: AppHandle) -> Value {
    match call(&app, "GET", "/economy/me", None).await {
        Ok(mut body) => {
            body["available"] = json!(true);
            body
        }
        Err(err) => err,
    }
}

/// Забрать ежедневный бонус (DAILY_COINS раз в 24 часа).
#[tauri::command]
pub async fn economy_daily(app: AppHandle) -> Value {
    match call(&app, "POST", "/economy/daily", Some(json!({}))).await {
        Ok(mut body) => {
            body["available"] = json!(true);
            body
        }
        Err(err) => err,
    }
}

/// Активировать промокод.
#[tauri::command]
pub async fn economy_redeem(app: AppHandle, code: String) -> Value {
    let code = code.trim().to_string();
    if code.is_empty() || code.len() > 64 {
        return json!({ "success": false, "error": "Некорректный промокод.", "status": 400 });
    }
    match call(&app, "POST", "/economy/promo", Some(json!({ "code": code }))).await {
        Ok(mut body) => {
            body["available"] = json!(true);
            body
        }
        Err(err) => err,
    }
}

/// Список серверных кейсов (id, название, цена, призы).
#[tauri::command]
pub async fn economy_cases(app: AppHandle) -> Value {
    match call(&app, "GET", "/economy/cases", None).await {
        Ok(mut body) => {
            body["available"] = json!(true);
            body
        }
        Err(err) => err,
    }
}

/// Открыть серверный кейс за FT coins.
#[tauri::command]
pub async fn economy_open_case(app: AppHandle, case_id: String) -> Value {
    let case_id = case_id.trim().to_string();
    if case_id.is_empty() || case_id.len() > 64 {
        return json!({ "success": false, "error": "Некорректный кейс.", "status": 400 });
    }
    match call(&app, "POST", "/economy/cases/open", Some(json!({ "caseId": case_id }))).await {
        Ok(mut body) => {
            body["available"] = json!(true);
            body
        }
        Err(err) => err,
    }
}

/// Каталог косметики сервера: предметы + что уже куплено (owned).
#[tauri::command]
pub async fn economy_cosmetics(app: AppHandle) -> Value {
    match call(&app, "GET", "/economy/cosmetics", None).await {
        Ok(mut body) => {
            body["available"] = json!(true);
            body
        }
        Err(err) => err,
    }
}

/// Купить предмет косметики за серверные монеты (itemKey вида `avatar:id`).
#[tauri::command]
pub async fn economy_buy(app: AppHandle, item_key: String) -> Value {
    let item_key = item_key.trim().to_string();
    if item_key.is_empty() || item_key.len() > 96 || !item_key.contains(':') {
        return json!({ "success": false, "error": "Некорректный ключ предмета.", "status": 400 });
    }
    match call(&app, "POST", "/economy/buy", Some(json!({ "itemKey": item_key }))).await {
        Ok(mut body) => {
            body["available"] = json!(true);
            body
        }
        Err(err) => err,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_marks_response() {
        let value = unavailable("нет сети");
        assert_eq!(value["available"], false);
        assert_eq!(value["error"], "нет сети");
    }
}
