//! Ивенты: список, участие, работы/фото, голосование и итоги. Контракт
//! `/api/launcher/events...` с мягким фоллбеком на пустой список.

use serde_json::{json, Value};

use crate::net::backend;

async fn get(path: &str) -> Value {
    backend::get_or_fallback(path, &[]).await
}

async fn post(path: &str, body: Value) -> Result<Value, String> {
    backend::mutate("POST", path, Some(body)).await
}

#[tauri::command]
pub async fn events_list() -> Value {
    get("/events").await
}

#[tauri::command]
pub async fn event_join(id: i64, data: Option<Value>) -> Result<Value, String> {
    post(&format!("/events/{id}/join"), data.unwrap_or_else(|| json!({}))).await
}

#[tauri::command]
pub async fn event_leave(id: i64) -> Result<Value, String> {
    post(&format!("/events/{id}/leave"), json!({})).await
}

#[tauri::command]
pub async fn event_works(id: i64) -> Value {
    get(&format!("/events/{id}/works")).await
}

#[tauri::command]
pub async fn event_work(id: i64, entry: i64) -> Value {
    get(&format!("/events/{id}/works/{entry}")).await
}

#[tauri::command]
pub async fn event_photo(id: i64, data: Value) -> Result<Value, String> {
    post(&format!("/events/{id}/photo"), data).await
}

#[tauri::command]
pub async fn event_photo_delete(id: i64, n: u32) -> Result<Value, String> {
    post(&format!("/events/{id}/photo-delete"), json!({ "n": n })).await
}

#[tauri::command]
pub async fn event_vote(id: i64, entry: i64, on: bool) -> Result<Value, String> {
    post(&format!("/events/{id}/vote"), json!({ "entry": entry, "on": on })).await
}

#[tauri::command]
pub async fn event_seen(id: i64) -> Result<Value, String> {
    post(&format!("/events/{id}/seen"), json!({})).await
}

#[tauri::command]
pub async fn event_wins() -> Value {
    get("/events/wins").await
}
