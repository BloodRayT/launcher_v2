//! Соцсеть лаунчера: друзья, presence, клан, чат, комнаты, кейсы, монеты,
//! магазин, профиль, скины и обмен токеном для игры. REST-контракт Texel
//! `/api/launcher/...`; пока раздел не развёрнут на бекенде, чтение отдаёт
//! `available: false`, а действия возвращают понятную ошибку.

use serde_json::{json, Value};

use crate::net::backend::{self, urlencoding};

async fn get(path: &str) -> Value {
    backend::get_or_fallback(path, &[]).await
}

async fn post(path: &str, body: Value) -> Result<Value, String> {
    backend::mutate("POST", path, Some(body)).await
}

fn safe_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.len() > 48
        || trimmed
            .chars()
            .any(|c| c.is_control() || c == '/' || c == '\\' || c == '?' || c == '#' || c == '%')
    {
        return Err("Некорректное имя игрока".into());
    }
    Ok(urlencoding(trimmed))
}

// --- Профиль и presence ---

#[tauri::command]
pub async fn social_me() -> Value {
    get("/me").await
}

#[tauri::command]
pub async fn social_presence(status: String, detail: Option<String>, invisible: Option<bool>) -> Result<Value, String> {
    post(
        "/presence",
        json!({
            "status": status.chars().take(32).collect::<String>(),
            "detail": detail.unwrap_or_default().chars().take(200).collect::<String>(),
            "invisible": invisible.unwrap_or(false),
        }),
    )
    .await
}

#[tauri::command]
pub async fn profile_get(name: String) -> Value {
    match safe_name(&name) {
        Ok(encoded) => get(&format!("/profile/{encoded}")).await,
        Err(err) => json!({"success": false, "error": err}),
    }
}

#[tauri::command]
pub async fn profile_save(data: Value) -> Result<Value, String> {
    backend::mutate("PUT", "/profile", Some(data)).await
}

#[tauri::command]
pub async fn avatar_upload(png_base64: String) -> Result<Value, String> {
    post("/avatar", json!({ "png": png_base64 })).await
}

#[tauri::command]
pub async fn avatar_delete() -> Result<Value, String> {
    backend::mutate("DELETE", "/avatar", None).await
}

#[tauri::command]
pub fn avatar_url(name: String, version: u64) -> String {
    format!(
        "{}/avatar/{}?v={}",
        crate::net::api::backend_base(),
        urlencoding(name.trim()),
        version
    )
}

#[tauri::command]
pub fn pack_icon_url(id: i64, version: u64) -> String {
    format!(
        "{}/modpacks/{id}/icon?v={version}",
        crate::net::api::backend_base()
    )
}

// --- Друзья ---

#[tauri::command]
pub async fn friends_list() -> Value {
    get("/friends").await
}

#[tauri::command]
pub async fn friend_request(name: String) -> Result<Value, String> {
    post("/friends/request", json!({ "name": name.trim() })).await
}

#[tauri::command]
pub async fn friend_accept(name: String) -> Result<Value, String> {
    post("/friends/accept", json!({ "name": name.trim() })).await
}

#[tauri::command]
pub async fn friend_decline(name: String) -> Result<Value, String> {
    post("/friends/decline", json!({ "name": name.trim() })).await
}

#[tauri::command]
pub async fn friend_remove(name: String) -> Result<Value, String> {
    post("/friends/remove", json!({ "name": name.trim() })).await
}

#[tauri::command]
pub async fn friend_block(name: String) -> Result<Value, String> {
    post("/friends/block", json!({ "name": name.trim() })).await
}

#[tauri::command]
pub async fn friend_unblock(name: String) -> Result<Value, String> {
    post("/friends/unblock", json!({ "name": name.trim() })).await
}

// --- Клан ---

#[tauri::command]
pub async fn clan_get() -> Value {
    get("/clan").await
}

#[tauri::command]
pub async fn clan_action(action: String, data: Option<Value>) -> Result<Value, String> {
    let action = action.trim();
    if action.is_empty()
        || action.len() > 32
        || !action.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("Недопустимое действие клана".into());
    }
    post(&format!("/clan/{action}"), data.unwrap_or_else(|| json!({}))).await
}

#[tauri::command]
pub async fn clan_create(name: String, tag: Option<String>) -> Result<Value, String> {
    post(
        "/clan/create",
        json!({
            "name": name.trim().chars().take(32).collect::<String>(),
            "tag": tag.unwrap_or_default().chars().take(6).collect::<String>(),
        }),
    )
    .await
}

// --- Чат и комнаты ---

#[tauri::command]
pub async fn chat_get(room: String, since: Option<String>) -> Value {
    backend::get_or_fallback(
        "/chat",
        &[
            ("room", room.trim().to_string()),
            ("v", since.unwrap_or_default()),
        ],
    )
    .await
}

#[tauri::command]
pub async fn chat_send(room: String, text: String) -> Result<Value, String> {
    post(
        "/chat",
        json!({
            "room": room.trim(),
            "text": text.trim().chars().take(1000).collect::<String>(),
        }),
    )
    .await
}

#[tauri::command]
pub async fn chat_delete(message_id: i64) -> Result<Value, String> {
    post("/chat/delete", json!({ "id": message_id })).await
}

#[tauri::command]
pub async fn rooms_list() -> Value {
    get("/rooms").await
}

#[tauri::command]
pub async fn room_create(name: String, mc: String, loader: String, mods: Option<Vec<String>>) -> Result<Value, String> {
    post(
        "/rooms",
        json!({ "name": name.trim(), "mc": mc.trim(), "loader": loader.trim(), "mods": mods.unwrap_or_default() }),
    )
    .await
}

#[tauri::command]
pub async fn room_invite(code: String, name: String) -> Result<Value, String> {
    let code = safe_name(&code)?;
    post(&format!("/rooms/{code}/invite"), json!({ "name": name.trim() })).await
}

#[tauri::command]
pub async fn room_alive(code: String) -> Result<Value, String> {
    let code = safe_name(&code)?;
    post(&format!("/rooms/{code}/alive"), json!({})).await
}

// --- Монеты, магазин, кейсы ---

#[tauri::command]
pub async fn coins_get() -> Value {
    get("/coins").await
}

#[tauri::command]
pub async fn coins_daily() -> Result<Value, String> {
    post("/coins/daily", json!({})).await
}

#[tauri::command]
pub async fn shop_get() -> Value {
    get("/shop").await
}

#[tauri::command]
pub async fn shop_buy(kind: String, key: String) -> Result<Value, String> {
    post("/shop/buy", json!({ "kind": kind.trim(), "key": key.trim() })).await
}

#[tauri::command]
pub async fn shop_shield() -> Result<Value, String> {
    post("/shop/shield", json!({})).await
}

#[tauri::command]
pub async fn cases_list() -> Value {
    get("/cases").await
}

#[tauri::command]
pub async fn cases_buy() -> Result<Value, String> {
    post("/cases/buy", json!({})).await
}

#[tauri::command]
pub async fn cases_open() -> Result<Value, String> {
    post("/cases/open", json!({})).await
}

// --- Игровой токен и скины ---

#[tauri::command]
pub async fn game_token(name: String) -> Result<Value, String> {
    post("/game/token", json!({ "name": name.trim() })).await
}

#[tauri::command]
pub async fn yggdrasil_meta() -> Value {
    match backend::call("GET", "/yggdrasil/", None, 10).await {
        Ok(resp) if !resp.unsupported && resp.status < 400 => resp.body,
        Ok(resp) => resp.body,
        Err(err) => json!({"success": false, "error": err}),
    }
}

#[tauri::command]
pub async fn skin_mine() -> Value {
    get("/me/skin").await
}

#[tauri::command]
pub async fn skin_library() -> Value {
    get("/me/skins").await
}

#[tauri::command]
pub async fn skin_wear(skin_id: i64) -> Result<Value, String> {
    backend::mutate("PUT", "/skin", Some(json!({ "id": skin_id }))).await
}

#[tauri::command]
pub async fn skin_remove() -> Result<Value, String> {
    backend::mutate("DELETE", "/skin", None).await
}

/// Базовый адрес бекенда для прямых запросов изображений (аватары, иконки).
#[tauri::command]
pub fn backend_base_url() -> String {
    crate::net::api::backend_base()
}
