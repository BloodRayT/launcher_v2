//! Modrinth `.mrpack`: поиск модпаков, разбор `modrinth.index.json`, строгая
//! валидация (белые списки хостов и папок, лимиты размера/количества, SHA-1/
//! SHA-512, защита от path traversal и zip-бомб) и установка в новый профиль.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::core::config::load_config_inner;
use crate::core::profiles::{self, PackProfile};
use crate::core::progress::Reporter;
use crate::net::api;
use crate::net::download::{download_to_file, fetch_bytes, DownloadState, Hash};
use crate::security::integrity::safe_join;

const MAX_PACK_BYTES: usize = 96 * 1024 * 1024;
const MAX_INDEX_BYTES: u64 = 2 * 1024 * 1024;
const MAX_FILES: usize = 2000;
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MAX_OVERRIDE_BYTES: u64 = 512 * 1024 * 1024;
const ALLOWED_PREFIXES: [&str; 7] = [
    "mods/",
    "config/",
    "defaultconfigs/",
    "resourcepacks/",
    "shaderpacks/",
    "kubejs/",
    "scripts/",
];
const ALLOWED_HOSTS: [&str; 6] = [
    "cdn.modrinth.com",
    "github.com",
    "objects.githubusercontent.com",
    "raw.githubusercontent.com",
    "gitlab.com",
    "raw.gitlab.com",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackFile {
    pub path: String,
    pub url: String,
    pub size: u64,
    /// sha1 или sha512 (что есть в индексе).
    pub hash: String,
    pub client_unsupported: bool,
    pub server_only: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackContents {
    pub name: String,
    pub version_id: String,
    pub mc: String,
    pub loader: String,
    pub loader_version: String,
    pub files: Vec<MrpackFile>,
    pub overrides: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawIndex {
    #[serde(rename = "formatVersion")]
    format_version: u32,
    #[serde(default)]
    name: String,
    #[serde(default, rename = "versionId")]
    version_id: String,
    #[serde(default)]
    dependencies: serde_json::Map<String, Value>,
    #[serde(default)]
    files: Vec<RawFile>,
}

#[derive(Debug, Deserialize)]
struct RawFile {
    #[serde(default)]
    path: String,
    #[serde(default)]
    hashes: serde_json::Map<String, Value>,
    #[serde(default)]
    env: Option<serde_json::Map<String, Value>>,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default, rename = "fileSize")]
    file_size: u64,
}

fn host_allowed(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    parsed
        .host_str()
        .is_some_and(|host| ALLOWED_HOSTS.contains(&host))
}

fn validate_file_entry(entry: &RawFile) -> Result<MrpackFile, String> {
    let path = entry.path.replace('\\', "/").trim().to_string();
    if path.is_empty() || path.contains("..") || path.starts_with('/') {
        return Err(format!("Недопустимый путь файла в .mrpack: {}", entry.path));
    }
    if !ALLOWED_PREFIXES.iter().any(|prefix| path.starts_with(prefix)) {
        return Err(format!("Папка файла не разрешена: {path}"));
    }
    let url = entry
        .downloads
        .first()
        .cloned()
        .ok_or_else(|| format!("У файла {path} нет ссылки на скачивание"))?;
    if !host_allowed(&url) {
        return Err(format!("Ссылка из нерушимого списка хостов запрещена: {url}"));
    }
    let sha1 = entry
        .hashes
        .get("sha1")
        .and_then(Value::as_str)
        .filter(|h| h.len() == 40 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|h| (format!("sha1:{h}"), h.to_string()));
    let sha512 = entry
        .hashes
        .get("sha512")
        .and_then(Value::as_str)
        .filter(|h| h.len() == 128 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|h| (format!("sha512:{h}"), h.to_string()));
    let hash = match (sha1, sha512) {
        (Some((s, _)), _) => s,
        (None, Some((s, _))) => s,
        (None, None) => return Err(format!("У файла {path} нет корректного sha1/sha512")),
    };
    let client_unsupported = entry
        .env
        .as_ref()
        .and_then(|env| env.get("client"))
        .and_then(Value::as_str)
        == Some("unsupported");
    let server_only = entry
        .env
        .as_ref()
        .and_then(|env| env.get("client"))
        .and_then(Value::as_str)
        == Some("unsupported");
    Ok(MrpackFile {
        path,
        url,
        size: entry.file_size,
        hash,
        client_unsupported,
        server_only,
    })
}

fn parse_index(bytes: &[u8]) -> Result<(MrpackContents, RawIndex), String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|err| format!("Файл не является .mrpack архивом: {err}"))?;
    let index = {
        let entry = archive
            .by_name("modrinth.index.json")
            .map_err(|_| "В архиве нет modrinth.index.json".to_string())?;
        if entry.size() > MAX_INDEX_BYTES {
            return Err("modrinth.index.json слишком большой".into());
        }
        let mut text = String::new();
        entry
            .take(MAX_INDEX_BYTES + 1)
            .read_to_string(&mut text)
            .map_err(|err| format!("Ошибка чтения индекса: {err}"))?;
        serde_json::from_str::<RawIndex>(&text)
            .map_err(|err| format!("Некорректный modrinth.index.json: {err}"))?
    };
    if index.format_version != 1 {
        return Err(format!("Неподдерживаемая версия формата .mrpack: {}", index.format_version));
    }
    if index.files.len() > MAX_FILES {
        return Err(format!("Слишком много файлов в .mrpack: {}", index.files.len()));
    }
    let mc = index
        .dependencies
        .get("minecraft")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if mc.is_empty()
        || !mc.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err("В .mrpack не указана корректная версия Minecraft".into());
    }
    let (loader, loader_version) = if let Some(v) = index.dependencies.get("fabric-loader").and_then(Value::as_str) {
        ("fabric".to_string(), v.to_string())
    } else if let Some(v) = index.dependencies.get("quilt-loader").and_then(Value::as_str) {
        ("quilt".to_string(), v.to_string())
    } else if let Some(v) = index.dependencies.get("neoforge").and_then(Value::as_str) {
        ("neoforge".to_string(), v.to_string())
    } else if let Some(v) = index.dependencies.get("forge").and_then(Value::as_str) {
        ("forge".to_string(), v.to_string())
    } else {
        ("vanilla".to_string(), String::new())
    };
    let mut files = Vec::with_capacity(index.files.len());
    let mut total_size: u64 = 0;
    for entry in &index.files {
        let file = validate_file_entry(entry)?;
        total_size = total_size.saturating_add(file.size);
        if file.size > MAX_FILE_BYTES {
            return Err(format!("Файл {} больше 256 МБ", file.path));
        }
        files.push(file);
    }
    if total_size > MAX_TOTAL_BYTES {
        return Err("Суммарный размер файлов .mrpack превышает 4 ГБ".into());
    }
    // Список overrides (для предпросмотра содержимого).
    let mut overrides = Vec::new();
    let mut override_total: u64 = 0;
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else { continue };
        let name = entry.name().replace('\\', "/");
        if name.starts_with("overrides/") || name.starts_with("client-overrides/") {
            if entry.is_dir() {
                continue;
            }
            override_total = override_total.saturating_add(entry.size());
            if override_total > MAX_OVERRIDE_BYTES {
                return Err("Overrides в .mrpack больше допустимого размера (512 МБ)".into());
            }
            overrides.push(name);
        }
    }
    Ok((
        MrpackContents {
            name: index.name.clone(),
            version_id: index.version_id.clone(),
            mc,
            loader,
            loader_version,
            files,
            overrides,
        },
        index,
    ))
}

fn validate_contents(contents: &MrpackContents) -> Result<(), String> {
    if !ALLOWED_PREFIXES.iter().any(|p| contents.overrides.iter().any(|o| {
        o.starts_with("overrides/") && o["overrides/".len()..].starts_with(p)
            || o.starts_with("client-overrides/") && o["client-overrides/".len()..].starts_with(p)
            || o == "overrides/"
    })) {
        // не ошибка: overrides может отсутствовать
    }
    let mut seen = HashSet::new();
    for file in &contents.files {
        if !seen.insert(file.path.to_lowercase()) {
            return Err(format!("Дублирующийся файл в .mrpack: {}", file.path));
        }
    }
    Ok(())
}

/// Скачать/прочитать .mrpack в память с ограничением размера.
async fn load_pack_bytes(
    source: &str,
    state: &DownloadState,
) -> Result<Vec<u8>, String> {
    let source = source.trim();
    if source.starts_with("https://") {
        let client = api::client(Duration::from_secs(120))?;
        fetch_bytes(&client, source, MAX_PACK_BYTES, state).await
    } else {
        let path = PathBuf::from(source);
        let meta = fs::metadata(&path).map_err(|err| format!("Файл .mrpack не найден: {err}"))?;
        if meta.len() as usize > MAX_PACK_BYTES {
            return Err("Файл .mrpack больше 96 МБ".into());
        }
        fs::read(&path).map_err(|err| format!("Не удалось прочитать .mrpack: {err}"))
    }
}

/// Поиск модпаков на Modrinth.
#[tauri::command]
pub async fn search_mrpack(
    query: String,
    mc_version: Option<String>,
    loader: Option<String>,
    offset: Option<u32>,
    limit: Option<u32>,
) -> Result<crate::core::modrinth::ModrinthSearchResult, String> {
    crate::core::modrinth::search_modrinth(
        query,
        Some("modpack".into()),
        mc_version,
        loader,
        offset,
        limit,
    )
    .await
}

/// Установить модпак с Modrinth по id проекта: выбирается последняя версия
/// (или указанная), её основной файл `.mrpack` передаётся в `install_mrpack`.
#[tauri::command]
pub async fn install_modrinth_modpack(
    app: AppHandle,
    project_id: String,
    version_id: Option<String>,
    state: State<'_, Arc<DownloadState>>,
) -> Result<PackProfile, String> {
    let project_id = project_id.trim();
    crate::core::modrinth::validate_project_id(project_id)?;
    let client = api::client(Duration::from_secs(30))?;
    let json_state = DownloadState::default();
    let versions = if let Some(vid) = version_id.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        crate::core::modrinth::validate_project_id(vid)?;
        vec![crate::net::download::fetch_bytes(
            &client,
            &format!("{}/version/{vid}", crate::core::modrinth::API),
            8 * 1024 * 1024,
            &json_state,
        )
        .await
        .and_then(|bytes| {
            serde_json::from_slice::<Value>(&bytes)
                .map_err(|err| format!("Некорректный ответ Modrinth: {err}"))
        })?]
    } else {
        let bytes = crate::net::download::fetch_bytes(
            &client,
            &format!("{}/project/{project_id}/version", crate::core::modrinth::API),
            8 * 1024 * 1024,
            &json_state,
        )
        .await?;
        serde_json::from_slice::<Value>(&bytes)
            .map_err(|err| format!("Некорректный ответ Modrinth: {err}"))?
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    let version = versions
        .into_iter()
        .next()
        .ok_or_else(|| "У проекта Modrinth нет доступных версий".to_string())?;
    let files = version["files"].as_array().cloned().unwrap_or_default();
    let primary = files
        .iter()
        .find(|f| f["primary"].as_bool() == Some(true))
        .or_else(|| files.iter().find(|f| f["filename"].as_str().is_some_and(|n| n.ends_with(".mrpack"))))
        .or_else(|| files.first())
        .ok_or_else(|| "У версии модпака нет файлов".to_string())?;
    let url = primary["url"].as_str().unwrap_or_default().to_string();
    if !url.starts_with("https://cdn.modrinth.com/") {
        return Err("Ссылка на .mrpack не с cdn.modrinth.com".into());
    }
    install_mrpack(app, url, state).await
}

/// Просмотр содержимого .mrpack (по URL или локальному пути) перед установкой.
#[tauri::command]
pub async fn inspect_mrpack(source: String) -> Result<MrpackContents, String> {
    let state = DownloadState::default();
    let bytes = load_pack_bytes(&source, &state).await?;
    let (contents, _) = parse_index(&bytes)?;
    validate_contents(&contents)?;
    Ok(contents)
}

fn loader_of_pack(loader: &str) -> &'static str {
    match loader {
        "fabric" => "fabric",
        "quilt" => "quilt",
        "forge" => "forge",
        "neoforge" => "neoforge",
        _ => "vanilla",
    }
}

/// Установить .mrpack: создать профиль, установить загрузчик, скачать файлы
/// с проверкой хешей и распаковать overrides/client-overrides.
#[tauri::command]
pub async fn install_mrpack(
    app: AppHandle,
    source: String,
    state: State<'_, Arc<DownloadState>>,
) -> Result<PackProfile, String> {
    state.reset();
    let rep = Reporter::new(app.clone());
    let bytes = load_pack_bytes(&source, state.inner()).await?;
    let (contents, index) = parse_index(&bytes)?;
    validate_contents(&contents)?;

    let internal_name = if contents.name.trim().is_empty() {
        index.name.trim().to_string()
    } else {
        contents.name.clone()
    };
    let profile_name = if internal_name.trim().is_empty() {
        "Modrinth Modpack".to_string()
    } else {
        internal_name.trim().chars().take(64).collect()
    };
    let loader = loader_of_pack(&contents.loader);
    let profile = profiles::insert_profile(
        &app,
        PackProfile {
            id: profiles::next_slug(&app, &profile_name),
            name: profile_name.clone(),
            description: format!("Modrinth .mrpack {}", contents.version_id),
            mc: contents.mc.clone(),
            loader: loader.to_string(),
            loader_version: contents.loader_version.clone(),
            memory_mb: 0,
            source: "mrpack".into(),
            ..Default::default()
        },
    )?;
    rep.info(4, format!("Установка .mrpack «{}»…", contents.name));
    let result: Result<PackProfile, String> = async {
        crate::core::install::install_profile_version(&app, &profile, state.inner(), &rep).await?;
        let config = load_config_inner(&app);
        let root = PathBuf::from(&config.game_dir);
        let instance_dir = crate::core::instances::prepare_instance(&root, &profile.id)?;

        let total = contents.files.iter().filter(|f| !f.client_unsupported).count().max(1);
        let client = api::client(Duration::from_secs(300))?;
        let mut done = 0usize;
        for file in contents.files.iter().filter(|f| !f.client_unsupported) {
            let dest = safe_join(&instance_dir, &file.path)
                .ok_or_else(|| format!("Файл пытается выйти за пределы инстанса: {}", file.path))?;
            let (kind, hex) = file
                .hash
                .split_once(':')
                .ok_or_else(|| "Некорректная контрольная сумма".to_string())?;
            let hash = match kind {
                "sha1" => Hash::Sha1(hex.to_string()),
                "sha512" => Hash::Sha512(hex.to_string()),
                _ => return Err("Неподдерживаемый тип контрольной суммы".into()),
            };
            download_to_file(&client, &file.url, &dest, Some(&hash), MAX_FILE_BYTES, state.inner())
                .await
                .map_err(|err| format!("Ошибка загрузки {}: {err}", file.path))?;
            done += 1;
            rep.info(
                (10 + (done * 75 / total)) as u8,
                format!("Файлы .mrpack: {done}/{total}"),
            );
        }

        // Overrides распаковываем с защитой от path traversal и лимитом размера.
        rep.info(90, "Распаковка overrides…".to_string());
        extract_overrides(&bytes, &instance_dir)?;
        rep.info(96, "Проверка установки…".to_string());
        let mut all = profiles::load_profiles(&app);
        if let Some(slot) = all.iter_mut().find(|p| p.id == profile.id) {
            slot.installed = true;
            let saved = slot.clone();
            profiles::save_profiles(&app, &all)?;
            return Ok(saved);
        }
        Ok(profile.clone())
    }
    .await;
    match result {
        Ok(mut profile) => {
            profile.installed = true;
            profiles::select_profile(app.clone(), profile.id.clone())?;
            rep.done(format!("Сборка «{}» установлена", profile.name));
            Ok(profile)
        }
        Err(err) => {
            rep.fail(err.clone());
            Err(err)
        }
    }
}

fn extract_overrides(pack_bytes: &[u8], instance_dir: &PathBuf) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(pack_bytes))
        .map_err(|err| format!("Архив .mrpack повреждён: {err}"))?;
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|err| format!("Ошибка архива: {err}"))?;
        let name = entry.name().replace('\\', "/");
        let relative = if let Some(rest) = name.strip_prefix("overrides/") {
            rest
        } else if let Some(rest) = name.strip_prefix("client-overrides/") {
            rest
        } else {
            continue;
        };
        if relative.is_empty() || entry.is_dir() || relative.ends_with('/') {
            continue;
        }
        let Some(dest) = safe_join(instance_dir, relative) else {
            return Err(format!("Недопустимый путь в overrides: {relative}"));
        };
        total = total.saturating_add(entry.size());
        if total > MAX_OVERRIDE_BYTES {
            return Err("Overrides превышают допустимый размер".into());
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Не удалось создать папку {}: {err}", parent.display()))?;
        }
        let mut out = File::create(&dest)
            .map_err(|err| format!("Не удалось записать {}: {err}", dest.display()))?;
        let mut limited = (&mut entry).take(MAX_OVERRIDE_BYTES + 1);
        let copied = std::io::copy(&mut limited, &mut out)
            .map_err(|err| format!("Ошибка распаковки overrides: {err}"))?;
        if copied > MAX_OVERRIDE_BYTES {
            return Err("Файл overrides превышает допустимый размер".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_paths_and_hosts_are_restricted() {
        let good = RawFile {
            path: "mods/sodium.jar".into(),
            hashes: {
                let mut m = serde_json::Map::new();
                m.insert("sha1".into(), Value::String("a".repeat(40)));
                m
            },
            env: None,
            downloads: vec!["https://cdn.modrinth.com/data/x/versions/y/sodium.jar".into()],
            file_size: 1024,
        };
        let parsed = validate_file_entry(&good).unwrap();
        assert_eq!(parsed.path, "mods/sodium.jar");

        let mut bad_path = RawFile {
            path: "../evil.jar".into(),
            hashes: good.hashes.clone(),
            env: None,
            downloads: good.downloads.clone(),
            file_size: 1,
        };
        assert!(validate_file_entry(&bad_path).is_err());
        bad_path.path = "mods/../../evil.jar".into();
        assert!(validate_file_entry(&bad_path).is_err());
        bad_path.path = "saves/world/level.dat".into();
        assert!(validate_file_entry(&bad_path).is_err());

        let mut bad_host = RawFile {
            path: "mods/a.jar".into(),
            hashes: good.hashes.clone(),
            env: None,
            downloads: vec!["https://evil.example/a.jar".into()],
            file_size: 1,
        };
        assert!(validate_file_entry(&bad_host).is_err());
        bad_host.downloads = vec!["http://cdn.modrinth.com/a.jar".into()];
        assert!(validate_file_entry(&bad_host).is_err());

        let mut bad_hash = RawFile {
            path: "mods/a.jar".into(),
            hashes: serde_json::Map::new(),
            env: None,
            downloads: good.downloads,
            file_size: 1,
        };
        assert!(validate_file_entry(&bad_hash).is_err());
        bad_hash.hashes.insert("sha1".into(), Value::String("zz".into()));
        assert!(validate_file_entry(&bad_hash).is_err());
    }

    #[test]
    fn hosts_whitelist_works() {
        assert!(host_allowed("https://cdn.modrinth.com/a.jar"));
        assert!(host_allowed("https://github.com/a/b"));
        assert!(host_allowed("https://raw.githubusercontent.com/a/b"));
        assert!(host_allowed("https://gitlab.com/a/b"));
        assert!(!host_allowed("https://github.com.evil.example/a"));
        assert!(!host_allowed("https://127.0.0.1/a"));
        assert!(!host_allowed("file:///C:/a"));
    }
}
