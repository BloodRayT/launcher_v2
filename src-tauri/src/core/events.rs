//! Ивенты FenixCraft: список активных ивентов, участие и история призов.
//!
//! Контракт `/api/launcher/events...` (бекенд fenixcraft.ru). Список публичен,
//! но принимает личность — тогда в карточках появляется флаг `joined`;
//! join/leave/wins требуют личность (JWT Ely.by или X-Offline-Nick), поэтому
//! запросы идут через [`crate::core::economy::call`].
//!
//! Ошибки отдаются фронту JSON-ом: `{"available": false, ...}` — сервер
//! недоступен; `{"success": false, "error": ..., "status": n}` — сервер
//! ответил ошибкой (нет профиля, ивент завершён и т.п.).

use serde_json::{json, Value};
use tauri::AppHandle;

use crate::core::economy;

/// Активные ивенты: карточки с картинкой, текстом и наградой.
/// При недоступности бэкенда — пустой список (мягкий фоллбек).
#[tauri::command]
pub async fn events_list(app: AppHandle) -> Value {
    match economy::call(&app, "GET", "/events", None).await {
        Ok(body) => body,
        Err(_) => json!({ "available": false, "events": [] }),
    }
}

/// Записаться в ивент. Нужен созданный профиль: бэкенд ответит пояснением,
/// если игрок ещё не запускался в лаунчере.
#[tauri::command]
pub async fn event_join(app: AppHandle, id: i64) -> Value {
    match economy::call(&app, "POST", &format!("/events/{id}/join"), Some(json!({}))).await {
        Ok(body) => body,
        Err(err) => err,
    }
}

/// Отменить запись в ивент (история выданных призов сохраняется).
#[tauri::command]
pub async fn event_leave(app: AppHandle, id: i64) -> Value {
    match economy::call(&app, "POST", &format!("/events/{id}/leave"), Some(json!({}))).await {
        Ok(body) => body,
        Err(err) => err,
    }
}

/// История призов игрока: что админ выдал за выполненные ивенты.
#[tauri::command]
pub async fn event_wins(app: AppHandle) -> Value {
    match economy::call(&app, "GET", "/events/wins", None).await {
        Ok(body) => body,
        Err(_) => json!({ "available": false, "wins": [] }),
    }
}