//! Профили сборок (паки): список в `profiles.json`, каждый профиль — отдельный
//! инстанс `instances/<id>` со своей версией Minecraft, загрузчиком и памятью.
//! Официальные сборки FenixCraft создаются автоматически и не удаляются.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::core::config::{app_data_dir, load_config_inner, write_config};
use crate::core::instances;
use crate::security::integrity::is_safe_profile_id;

const PROFILES_FILE: &str = "profiles.json";
pub const LOADERS: [&str; 5] = ["vanilla", "fabric", "quilt", "forge", "neoforge"];
pub const OFFICIAL_IDS: [&str; 2] = ["fenix-1.21.1", "fenix-26.2"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct PackProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Версия Minecraft, например `1.21.1` или `26.2`.
    pub mc: String,
    /// vanilla | fabric | quilt | forge | neoforge.
    pub loader: String,
    /// Конкретная версия загрузчика; пусто — последняя подходящая.
    pub loader_version: String,
    /// Память профиля, МБ; 0 — использовать глобальную настройку.
    pub memory_mb: u32,
    /// local | official | modrinth | community.
    pub source: String,
    pub modrinth_project: String,
    pub modrinth_version: String,
    pub community_id: Option<i64>,
    pub icon_url: String,
    /// Идентификатор установленной версии в `versions/` (заполняется при установке).
    pub resolved_version: String,
    /// Установлена ли версия (вычисляется при выдаче списка).
    pub installed: bool,
    pub created_at: u64,
}

impl Default for PackProfile {
    fn default() -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            id: String::new(),
            name: String::new(),
            description: String::new(),
            mc: String::new(),
            loader: "vanilla".into(),
            loader_version: String::new(),
            memory_mb: 0,
            source: "local".into(),
            modrinth_project: String::new(),
            modrinth_version: String::new(),
            community_id: None,
            icon_url: String::new(),
            resolved_version: String::new(),
            installed: false,
            created_at: now,
        }
    }
}

fn profiles_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join(PROFILES_FILE))
}

fn default_profiles() -> Vec<PackProfile> {
    vec![
        PackProfile {
            id: "fenix-1.21.1".into(),
            name: "FenixCraft 1.21.1".into(),
            description: "Официальная сборка сервера: моды, конфиги, ресурс-паки и шейдеры".into(),
            mc: "1.21.1".into(),
            loader: "neoforge".into(),
            memory_mb: 4096,
            source: "official".into(),
            ..Default::default()
        },
        PackProfile {
            id: "fenix-26.2".into(),
            name: "FenixCraft 26.2".into(),
            description: "Официальная сборка для Minecraft 26.2: моды, конфиги, ресурс-паки и шейдеры".into(),
            mc: "26.2".into(),
            loader: "neoforge".into(),
            memory_mb: 4096,
            source: "official".into(),
            ..Default::default()
        },
    ]
}

fn sanitize(mut profile: PackProfile) -> PackProfile {
    profile.name = profile.name.trim().chars().take(64).collect();
    profile.description = profile.description.trim().chars().take(2000).collect();
    profile.mc = profile.mc.trim().to_string();
    profile.loader = profile.loader.trim().to_lowercase();
    if !LOADERS.contains(&profile.loader.as_str()) {
        profile.loader = "vanilla".into();
    }
    profile.loader_version = profile.loader_version.trim().to_string();
    profile.memory_mb = if profile.memory_mb == 0 {
        0
    } else {
        profile.memory_mb.clamp(512, 65536)
    };
    profile
}

fn version_json(game_dir: &str, version_id: &str) -> PathBuf {
    PathBuf::from(game_dir)
        .join("versions")
        .join(version_id)
        .join(format!("{version_id}.json"))
}

fn is_profile_installed(profile: &PackProfile, game_dir: &str) -> bool {
    if profile.resolved_version.is_empty() || !is_safe_profile_id(&profile.resolved_version) {
        return false;
    }
    version_json(game_dir, &profile.resolved_version).is_file()
}

/// Прочитать профили с диска; официальные сборки добавляются, если их нет.
pub fn load_profiles(app: &AppHandle) -> Vec<PackProfile> {
    let game_dir = load_config_inner(app).game_dir;
    let path = match profiles_path(app) {
        Ok(path) => path,
        Err(_) => return default_profiles(),
    };
    let mut profiles: Vec<PackProfile> = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<PackProfile>>(&text).ok())
        .unwrap_or_default();
    if profiles.is_empty() {
        profiles = default_profiles();
    }
    for builtin in default_profiles() {
        if !profiles.iter().any(|p| p.id == builtin.id) {
            profiles.insert(0, builtin);
        }
    }
    for profile in &mut profiles {
        profile.installed = is_profile_installed(profile, &game_dir);
    }
    profiles
}

pub fn save_profiles(app: &AppHandle, profiles: &[PackProfile]) -> Result<(), String> {
    let dir = app_data_dir(app)?;
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку данных: {err}"))?;
    let path = dir.join(PROFILES_FILE);
    let mut clean = profiles.to_vec();
    for profile in &mut clean {
        profile.installed = false;
    }
    let json = serde_json::to_string_pretty(&clean)
        .map_err(|err| format!("Не удалось сериализовать профили: {err}"))?;
    let tmp = dir.join("profiles.json.tmp");
    fs::write(&tmp, json).map_err(|err| format!("Не удалось записать профили: {err}"))?;
    fs::rename(&tmp, &path).map_err(|err| format!("Не удалось сохранить профили: {err}"))?;
    Ok(())
}

pub fn get_profile(app: &AppHandle, id: &str) -> Option<PackProfile> {
    load_profiles(app).into_iter().find(|p| p.id == id)
}

fn unique_slug(app: &AppHandle, name: &str) -> String {
    let base: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else if c.is_whitespace() || c == '-' || c == '_' {
                '-'
            } else {
                '\0'
            }
        })
        .filter(|c| *c != '\0')
        .collect();
    let mut slug: String = base
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        slug = "profile".into();
    }
    slug.truncate(48);
    let existing = load_profiles(app);
    let mut candidate = slug.clone();
    let mut n = 2;
    while existing.iter().any(|p| p.id == candidate) {
        candidate = format!("{slug}-{n}");
        n += 1;
    }
    candidate
}

pub fn next_slug(app: &AppHandle, name: &str) -> String {
    unique_slug(app, name)
}

pub fn insert_profile(app: &AppHandle, mut profile: PackProfile) -> Result<PackProfile, String> {
    profile = sanitize(profile);
    if profile.name.is_empty() {
        return Err("Введите название сборки".into());
    }
    if profile.mc.is_empty() || !profile.mc.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
        return Err("Укажите версию Minecraft (например, 1.21.1)".into());
    }
    if profile.id.trim().is_empty() {
        profile.id = unique_slug(app, &profile.name);
    }
    if !is_safe_profile_id(&profile.id) {
        return Err("Недопустимый идентификатор сборки".into());
    }
    let mut profiles = load_profiles(app);
    if profiles.iter().any(|p| p.id == profile.id) {
        return Err("Сборка с таким идентификатором уже существует".into());
    }
    profiles.push(profile.clone());
    save_profiles(app, &profiles)?;
    Ok(profile)
}

/// Создать локальный профиль и сделать его активным.
#[tauri::command]
pub fn create_profile(
    app: AppHandle,
    name: String,
    mc: String,
    loader: String,
    loader_version: Option<String>,
    description: Option<String>,
    memory_mb: Option<u32>,
) -> Result<PackProfile, String> {
    let profile = insert_profile(
        &app,
        PackProfile {
            id: unique_slug(&app, &name),
            name,
            mc,
            loader,
            loader_version: loader_version.unwrap_or_default(),
            description: description.unwrap_or_default(),
            memory_mb: memory_mb.unwrap_or(0),
            source: "local".into(),
            ..Default::default()
        },
    )?;
    select_profile(app, profile.id.clone())?;
    Ok(profile)
}

/// Обновить профиль (название, описание, память, версия загрузчика и т.п.).
#[tauri::command]
pub fn save_profile(app: AppHandle, profile: PackProfile) -> Result<PackProfile, String> {
    let profile = sanitize(profile);
    let mut profiles = load_profiles(&app);
    let Some(slot) = profiles.iter_mut().find(|p| p.id == profile.id) else {
        return Err("Сборка не найдена".into());
    };
    if profile.mc.is_empty() || profile.name.is_empty() {
        return Err("Название и версия Minecraft обязательны".into());
    }
    let installed = slot.installed;
    let mut saved = profile.clone();
    saved.id = slot.id.clone();
    saved.installed = installed;
    *slot = saved.clone();
    save_profiles(&app, &profiles)?;
    Ok(saved)
}

/// Удалить профиль и его папку инстанса. Официальные сборки удалять нельзя.
#[tauri::command]
pub fn delete_profile(app: AppHandle, id: String) -> Result<(), String> {
    let id = id.trim();
    if OFFICIAL_IDS.contains(&id) {
        return Err("Официальную сборку FenixCraft удалить нельзя".into());
    }
    let mut profiles = load_profiles(&app);
    let Some(pos) = profiles.iter().position(|p| p.id == id) else {
        return Err("Сборка не найдена".into());
    };
    profiles.remove(pos);
    save_profiles(&app, &profiles)?;
    let config = load_config_inner(&app);
    if config.build_id == id {
        if let Some(first) = profiles.first() {
            select_profile(app.clone(), first.id.clone())?;
        }
    }
    let root = PathBuf::from(&config.game_dir);
    if let Ok(dir) = instances::instance_dir(&root, id) {
        if dir.starts_with(root.join("instances")) {
            let _ = fs::remove_dir_all(dir);
        }
    }
    Ok(())
}

/// Сделать профиль активным (обновляет и `build_id` конфига для совместимости).
#[tauri::command]
pub fn select_profile(app: AppHandle, id: String) -> Result<(), String> {
    let profiles = load_profiles(&app);
    if !profiles.iter().any(|p| p.id == id) {
        return Err("Сборка не найдена".into());
    }
    let mut config = load_config_inner(&app);
    config.build_id = id;
    write_config(&app, config)?;
    Ok(())
}

/// Список профилей; если `profiles.json` ещё не создан — создаёт его.
#[tauri::command]
pub fn list_profiles(app: AppHandle) -> Result<Vec<PackProfile>, String> {
    let profiles = load_profiles(&app);
    if !profiles_path(&app)?.is_file() {
        save_profiles(&app, &profiles)?;
    }
    let config = load_config_inner(&app);
    if !profiles.iter().any(|p| p.id == config.build_id) {
        if let Some(first) = profiles.first() {
            select_profile(app.clone(), first.id.clone())?;
        }
    }
    Ok(profiles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loaders_are_known() {
        for loader in LOADERS {
            let mut p = PackProfile::default();
            p.loader = loader.into();
            assert_eq!(sanitize(p).loader, loader);
        }
        let mut p = PackProfile::default();
        p.loader = "evil".into();
        assert_eq!(sanitize(p).loader, "vanilla");
    }

    #[test]
    fn official_profiles_are_present_by_default() {
        let profiles = default_profiles();
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].id, "fenix-1.21.1");
        assert_eq!(profiles[0].loader, "neoforge");
        assert_eq!(profiles[1].mc, "26.2");
    }
}
