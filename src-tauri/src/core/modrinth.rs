//! Modrinth: поиск проектов, версии, установка модов/шейдеров/ресурс-паков
//! в инстанс профиля с зависимостями, проверкой SHA-1 и авто-подбором
//! обязательных модов для шейдеров (Iris/Oculus + Sodium/Embeddium).

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::core::config::load_config_inner;
use crate::core::instances;
use crate::core::profiles;
use crate::core::progress::Reporter;
use crate::net::api;
use crate::net::backend::urlencoding;
use crate::net::download::{download_to_file, DownloadState, Hash};
use crate::security::integrity::safe_join;

pub const API: &str = "https://api.modrinth.com/v2";
const MAX_JSON_BYTES: usize = 8 * 1024 * 1024;
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_DEPTH: usize = 12;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthSearchResult {
    pub hits: Vec<Value>,
    pub total: u64,
    pub offset: u64,
    pub limit: u64,
}

async fn get_json(
    client: &reqwest::Client,
    url: &str,
    state: &DownloadState,
) -> Result<Value, String> {
    let bytes = crate::net::download::fetch_bytes(client, url, MAX_JSON_BYTES, state).await?;
    serde_json::from_slice(&bytes).map_err(|err| format!("Некорректный ответ Modrinth: {err}"))
}

/// Собрать параметр `facets` для поиска Modrinth: JSON-массив массивов строк,
/// например `[["project_type:modpack"],["versions:1.21.1"]]`.
/// Плоский `["project_type:modpack"]` Modrinth отвергает с HTTP 400.
fn search_facets(kind: &str, mc_version: Option<&str>, loader: Option<&str>) -> String {
    let mut facets: Vec<String> = vec![format!("[\"project_type:{kind}\"]")];
    if let Some(mc) = mc_version.map(str::trim).filter(|v| !v.is_empty()) {
        facets.push(format!("[\"versions:{mc}\"]"));
    }
    if kind == "mod" {
        if let Some(loader) = loader.map(str::trim).filter(|v| !v.is_empty()) {
            facets.push(format!("[\"categories:{}\"]", loader.to_lowercase()));
        }
    }
    format!("[{}]", facets.join(","))
}

/// Поиск проектов Modrinth с фасетами по типу, версии Minecraft и загрузчику.
#[tauri::command]
pub async fn search_modrinth(
    query: String,
    project_type: Option<String>,
    mc_version: Option<String>,
    loader: Option<String>,
    offset: Option<u32>,
    limit: Option<u32>,
) -> Result<ModrinthSearchResult, String> {
    let kind = project_type.unwrap_or_else(|| "mod".into());
    let offset = offset.unwrap_or(0).min(1000);
    let limit = limit.unwrap_or(20).clamp(1, 50);
    let url = format!(
        "{API}/search?query={}&facets={}&offset={offset}&limit={limit}",
        urlencoding(query.trim()),
        urlencoding(&search_facets(
            &kind,
            mc_version.as_deref(),
            loader.as_deref()
        ))
    );
    let state = DownloadState::default();
    let client = api::client(Duration::from_secs(20))?;
    let data = get_json(&client, &url, &state).await?;
    let hits = data["hits"].as_array().cloned().unwrap_or_default();
    Ok(ModrinthSearchResult {
        hits,
        total: data["total_hits"].as_u64().unwrap_or(0),
        offset: data["offset"].as_u64().unwrap_or(0),
        limit: data["limit"].as_u64().unwrap_or(limit as u64),
    })
}

/// Проект Modrinth по slug/id.
#[tauri::command]
pub async fn get_modrinth_project(project_id: String) -> Result<Value, String> {
    let id = project_id.trim();
    validate_project_id(id)?;
    let state = DownloadState::default();
    let client = api::client(Duration::from_secs(20))?;
    get_json(&client, &format!("{API}/project/{id}"), &state).await
}

/// Версии проекта под версию Minecraft и загрузчик.
#[tauri::command]
pub async fn get_modrinth_versions(
    project_id: String,
    mc_version: Option<String>,
    loader: Option<String>,
) -> Result<Vec<Value>, String> {
    let id = project_id.trim();
    validate_project_id(id)?;
    let mut url = format!("{API}/project/{id}/version");
    let mut parts: Vec<String> = Vec::new();
    if let Some(mc) = mc_version.filter(|v| !v.trim().is_empty()) {
        parts.push(format!("game_versions=[\"{}\"]", mc.trim()));
    }
    if let Some(loader) = loader.filter(|v| !v.trim().is_empty()) {
        parts.push(format!("loaders=[\"{}\"]", loader.trim().to_lowercase()));
    }
    if !parts.is_empty() {
        url.push('?');
        url.push_str(&parts.join("&"));
    }
    let state = DownloadState::default();
    let client = api::client(Duration::from_secs(20))?;
    let data = get_json(&client, &url, &state).await?;
    Ok(data.as_array().cloned().unwrap_or_default())
}

pub fn validate_project_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 96
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(format!("Недопустимый идентификатор проекта Modrinth: {id}"));
    }
    Ok(())
}

fn validate_filename(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 200
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.chars().any(|c| c == '\0' || c == '"' || c == ':' || c == '*' || c == '?' || c == '<' || c == '>' || c == '|')
    {
        return Err(format!("Недопустимое имя файла: {name}"));
    }
    Ok(())
}

pub(crate) fn allowed_modrinth_url(url: &str) -> bool {
    let parsed = match reqwest::Url::parse(url) {
        Ok(parsed) => parsed,
        Err(_) => return false,
    };
    if parsed.scheme() != "https" {
        return false;
    }
    parsed
        .host_str()
        .is_some_and(|host| host == "cdn.modrinth.com" || host == "api.modrinth.com")
}

pub fn folder_for_project_type(project_type: &str) -> &'static str {
    match project_type {
        "shader" => "shaderpacks",
        "resourcepack" => "resourcepacks",
        _ => "mods",
    }
}

fn dependency_mods(loader: &str, project_type: &str) -> Vec<&'static str> {
    if project_type != "shader" {
        return Vec::new();
    }
    match loader {
        "fabric" | "quilt" => vec!["iris", "sodium"],
        "forge" | "neoforge" => vec!["oculus", "embeddium"],
        _ => vec!["iris", "sodium"],
    }
}

struct Installer {
    client: reqwest::Client,
    instance_dir: PathBuf,
    mc: String,
    loader: String,
    state: Arc<DownloadState>,
    rep: Reporter,
    installed: BTreeSet<String>,
    visited: HashSet<String>,
}

impl Installer {
    async fn install_one(
        &mut self,
        project_id: &str,
        version_id: Option<String>,
        depth: usize,
    ) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err("Слишком глубокая цепочка зависимостей Modrinth".into());
        }
        validate_project_id(project_id)?;
        let key = format!("{project_id}@{}", version_id.as_deref().unwrap_or("latest"));
        if !self.visited.insert(key) {
            return Ok(());
        }
        let project = get_json(&self.client, &format!("{API}/project/{project_id}"), &self.state).await?;
        let slug = project["slug"].as_str().unwrap_or(project_id).to_string();
        let title = project["title"].as_str().unwrap_or(&slug).to_string();
        let project_type = project["project_type"].as_str().unwrap_or("mod").to_string();

        let version = if let Some(vid) = version_id.as_deref().filter(|v| !v.is_empty()) {
            validate_project_id(vid)?;
            get_json(&self.client, &format!("{API}/version/{vid}"), &self.state).await?
        } else {
            let mut url = format!("{API}/project/{project_id}/version");
            let mut parts: Vec<String> = Vec::new();
            if !self.mc.is_empty() {
                parts.push(format!("game_versions=[\"{}\"]", self.mc));
            }
            if project_type == "mod" && !self.loader.is_empty() && self.loader != "vanilla" {
                parts.push(format!("loaders=[\"{}\"]", self.loader));
            }
            if !parts.is_empty() {
                url.push('?');
                url.push_str(&parts.join("&"));
            }
            let list = get_json(&self.client, &url, &self.state).await?;
            list.as_array()
                .and_then(|items| items.first().cloned())
                .ok_or_else(|| format!("У «{title}» нет версии для Minecraft {} ({})", self.mc, self.loader))?
        };

        let folder = folder_for_project_type(&project_type);
        let files = version["files"].as_array().cloned().unwrap_or_default();
        let primary = files
            .iter()
            .find(|f| f["primary"].as_bool() == Some(true))
            .or_else(|| files.first())
            .cloned()
            .ok_or_else(|| format!("У версии «{title}» нет файлов"))?;
        let file_url = primary["url"].as_str().unwrap_or_default();
        let filename = primary["filename"].as_str().unwrap_or_default();
        validate_filename(filename)?;
        if !allowed_modrinth_url(file_url) {
            return Err(format!("Подозрительная ссылка на файл Modrinth для «{title}»"));
        }
        let size = primary["size"].as_u64().unwrap_or(0);
        if size > MAX_FILE_BYTES {
            return Err(format!("Файл «{filename}» больше 256 МБ"));
        }
        let sha1 = primary["hashes"]["sha1"].as_str().unwrap_or_default().to_string();
        let dest = safe_join(&self.instance_dir.join(folder), filename)
            .ok_or_else(|| format!("Недопустимый путь файла: {folder}/{filename}"))?;
        self.rep.info(
            40,
            format!("Modrinth: {} → {folder}/{filename}", title),
        );
        let hash = if sha1.is_empty() { None } else { Some(Hash::Sha1(sha1)) };
        download_to_file(
            &self.client,
            file_url,
            &dest,
            hash.as_ref(),
            MAX_FILE_BYTES,
            &self.state,
        )
        .await?;
        self.installed.insert(format!("{folder}/{filename}"));

        // Зависимости модов.
        if project_type == "mod" {
            for dep in version["dependencies"].as_array().into_iter().flatten() {
                if dep["dependency_type"].as_str() != Some("required") {
                    continue;
                }
                if let Some(dep_pid) = dep["project_id"].as_str().filter(|s| !s.is_empty()) {
                    let dep_vid = dep["version_id"].as_str().map(str::to_string);
                    Box::pin(self.install_one(dep_pid, dep_vid, depth + 1)).await?;
                }
            }
        }
        Ok(())
    }
}

fn profile_context(app: &AppHandle, profile_id: &str) -> Result<(PathBuf, PathBuf, String, String), String> {
    let profile = profiles::get_profile(app, profile_id)
        .ok_or_else(|| "Сборка не найдена".to_string())?;
    let config = load_config_inner(app);
    let root = PathBuf::from(&config.game_dir);
    let instance = instances::prepare_instance(&root, &profile.id)?;
    Ok((instance, root, profile.mc, profile.loader))
}

/// Установить проект Modrinth (и его обязательные зависимости) в инстанс профиля.
#[tauri::command]
pub async fn install_modrinth(
    app: AppHandle,
    profile_id: String,
    project_id: String,
    version_id: Option<String>,
    state: State<'_, Arc<DownloadState>>,
) -> Result<Vec<String>, String> {
    state.reset();
    let (instance_dir, _root, mc, loader) = profile_context(&app, profile_id.trim())?;
    let rep = Reporter::new(app.clone());
    let mut installer = Installer {
        client: api::client(Duration::from_secs(300))?,
        instance_dir,
        mc: mc.clone(),
        loader: loader.clone(),
        state: state.inner().clone(),
        rep: rep.clone(),
        installed: BTreeSet::new(),
        visited: HashSet::new(),
    };
    let result: Result<(), String> = async {
        let project = get_json(
            &installer.client,
            &format!("{API}/project/{}", project_id.trim()),
            &DownloadState::default(),
        )
        .await?;
        let project_type = project["project_type"].as_str().unwrap_or("mod");
        installer
            .install_one(project_id.trim(), version_id.clone(), 0)
            .await?;
        // Шейдеры требуют Iris/Oculus + Sodium/Embeddium.
        for slug in dependency_mods(&loader, project_type) {
            let _ = Box::pin(installer.install_one(slug, None, 1)).await;
        }
        Ok(())
    }
    .await;
    match result {
        Ok(()) => {
            let files: Vec<String> = installer.installed.iter().cloned().collect();
            rep.done(format!("Modrinth: установлено файлов — {}", files.len()));
            Ok(files)
        }
        Err(err) => {
            rep.fail(err.clone());
            Err(err)
        }
    }
}

/// Установленные файлы в инстансе профиля (моды, шейдеры, ресурс-паки).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledFile {
    pub name: String,
    pub kind: String,
    pub size: u64,
}

#[tauri::command]
pub fn list_installed_modrinth(app: AppHandle, profile_id: String) -> Result<Vec<InstalledFile>, String> {
    let (instance_dir, _root, _mc, _loader) = profile_context(&app, profile_id.trim())?;
    let mut out = Vec::new();
    for (folder, kind) in [("mods", "mod"), ("shaderpacks", "shader"), ("resourcepacks", "resourcepack")] {
        let dir = instance_dir.join(folder);
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if !name.ends_with(".jar") && !name.ends_with(".zip") {
                continue;
            }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            out.push(InstalledFile {
                name: name.to_string(),
                kind: kind.into(),
                size,
            });
        }
    }
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.name.cmp(&b.name)));
    Ok(out)
}

/// Удалить установленный файл из инстанса профиля.
#[tauri::command]
pub fn remove_installed_file(
    app: AppHandle,
    profile_id: String,
    kind: String,
    name: String,
) -> Result<(), String> {
    validate_filename(&name)?;
    let (instance_dir, _root, _mc, _loader) = profile_context(&app, profile_id.trim())?;
    let folder = match kind.as_str() {
        "shader" => "shaderpacks",
        "resourcepack" => "resourcepacks",
        _ => "mods",
    };
    let path = safe_join(&instance_dir.join(folder), &name)
        .ok_or_else(|| "Недопустимое имя файла".to_string())?;
    if path.is_file() {
        fs::remove_file(&path).map_err(|err| format!("Не удалось удалить файл: {err}"))?;
    }
    Ok(())
}

/// Добавить локальный jar/zip в папку инстанса (мод, шейдер, ресурс-пак).
#[tauri::command]
pub fn add_local_content(
    app: AppHandle,
    profile_id: String,
    source_path: String,
    kind: String,
) -> Result<String, String> {
    let source = PathBuf::from(source_path.trim());
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Некорректный путь к файлу".to_string())?
        .to_string();
    validate_filename(&name)?;
    let meta = fs::metadata(&source).map_err(|err| format!("Файл не найден: {err}"))?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return Err("Файл слишком большой или не является файлом".into());
    }
    // Проверяем, что это zip/jar архив.
    let file = fs::File::open(&source).map_err(|err| format!("Не удалось открыть файл: {err}"))?;
    drop(zip::ZipArchive::new(file).map_err(|_| "Файл не является jar/zip архивом".to_string())?);
    let (instance_dir, _root, _mc, _loader) = profile_context(&app, profile_id.trim())?;
    let folder = match kind.as_str() {
        "shader" => "shaderpacks",
        "resourcepack" => "resourcepacks",
        _ => "mods",
    };
    let dest_dir = instance_dir.join(folder);
    fs::create_dir_all(&dest_dir).map_err(|err| format!("Не удалось создать папку: {err}"))?;
    let dest = dest_dir.join(&name);
    fs::copy(&source, &dest).map_err(|err| format!("Не удалось скопировать файл: {err}"))?;
    Ok(format!("{folder}/{name}"))
}

/// Открыть папку инстанса профиля в проводнике.
#[tauri::command]
pub fn open_instance_dir(app: AppHandle, profile_id: String) -> Result<String, String> {
    use tauri_plugin_opener::OpenerExt;
    let (instance_dir, _root, _mc, _loader) = profile_context(&app, profile_id.trim())?;
    fs::create_dir_all(&instance_dir).ok();
    app.opener()
        .open_path(instance_dir.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|err| format!("Не удалось открыть папку: {err}"))?;
    Ok(instance_dir.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_ids_and_filenames_are_validated() {
        assert!(validate_project_id("sodium").is_ok());
        assert!(validate_project_id("AANobbMI").is_ok());
        assert!(validate_project_id("../x").is_err());
        assert!(validate_project_id("").is_err());
        assert!(validate_filename("sodium-fabric-0.6.jar").is_ok());
        assert!(validate_filename("../evil.jar").is_err());
        assert!(validate_filename("a/b.jar").is_err());
    }

    #[test]
    fn only_modrinth_cdn_urls_are_allowed() {
        assert!(allowed_modrinth_url("https://cdn.modrinth.com/data/AANobbMI/versions/abc/sodium.jar"));
        assert!(!allowed_modrinth_url("http://cdn.modrinth.com/x.jar"));
        assert!(!allowed_modrinth_url("https://evil.example/x.jar"));
        assert!(!allowed_modrinth_url("https://cdn.modrinth.com.evil.example/x.jar"));
    }

    #[test]
    fn shader_mod_dependencies_pick_loader_specific() {
        assert_eq!(dependency_mods("fabric", "shader"), vec!["iris", "sodium"]);
        assert_eq!(dependency_mods("neoforge", "shader"), vec!["oculus", "embeddium"]);
        assert!(dependency_mods("fabric", "mod").is_empty());
    }

    #[test]
    fn search_facets_is_a_nested_json_array() {
        // Modrinth требует массив массивов; плоский список даёт HTTP 400.
        assert_eq!(
            search_facets("modpack", None, None),
            "[[\"project_type:modpack\"]]"
        );
        assert_eq!(
            search_facets("mod", Some("1.21.1"), Some("NeoForge")),
            "[[\"project_type:mod\"],[\"versions:1.21.1\"],[\"categories:neoforge\"]]"
        );
    }

    /// Живой запрос к Modrinth (запускать: cargo test live_ -- --ignored).
    #[test]
    #[ignore]
    fn live_search_mrpack_returns_hits() {
        let result = tauri::async_runtime::block_on(search_modrinth(
            String::new(),
            Some("modpack".into()),
            None,
            None,
            Some(0),
            Some(18),
        ));
        match result {
            Ok(data) => {
                eprintln!("live search: total={} hits={}", data.total, data.hits.len());
                assert!(!data.hits.is_empty());
            }
            Err(err) => panic!("live search failed: {err}"),
        }
    }
}
