//! Социалка FenixCraft: друзья, блокировка, кланы с тегами-префиксами, общий
//! и клановый чат.
//!
//! Контракт `/api/launcher/social/...` (бекенд fenixcraft.ru, модуль social.py).
//! Идентичность общая с экономикой ([`crate::core::economy::call`]): JWT Ely.by
//! (заголовок Authorization) либо пиратский ник (X-Offline-Nick). Публичный
//! список кланов доступен и анонимам (бекенд не требует личность для /clans).
//!
//! Ошибки отдаются фронту JSON-ом (тот же формат, что у экономики):
//! `{"available": false, ...}` — сервер недоступен;
//! `{"success": false, "error": ..., "status": n}` — сервер отклонил запрос.

use serde_json::{json, Value};
use tauri::AppHandle;

use crate::core::economy;

/// Успех → `available: true`; ошибка → готовый JSON для фронта.
fn wrap(result: Result<Value, Value>) -> Value {
    match result {
        Ok(mut body) => {
            body["available"] = json!(true);
            body
        }
        Err(err) => err,
    }
}

/// Отказ без похода на сервер (битые входные данные).
fn invalid(text: &str) -> Value {
    json!({ "available": false, "success": false, "error": text, "status": 400 })
}

/// Ник для заявок/блока/приглашений: бэкенд требует `^[A-Za-z0-9_]{3,16}$`,
/// здесь только грубая очистка — точную проверку делает сервер.
fn clean_name(raw: &str) -> Option<String> {
    let name = raw.trim();
    if name.is_empty() || name.len() > 16 || name.chars().any(|c| c.is_control() || c == '/' || c == '\\') {
        None
    } else {
        Some(name.to_string())
    }
}

/// elyId для DELETE-пути и тел: только безопасные для URL символы.
fn clean_id(raw: &str) -> Option<String> {
    let id = raw.trim();
    if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        None
    } else {
        Some(id.to_string())
    }
}

fn clean_room(raw: &str) -> Option<String> {
    match raw.trim() {
        "all" | "clan" => Some(raw.trim().to_string()),
        _ => None,
    }
}

// --- Друзья и блокировка ---

#[tauri::command]
pub async fn social_friends(app: AppHandle) -> Value {
    wrap(economy::call(&app, "GET", "/social/friends", None).await)
}

#[tauri::command]
pub async fn social_friend_request(app: AppHandle, name: String) -> Value {
    let Some(name) = clean_name(&name) else {
        return invalid("Ник: 3–16 символов — латиница, цифры и _.");
    };
    wrap(economy::call(&app, "POST", "/social/friends/request", Some(json!({ "name": name }))).await)
}

#[tauri::command]
pub async fn social_friend_accept(app: AppHandle, ely_id: String) -> Value {
    let Some(ely_id) = clean_id(&ely_id) else {
        return invalid("Некорректный идентификатор игрока.");
    };
    wrap(economy::call(&app, "POST", "/social/friends/accept", Some(json!({ "elyId": ely_id }))).await)
}

#[tauri::command]
pub async fn social_friend_decline(app: AppHandle, ely_id: String) -> Value {
    let Some(ely_id) = clean_id(&ely_id) else {
        return invalid("Некорректный идентификатор игрока.");
    };
    wrap(economy::call(&app, "POST", "/social/friends/decline", Some(json!({ "elyId": ely_id }))).await)
}

/// Удалить из друзей (и отменить исходящую заявку — бэкенд стирает обе стороны).
#[tauri::command]
pub async fn social_friend_remove(app: AppHandle, ely_id: String) -> Value {
    let Some(ely_id) = clean_id(&ely_id) else {
        return invalid("Некорректный идентификатор игрока.");
    };
    wrap(economy::call(&app, "DELETE", &format!("/social/friends/{ely_id}"), None).await)
}

#[tauri::command]
pub async fn social_block_add(app: AppHandle, name: String) -> Value {
    let Some(name) = clean_name(&name) else {
        return invalid("Ник: 3–16 символов — латиница, цифры и _.");
    };
    wrap(economy::call(&app, "POST", "/social/blocks", Some(json!({ "name": name }))).await)
}

#[tauri::command]
pub async fn social_block_remove(app: AppHandle, ely_id: String) -> Value {
    let Some(ely_id) = clean_id(&ely_id) else {
        return invalid("Некорректный идентификатор игрока.");
    };
    wrap(economy::call(&app, "DELETE", &format!("/social/blocks/{ely_id}"), None).await)
}

// --- Кланы ---

/// Публичный список кланов (анонимам тоже можно; `joined` — для вошедших).
#[tauri::command]
pub async fn social_clans(app: AppHandle) -> Value {
    wrap(economy::call(&app, "GET", "/social/clans", None).await)
}

/// Мой клан + состав + входящие приглашения.
#[tauri::command]
pub async fn social_my_clan(app: AppHandle) -> Value {
    wrap(economy::call(&app, "GET", "/social/clans/mine", None).await)
}

#[tauri::command]
pub async fn social_clan_create(app: AppHandle, name: String, tag: String) -> Value {
    let name = name.trim();
    let tag = tag.trim();
    if name.len() < 3 || name.len() > 32 {
        return invalid("Название клана: от 3 до 32 символов.");
    }
    if tag.is_empty() || tag.len() > 6 {
        return invalid("Метка клана: 2–6 символов.");
    }
    wrap(
        economy::call(
            &app,
            "POST",
            "/social/clans/create",
            Some(json!({ "name": name, "tag": tag })),
        )
        .await,
    )
}

#[tauri::command]
pub async fn social_clan_invite(app: AppHandle, name: String) -> Value {
    let Some(name) = clean_name(&name) else {
        return invalid("Ник: 3–16 символов — латиница, цифры и _.");
    };
    wrap(economy::call(&app, "POST", "/social/clans/invite", Some(json!({ "name": name }))).await)
}

#[tauri::command]
pub async fn social_clan_accept(app: AppHandle) -> Value {
    wrap(economy::call(&app, "POST", "/social/clans/accept", Some(json!({}))).await)
}

#[tauri::command]
pub async fn social_clan_decline(app: AppHandle) -> Value {
    wrap(economy::call(&app, "POST", "/social/clans/decline", Some(json!({}))).await)
}

#[tauri::command]
pub async fn social_clan_leave(app: AppHandle) -> Value {
    wrap(economy::call(&app, "POST", "/social/clans/leave", Some(json!({}))).await)
}

#[tauri::command]
pub async fn social_clan_kick(app: AppHandle, ely_id: String) -> Value {
    let Some(ely_id) = clean_id(&ely_id) else {
        return invalid("Некорректный идентификатор игрока.");
    };
    wrap(economy::call(&app, "POST", "/social/clans/kick", Some(json!({ "elyId": ely_id }))).await)
}

/// ранг: 0 — боец, 1 — куратор (может приглашать/кикать).
#[tauri::command]
pub async fn social_clan_rank(app: AppHandle, ely_id: String, rank: i64) -> Value {
    let Some(ely_id) = clean_id(&ely_id) else {
        return invalid("Некорректный идентификатор игрока.");
    };
    if !(0..=1).contains(&rank) {
        return invalid("Ранг клана: 0 — боец, 1 — куратор.");
    }
    wrap(
        economy::call(
            &app,
            "POST",
            "/social/clans/rank",
            Some(json!({ "elyId": ely_id, "rank": rank })),
        )
        .await,
    )
}

// --- Чат ---

/// Сообщения комнаты `all`/`clan` с id больше `after` (до 100, по возрастанию).
#[tauri::command]
pub async fn social_chat_get(app: AppHandle, room: String, after: i64) -> Value {
    let Some(room) = clean_room(&room) else {
        return invalid("Комната: all или clan.");
    };
    let after = after.max(0);
    wrap(
        economy::call(
            &app,
            "GET",
            &format!("/social/chat?room={room}&after={after}"),
            None,
        )
        .await,
    )
}

/// Отправить сообщение (антифлуд бэкенда: не чаще 1 сообщения в 2 секунды).
#[tauri::command]
pub async fn social_chat_post(app: AppHandle, room: String, text: String) -> Value {
    let Some(room) = clean_room(&room) else {
        return invalid("Комната: all или clan.");
    };
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 300 {
        return invalid("Сообщение: от 1 до 300 символов.");
    }
    wrap(
        economy::call(
            &app,
            "POST",
            "/social/chat",
            Some(json!({ "room": room, "text": text })),
        )
        .await,
    )
}