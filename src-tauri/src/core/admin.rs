//! Админ-раздел: онлайн, объявления (notice), роли, admin_join и новости.
//! Контракт `/api/launcher/admin...`; роль проверяет сервер — лаунчер лишь
//! отправляет запрос и показывает ошибку, если прав недостаточно.

use serde_json::{json, Value};

use crate::net::backend;

async fn get(path: &str) -> Value {
    backend::get_or_fallback(path, &[]).await
}

async fn post(path: &str, body: Value) -> Result<Value, String> {
    backend::mutate("POST", path, Some(body)).await
}

#[tauri::command]
pub async fn admin_online() -> Value {
    get("/admin/online").await
}

#[tauri::command]
pub async fn admin_notices() -> Value {
    get("/admin/notices").await
}

#[tauri::command]
pub async fn notice_save(data: Value) -> Result<Value, String> {
    post("/admin/notices", data).await
}

#[tauri::command]
pub async fn notice_remove(id: i64) -> Result<Value, String> {
    backend::mutate("DELETE", &format!("/admin/notices/{id}"), None).await
}

#[tauri::command]
pub async fn admin_roles() -> Value {
    get("/admin/roles").await
}

#[tauri::command]
pub async fn admin_role_set(name: String, roles: Vec<String>) -> Result<Value, String> {
    post(
        "/admin/roles",
        json!({ "name": name.trim(), "roles": roles }),
    )
    .await
}

#[tauri::command]
pub async fn admin_join(code: String) -> Result<Value, String> {
    post("/admin/join", json!({ "code": code.trim() })).await
}

#[tauri::command]
pub async fn admin_news_save(data: Value) -> Result<Value, String> {
    post("/admin/news", data).await
}

#[tauri::command]
pub async fn admin_news_delete(id: i64) -> Result<Value, String> {
    backend::mutate("DELETE", &format!("/admin/news/{id}"), None).await
}
