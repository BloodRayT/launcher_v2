//! Сборки сообщества: каталог `/api/modpacks`, публикация, установка и отзывы.
//! Пока бекенд не развёртывает раздел, каталог возвращает пустой список с
//! `available: false`, а изменяющие команды объясняют, что сервер не поддерживает.

use std::sync::Arc;

use serde_json::{json, Value};
use tauri::{AppHandle, State};

use crate::core::profiles::{self, PackProfile};
use crate::net::backend;
use crate::net::download::DownloadState;

/// Каталог сборок сообщества.
#[tauri::command]
pub async fn list_community_packs(query: Option<String>, mc_version: Option<String>) -> Value {
    let params = [
        ("q", query.unwrap_or_default()),
        ("mc", mc_version.unwrap_or_default()),
    ];
    let mut body = backend::get_or_fallback("/modpacks", &params).await;
    if body.get("available").is_none() {
        if let Some(map) = body.as_object_mut() {
            map.entry("available").or_insert(Value::Bool(true));
        }
    }
    body
}

/// Одна сборка сообщества по id.
#[tauri::command]
pub async fn get_community_pack(id: i64) -> Value {
    backend::get_or_fallback(&format!("/modpacks/{id}"), &[]).await
}

fn text_field<'a>(value: &'a Value, keys: &[&str]) -> &'a str {
    for key in keys {
        if let Some(text) = value.get(*key).and_then(Value::as_str) {
            if !text.trim().is_empty() {
                return text.trim();
            }
        }
    }
    ""
}

/// Установить сборку сообщества в новый профиль.
#[tauri::command]
pub async fn install_community_pack(
    app: AppHandle,
    id: i64,
    state: State<'_, Arc<DownloadState>>,
) -> Result<PackProfile, String> {
    let pack = get_community_pack(id).await;
    if pack.get("unsupported").and_then(Value::as_bool) == Some(true) || pack.is_null() {
        return Err("Каталог сборок сообщества пока не подключён на сервере".into());
    }
    let name = text_field(&pack, &["name", "title"]);
    let name = if name.is_empty() {
        format!("Сборка сообщества #{id}")
    } else {
        name.chars().take(64).collect::<String>()
    };
    let mrpack_url = text_field(&pack, &["mrpack_url", "mrpackUrl", "pack_url", "file_url"]);
    if !mrpack_url.is_empty() {
        return crate::core::mrpack::install_mrpack(app, mrpack_url.to_string(), state).await;
    }
    let mc = text_field(&pack, &["mc", "mc_version", "minecraft", "version"]).to_string();
    if mc.is_empty() {
        return Err("У сборки сообщества не указана версия Minecraft".into());
    }
    let loader = text_field(&pack, &["loader", "mod_loader"]).to_string();
    let loader_version = text_field(&pack, &["loader_version", "loaderVersion"]).to_string();
    let description = text_field(&pack, &["description", "desc"]).chars().take(2000).collect();
    let profile = profiles::insert_profile(
        &app,
        PackProfile {
            id: profiles::next_slug(&app, &name),
            name,
            description,
            mc,
            loader: if loader.is_empty() { "vanilla".into() } else { loader },
            loader_version,
            source: "community".into(),
            community_id: Some(id),
            icon_url: text_field(&pack, &["icon_url", "icon"]).to_string(),
            ..Default::default()
        },
    )?;
    let rep = crate::core::progress::Reporter::new(app.clone());
    match crate::core::install::install_profile_version(&app, &profile, state.inner(), &rep).await {
        Ok(_) => {
            rep.done(format!("Сборка «{}» установлена", profile.name));
            let mut saved = profile.clone();
            saved.installed = true;
            let _ = profiles::select_profile(app, saved.id.clone());
            Ok(saved)
        }
        Err(err) => {
            rep.fail(err.clone());
            Err(err)
        }
    }
}

/// Опубликовать локальный профиль в каталоге сообщества.
#[tauri::command]
pub async fn publish_community_pack(
    app: AppHandle,
    profile_id: String,
    description: Option<String>,
) -> Result<Value, String> {
    let profile = profiles::get_profile(&app, profile_id.trim())
        .ok_or_else(|| "Сборка не найдена".to_string())?;
    let body = json!({
        "name": profile.name,
        "description": description
            .filter(|d| !d.trim().is_empty())
            .unwrap_or(profile.description),
        "mc": profile.mc,
        "loader": profile.loader,
        "loader_version": profile.loader_version,
        "version": profile.resolved_version,
        "memory_mb": profile.memory_mb,
    });
    backend::mutate("POST", "/modpacks", Some(body)).await
}

/// Отзыв/оценка сборки сообщества.
#[tauri::command]
pub async fn rate_community_pack(id: i64, rating: u8, review: Option<String>) -> Result<Value, String> {
    let body = json!({
        "rating": rating.clamp(1, 5),
        "review": review.unwrap_or_default().chars().take(2000).collect::<String>(),
    });
    backend::mutate("POST", &format!("/modpacks/{id}/reviews"), Some(body)).await
}
