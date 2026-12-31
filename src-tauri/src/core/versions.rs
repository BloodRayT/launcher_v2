//! Загрузка Minecraft: манифест версий Mojang, версия, клиент, библиотеки,
//! нативы и ассеты с проверкой SHA-1. Здесь же — чтение и слияние цепочки
//! `inheritsFrom` (ваниль + загрузчик).

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, State};
use tokio::sync::Semaphore;

use crate::core::progress::Reporter;
use crate::java::manager::required_java_for_mc;
use crate::launch::progress::LaunchStatus;
use crate::net::api;
use crate::net::download::{download_to_file, fetch_bytes, is_cancelled_error, Hash};

pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const LIBRARIES_URL: &str = "https://libraries.minecraft.net/";
pub const ASSETS_URL: &str = "https://resources.download.minecraft.net/";
const MANIFEST_MAX: usize = 8 * 1024 * 1024;
const VERSION_JSON_MAX: usize = 4 * 1024 * 1024;
const CLIENT_JAR_MAX: u64 = 256 * 1024 * 1024;
const LIBRARY_MAX: u64 = 128 * 1024 * 1024;
const ASSET_INDEX_MAX: u64 = 64 * 1024 * 1024;
const ASSET_MAX: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSummary {
    pub id: String,
    pub kind: String,
    pub release_time: String,
}

pub fn current_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

pub fn current_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86" => "x86",
        "aarch64" => "arm64",
        _ => "x86_64",
    }
}

/// Набор фич для вычисления rules. По умолчанию все выключены.
pub fn default_features() -> BTreeMap<String, bool> {
    let mut map = BTreeMap::new();
    for key in [
        "is_demo_user",
        "has_custom_resolution",
        "has_quick_plays_support",
        "is_quick_play_singleplayer",
        "is_quick_play_multiplayer",
        "is_quick_play_realms",
    ] {
        map.insert(key.to_string(), false);
    }
    map
}

fn rule_matches(rule: &Value, features: &BTreeMap<String, bool>) -> bool {
    if let Some(os) = rule.get("os") {
        if let Some(name) = os.get("name").and_then(Value::as_str) {
            if name != current_os() {
                return false;
            }
        }
        if let Some(arch) = os.get("arch").and_then(Value::as_str) {
            let actual = current_arch();
            let ok = match arch {
                "x86" => actual == "x86",
                "x86_64" | "x64" => actual == "x86_64",
                "arm64" | "aarch64" => actual == "arm64",
                _ => true,
            };
            if !ok {
                return false;
            }
        }
    }
    if let Some(required) = rule.get("features").and_then(Value::as_object) {
        for (key, value) in required {
            let want = value.as_bool().unwrap_or(false);
            let actual = *features.get(key).unwrap_or(&false);
            if want != actual {
                return false;
            }
        }
    }
    true
}

/// Проверить, разрешён ли элемент правилами rules (с учётом фич).
pub fn rules_allow(rules: Option<&Value>, features: &BTreeMap<String, bool>) -> bool {
    let Some(array) = rules.and_then(Value::as_array) else {
        return true;
    };
    if array.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in array {
        if rule_matches(rule, features) {
            allowed = rule.get("action").and_then(Value::as_str).unwrap_or("allow") == "allow";
        }
    }
    allowed
}

/// Скачать манифест версий (с кэшем на диске при недоступности сети).
pub async fn fetch_manifest(
    game_dir: &Path,
    state: &Arc<crate::net::download::DownloadState>,
) -> Result<Value, String> {
    let dir = game_dir.join("versions");
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку versions: {err}"))?;
    let cache = dir.join("version_manifest_v2.json");
    let client = api::client(Duration::from_secs(20))?;
    let fresh = fetch_bytes(&client, VERSION_MANIFEST_URL, MANIFEST_MAX, state).await;
    let body = match fresh {
        Ok(bytes) => {
            let tmp = cache.with_extension("json.tmp");
            if fs::write(&tmp, &bytes).is_ok() {
                let _ = fs::rename(&tmp, &cache);
            }
            bytes
        }
        Err(err) => {
            if is_cancelled_error(&err) {
                return Err(err);
            }
            fs::read(&cache).map_err(|_| format!("Манифест версий недоступен: {err}"))?
        }
    };
    serde_json::from_slice::<Value>(&body)
        .map_err(|err| format!("Некорректный манифест версий: {err}"))
}

/// Список версий Minecraft для выпадающего списка в UI.
#[tauri::command]
pub async fn list_mc_versions(
    app: AppHandle,
    state: State<'_, Arc<crate::net::download::DownloadState>>,
) -> Result<Vec<VersionSummary>, String> {
    let config = crate::core::config::load_config_inner(&app);
    let manifest = fetch_manifest(Path::new(&config.game_dir), state.inner()).await?;
    let mut out = Vec::new();
    if let Some(versions) = manifest["versions"].as_array() {
        for item in versions {
            let Some(id) = item["id"].as_str() else { continue };
            out.push(VersionSummary {
                id: id.to_string(),
                kind: item["type"].as_str().unwrap_or("release").to_string(),
                release_time: item["releaseTime"].as_str().unwrap_or_default().to_string(),
            });
        }
    }
    Ok(out)
}

fn manifest_entry(manifest: &Value, id: &str) -> Option<(String, String)> {
    manifest["versions"].as_array()?.iter().find_map(|item| {
        if item["id"].as_str() == Some(id) {
            Some((
                item["url"].as_str()?.to_string(),
                item["sha1"].as_str().unwrap_or_default().to_string(),
            ))
        } else {
            None
        }
    })
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path)
        .map_err(|err| format!("Не удалось прочитать {}: {err}", path.display()))?;
    serde_json::from_str(&text).map_err(|err| format!("Некорректный JSON {}: {err}", path.display()))
}

/// Скачать JSON версии (или прочитать уже скачанный загрузчиком).
pub async fn ensure_version_json(
    game_dir: &Path,
    id: &str,
    state: &Arc<crate::net::download::DownloadState>,
) -> Result<Value, String> {
    let dir = game_dir.join("versions").join(id);
    let path = dir.join(format!("{id}.json"));
    if path.is_file() {
        return read_json(&path);
    }
    let manifest = fetch_manifest(game_dir, state).await?;
    let Some((url, sha1)) = manifest_entry(&manifest, id) else {
        return Err(format!("Версия Minecraft {id} не найдена в манифесте"));
    };
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку версии: {err}"))?;
    let client = api::client(Duration::from_secs(60))?;
    let hash = Hash::Sha1(sha1);
    download_to_file(&client, &url, &path, Some(&hash), VERSION_JSON_MAX as u64, state).await?;
    read_json(&path)
}

/// Скачать zip и распаковать в папку (с защитой от выхода за её пределы).
pub fn extract_zip(zip_path: &Path, dest: &Path, skip_prefix: Option<&str>, max_total: u64) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|err| format!("Не удалось открыть архив: {err}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| format!("Некорректный архив: {err}"))?;
    fs::create_dir_all(dest).map_err(|err| format!("Не удалось создать папку распаковки: {err}"))?;
    let mut total: u64 = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|err| format!("Ошибка архива: {err}"))?;
        let name = entry.name().replace('\\', "/");
        if let Some(prefix) = skip_prefix {
            if name.starts_with(prefix) {
                continue;
            }
        }
        if name.ends_with('/') || entry.is_dir() {
            continue;
        }
        let Some(out_path) = crate::security::integrity::safe_join(dest, &name) else {
            continue;
        };
        total = total.saturating_add(entry.size());
        if total > max_total {
            return Err("Архив больше допустимого размера".into());
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|err| format!("Не удалось создать папку: {err}"))?;
        }
        let mut out = File::create(&out_path)
            .map_err(|err| format!("Не удалось записать {}: {err}", out_path.display()))?;
        io::copy(&mut entry, &mut out).map_err(|err| format!("Ошибка распаковки: {err}"))?;
    }
    Ok(())
}

/// Распаковать tar.gz в папку (Temurin JRE и .app-бандлы на Linux/macOS).
pub fn extract_tar_gz(archive_path: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(archive_path).map_err(|err| format!("Не удалось открыть архив: {err}"))?;
    fs::create_dir_all(dest).map_err(|err| format!("Не удалось создать папку распаковки: {err}"))?;
    let decoder = flate2::read::GzDecoder::new(io::BufReader::new(file));
    let mut archive = tar::Archive::new(decoder);
    archive
        .unpack(dest)
        .map_err(|err| format!("Не удалось распаковать архив: {err}"))?;
    Ok(())
}

#[derive(Debug)]
struct DownloadJob {
    dest: PathBuf,
    url: String,
    hash: Hash,
    max: u64,
}

/// Скачать список файлов параллельно с проверкой сумм и прогрессом.
async fn run_jobs(
    jobs: Vec<DownloadJob>,
    concurrency: usize,
    state: &Arc<crate::net::download::DownloadState>,
    label: &str,
    rep: &Reporter,
    status: LaunchStatus,
    base_pct: u8,
    span_pct: u8,
) -> Result<(), String> {
    if jobs.is_empty() {
        return Ok(());
    }
    let total = jobs.len();
    let done = Arc::new(AtomicUsize::new(0));
    let client = api::client(Duration::from_secs(120))?;
    let sem = Arc::new(Semaphore::new(concurrency.max(1)));
    let mut set = tokio::task::JoinSet::new();
    for job in jobs {
        let sem = sem.clone();
        let client = client.clone();
        let state = state.clone();
        let done = done.clone();
        set.spawn(async move {
            let _permit = sem.acquire_owned().await.map_err(|_| "Очередь загрузки закрыта".to_string())?;
            download_to_file(&client, &job.url, &job.dest, Some(&job.hash), job.max, &state).await?;
            let current = done.fetch_add(1, Ordering::SeqCst) + 1;
            Ok::<(usize, usize), String>((current, total))
        });
    }
    let mut first_error: Option<String> = None;
    let mut last_pct = 0u8;
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok((current, total))) => {
                let pct = base_pct + ((current as u32 * span_pct as u32) / total.max(1) as u32) as u8;
                if pct != last_pct || current == total {
                    last_pct = pct;
                    rep.launch(status.clone(), pct, format!("{label}: {current}/{total}"));
                }
            }
            Ok(Err(err)) => {
                if first_error.is_none() {
                    first_error = Some(err);
                }
                if state.is_cancelled() {
                    break;
                }
            }
            Err(err) => {
                if first_error.is_none() {
                    first_error = Some(format!("Задача загрузки упала: {err}"));
                }
            }
        }
    }
    if let Some(err) = first_error {
        return Err(err);
    }
    if state.is_cancelled() {
        return Err(crate::net::download::CANCELLED.to_string());
    }
    Ok(())
}

/// Артефакт библиотеки: новый формат Mojang (`downloads.artifact`) или старый (`artifact`).
fn lib_artifact(lib: &Value) -> Option<&Value> {
    lib.get("downloads")
        .and_then(|downloads| downloads.get("artifact"))
        .or_else(|| lib.get("artifact"))
        .filter(|artifact| artifact.is_object())
}

/// Нативы чужой ОС или архитектуры не нужны: их не скачиваем и не кладём в classpath
/// (в 1.19+ нативы идут отдельными записями без правила по архитектуре, как в v1).
fn is_wrong_native_arch(rel_path: &str, os: &str) -> bool {
    let lower = rel_path.to_lowercase();
    let foreign_os = (os != "osx"
        && (lower.contains("java-objc-bridge")
            || lower.contains("natives-macos")
            || lower.contains("natives-osx")))
        || (os != "linux" && lower.contains("natives-linux"))
        || (os != "windows" && lower.contains("natives-windows"));
    let foreign_arch = cfg!(target_arch = "x86_64")
        && (lower.contains("arm64")
            || lower.contains("aarch64")
            || lower.contains("natives-windows-x86")
            || lower.contains("natives-linux-arm"));
    foreign_os || foreign_arch
}

/// Установить ванильную версию Minecraft (клиент, библиотеки, нативы, ассеты).
/// Возвращает требуемую мажорную версию Java.
pub async fn ensure_vanilla(
    game_dir: &Path,
    id: &str,
    rep: &Reporter,
    state: &Arc<crate::net::download::DownloadState>,
) -> Result<u8, String> {
    rep.launch(LaunchStatus::Preparing, 3, format!("Чтение манифеста версий для {id}…"));
    let version_json = ensure_version_json(game_dir, id, state).await?;
    let version_dir = game_dir.join("versions").join(id);
    fs::create_dir_all(&version_dir).map_err(|err| format!("Не удалось создать папку версии: {err}"))?;

    // Клиентский jar.
    let client_jar = &version_json["downloads"]["client"];
    if let Some(url) = client_jar["url"].as_str() {
        let dest = version_dir.join(format!("{id}.jar"));
        let sha1 = client_jar["sha1"].as_str().unwrap_or_default().to_string();
        if !dest.is_file() || !Hash::Sha1(sha1.clone()).matches_file(&dest) {
            rep.launch(LaunchStatus::Downloading, 6, "Скачивание клиента Minecraft…");
            let client = api::client(Duration::from_secs(300))?;
            download_to_file(&client, url, &dest, Some(&Hash::Sha1(sha1)), CLIENT_JAR_MAX, state).await?;
        }
    }

    let features = default_features();
    let mut jobs: Vec<DownloadJob> = Vec::new();
    let mut native_archives: Vec<(PathBuf, PathBuf)> = Vec::new();
    let natives_dir = version_dir.join("natives");
    let libraries_dir = game_dir.join("libraries");

    if let Some(libs) = version_json["libraries"].as_array() {
        for lib in libs {
            if !rules_allow(lib.get("rules"), &features) {
                continue;
            }
            if let Some(artifact) = lib_artifact(lib) {
                if let Some(url) = artifact["url"].as_str() {
                    if !url.is_empty() {
                        if let Some(path) = artifact["path"].as_str() {
                            if !is_wrong_native_arch(path, current_os()) {
                                let Some(dest) = crate::security::integrity::safe_join(&libraries_dir, path) else {
                                    return Err(format!("Недопустимый путь библиотеки: {path}"));
                                };
                                // Нативы нового формата (jar с "-natives-") распаковать перед запуском.
                                if path.contains("natives-") {
                                    native_archives.push((dest.clone(), natives_dir.clone()));
                                }
                                jobs.push(DownloadJob {
                                    dest,
                                    url: url.to_string(),
                                    hash: Hash::Sha1(artifact["sha1"].as_str().unwrap_or_default().to_string()),
                                    max: LIBRARY_MAX,
                                });
                            }
                        }
                    }
                }
            }
            if let Some(natives) = lib.get("natives") {
                let key = native_classifier(natives);
                if let Some(classifier) = key {
                    if let Some(info) = lib.get("downloads").and_then(|d| d.get("classifiers")).and_then(|c| c.get(&classifier)) {
                        if let (Some(path), Some(url)) = (info["path"].as_str(), info["url"].as_str()) {
                            if !url.is_empty() {
                                let Some(dest) = crate::security::integrity::safe_join(&libraries_dir, path) else {
                                    continue;
                                };
                                jobs.push(DownloadJob {
                                    dest: dest.clone(),
                                    url: url.to_string(),
                                    hash: Hash::Sha1(info["sha1"].as_str().unwrap_or_default().to_string()),
                                    max: LIBRARY_MAX,
                                });
                                native_archives.push((dest, natives_dir.clone()));
                            }
                        }
                    }
                }
            }
        }
    }

    if !jobs.is_empty() {
        rep.launch(LaunchStatus::Downloading, 8, format!("Загрузка библиотек ({})…", jobs.len()));
    }
    run_jobs(jobs, 8, state, "Библиотеки", rep, LaunchStatus::Downloading, 8, 17).await?;

    // Распаковка нативов.
    for (archive, dest) in native_archives {
        if archive.is_file() {
            let dest = dest.clone();
            let archive = archive.clone();
            tokio::task::spawn_blocking(move || extract_zip(&archive, &dest, Some("META-INF/"), 256 * 1024 * 1024))
                .await
                .map_err(|err| format!("Распаковка нативов не завершилась: {err}"))??;
        }
    }

    // Ассеты.
    if let Some(asset_index) = version_json.get("assetIndex").filter(|a| a.is_object()) {
        let index_id = asset_index["id"].as_str().unwrap_or(id).to_string();
        let index_dir = game_dir.join("assets").join("indexes");
        fs::create_dir_all(&index_dir).map_err(|err| format!("Не удалось создать папку assets: {err}"))?;
        let index_path = index_dir.join(format!("{index_id}.json"));
        let index_hash = Hash::Sha1(asset_index["sha1"].as_str().unwrap_or_default().to_string());
        if !index_path.is_file() || !index_hash.matches_file(&index_path) {
            if let Some(url) = asset_index["url"].as_str() {
                rep.launch(LaunchStatus::Downloading, 25, "Индекс ассетов…");
                let client = api::client(Duration::from_secs(60))?;
                download_to_file(&client, url, &index_path, Some(&index_hash), ASSET_INDEX_MAX, state).await?;
            }
        }
        if index_path.is_file() {
            let index = read_json(&index_path)?;
            let objects_dir = game_dir.join("assets").join("objects");
            let mut jobs = Vec::new();
            if let Some(objects) = index["objects"].as_object() {
                for (_name, obj) in objects {
                    let Some(hash) = obj["hash"].as_str() else { continue };
                    if hash.len() < 4 {
                        continue;
                    }
                    let prefix = &hash[..2];
                    let Some(dest) = crate::security::integrity::safe_join(&objects_dir, &format!("{prefix}/{hash}")) else {
                        continue;
                    };
                    let expected = Hash::Sha1(hash.to_string());
                    if dest.is_file() && expected.matches_file(&dest) {
                        continue;
                    }
                    jobs.push(DownloadJob {
                        dest,
                        url: format!("{ASSETS_URL}{prefix}/{hash}"),
                        hash: expected,
                        max: ASSET_MAX,
                    });
                }
            }
            rep.launch(LaunchStatus::Downloading, 26, format!("Загрузка ассетов ({})…", jobs.len()));
            run_jobs(jobs, 16, state, "Ассеты", rep, LaunchStatus::Downloading, 26, 44).await?;
        }
    }

    let java_major = version_json["javaVersion"]["majorVersion"]
        .as_u64()
        .map(|v| v as u8)
        .unwrap_or_else(|| required_java_for_mc(id));
    Ok(java_major)
}

fn native_classifier(natives: &Value) -> Option<String> {
    let key = current_os();
    let template = natives.get(key)?.as_str()?;
    Some(template.replace("${arch}", if cfg!(target_pointer_width = "64") { "64" } else { "32" }))
}

/// Описание слитой версии (ваниль + загрузчики по цепочке inheritsFrom).
#[derive(Debug, Clone)]
pub struct ResolvedVersion {
    /// Итоговый id (например, `fabric-loader-0.16.9-1.21.1`).
    pub id: String,
    /// Ванильная версия — откуда брать client.jar, assetIndex и javaVersion.
    pub root_id: String,
    pub main_class: String,
    pub libraries: Vec<Value>,
    pub jvm_args: Vec<Value>,
    pub game_args: Vec<Value>,
    pub minecraft_arguments: Option<String>,
    pub asset_index_id: String,
    pub java_major: u8,
    pub version_type: String,
}

fn lib_key(lib: &Value) -> String {
    let name = lib["name"].as_str().unwrap_or_default();
    let mut parts = name.split(':');
    let group = parts.next().unwrap_or_default();
    let artifact = parts.next().unwrap_or_default();
    let classifier = parts.nth(1).unwrap_or_default();
    format!("{group}:{artifact}:{classifier}")
}

/// Прочитать цепочку версий и слить библиотеки/аргументы.
pub fn resolve_version(game_dir: &Path, id: &str) -> Result<ResolvedVersion, String> {
    if !crate::security::integrity::is_safe_profile_id(id) {
        return Err(format!("Недопустимый идентификатор версии «{id}»"));
    }
    let mut chain: Vec<(String, Value)> = Vec::new();
    let mut current = id.to_string();
    for _depth in 0..8 {
        let path = game_dir.join("versions").join(&current).join(format!("{current}.json"));
        let value = read_json(&path).map_err(|err| {
            format!("Версия {current} не установлена: {err}")
        })?;
        let parent = value["inheritsFrom"].as_str().map(str::to_string);
        chain.push((current.clone(), value));
        match parent {
            Some(next) if !next.is_empty() && next != current => current = next,
            _ => break,
        }
    }
    let root_id = chain.last().map(|(id, _)| id.clone()).unwrap_or_else(|| id.to_string());
    let root = &chain.last().expect("chain is not empty").1;

    let mut main_class = String::new();
    for (_, value) in &chain {
        if let Some(cls) = value["mainClass"].as_str().filter(|s| !s.is_empty()) {
            main_class = cls.to_string();
            break;
        }
    }

    // Библиотеки: от родителя к ребёнку; ребёнок переопределяет по group:artifact:classifier.
    let mut order: Vec<String> = Vec::new();
    let mut by_key: HashMap<String, Value> = HashMap::new();
    for (_, value) in chain.iter().rev() {
        if let Some(libs) = value["libraries"].as_array() {
            for lib in libs {
                let key = lib_key(lib);
                if !by_key.contains_key(&key) {
                    order.push(key.clone());
                }
                by_key.insert(key, lib.clone());
            }
        }
    }
    let libraries: Vec<Value> = order
        .into_iter()
        .filter_map(|k| by_key.remove(&k))
        .collect();

    // Аргументы: родительские впереди, дочерние в конце.
    let mut jvm_args: Vec<Value> = Vec::new();
    let mut game_args: Vec<Value> = Vec::new();
    for (_, value) in chain.iter().rev() {
        if let Some(args) = value.get("arguments") {
            if let Some(jvm) = args["jvm"].as_array() {
                jvm_args.extend(jvm.iter().cloned());
            }
            if let Some(game) = args["game"].as_array() {
                game_args.extend(game.iter().cloned());
            }
        }
    }
    let has_modern_args = !jvm_args.is_empty() || !game_args.is_empty();
    let minecraft_arguments = if has_modern_args {
        None
    } else {
        chain.iter().rev().find_map(|(_, v)| v["minecraftArguments"].as_str().map(str::to_string))
    };

    let asset_index_id = chain
        .iter()
        .rev()
        .find_map(|(_, v)| v["assetIndex"]["id"].as_str().map(str::to_string))
        .unwrap_or_else(|| root_id.clone());
    let version_type = root["type"].as_str().unwrap_or("release").to_string();
    let java_major = root["javaVersion"]["majorVersion"]
        .as_u64()
        .map(|v| v as u8)
        .unwrap_or_else(|| required_java_for_mc(&root_id));

    Ok(ResolvedVersion {
        id: id.to_string(),
        root_id,
        main_class,
        libraries,
        jvm_args,
        game_args,
        minecraft_arguments,
        asset_index_id,
        java_major,
        version_type,
    })
}

/// Развернуть список аргументов (строки и объекты с rules/value).
pub fn expand_args(args: &[Value], features: &BTreeMap<String, bool>) -> Vec<String> {
    let mut out = Vec::new();
    for arg in args {
        match arg {
            Value::String(s) => out.push(s.clone()),
            Value::Object(_) => {
                if !rules_allow(arg.get("rules"), features) {
                    continue;
                }
                match arg.get("value") {
                    Some(Value::String(s)) => out.push(s.clone()),
                    Some(Value::Array(list)) => {
                        for item in list {
                            if let Some(s) = item.as_str() {
                                out.push(s.to_string());
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

/// Пути libraries для classpath (по правилам, без скачивания).
pub fn library_paths(resolved: &ResolvedVersion, features: &BTreeMap<String, bool>) -> Vec<String> {
    let mut out = Vec::new();
    for lib in &resolved.libraries {
        if !rules_allow(lib.get("rules"), features) {
            continue;
        }
        let Some(artifact) = lib_artifact(lib) else { continue };
        let Some(path) = artifact["path"].as_str() else { continue };
        if path.is_empty() {
            continue;
        }
        if is_wrong_native_arch(path, current_os()) {
            continue;
        }
        if !out.contains(&path.to_string()) {
            out.push(path.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rules_respect_os_and_features() {
        let features = default_features();
        let win = json!([{"action":"allow","os":{"name":"windows"}}]);
        if cfg!(target_os = "windows") {
            assert!(rules_allow(Some(&win), &features));
        } else {
            assert!(!rules_allow(Some(&win), &features));
        }
        let demo = json!([{"action":"allow","features":{"is_demo_user":true}}]);
        assert!(!rules_allow(Some(&demo), &features));
        let mut f = features.clone();
        f.insert("is_demo_user".into(), true);
        assert!(rules_allow(Some(&demo), &f));
    }

    #[test]
    fn expand_args_handles_objects() {
        let args = vec![
            json!("--username"),
            json!("${auth_player_name}"),
            json!({"rules":[{"action":"allow","features":{"has_custom_resolution":true}}],"value":["--width","${resolution_width}"]}),
        ];
        let out = expand_args(&args, &default_features());
        assert_eq!(out, vec!["--username", "${auth_player_name}"]);
    }

    #[test]
    fn artifact_reads_new_and_old_format() {
        // Mojang 1.19+: путь лежит в downloads.artifact, верхнего уровня artifact нет.
        let new_format = json!({"name": "a:b:1", "downloads": {"artifact": {"path": "a/b/1/b-1.jar"}}});
        assert_eq!(
            lib_artifact(&new_format).and_then(|artifact| artifact["path"].as_str()),
            Some("a/b/1/b-1.jar")
        );
        let old_format = json!({"name": "a:b:1", "artifact": {"path": "a/b/1/b-1.jar"}});
        assert_eq!(
            lib_artifact(&old_format).and_then(|artifact| artifact["path"].as_str()),
            Some("a/b/1/b-1.jar")
        );
    }

    #[test]
    fn wrong_native_arch_is_filtered() {
        // Чужая архитектура (x86 на x64) и чужие ОС отбрасываются.
        if cfg!(target_arch = "x86_64") {
            assert!(is_wrong_native_arch(
                "org/lwjgl/lwjgl-glfw/3.3.3/lwjgl-glfw-3.3.3-natives-windows-x86.jar",
                "windows"
            ));
        }
        assert!(is_wrong_native_arch(
            "org/lwjgl/lwjgl-glfw/3.3.3/lwjgl-glfw-3.3.3-natives-linux.jar",
            "windows"
        ));
        assert!(is_wrong_native_arch(
            "org/lwjgl/lwjgl-glfw/3.3.3/lwjgl-glfw-3.3.3-natives-macos.jar",
            "windows"
        ));
        // Нативы текущей ОС и обычные библиотеки остаются.
        assert!(!is_wrong_native_arch(
            "org/lwjgl/lwjgl-glfw/3.3.3/lwjgl-glfw-3.3.3-natives-windows.jar",
            "windows"
        ));
        assert!(!is_wrong_native_arch(
            "com/google/guava/guava/32.1.3-jre/guava-32.1.3-jre.jar",
            "windows"
        ));
    }

    #[test]
    fn library_paths_read_downloads_artifact() {
        // Регресс: classpath строился только по верхнему уровню artifact и был пустым.
        let resolved = ResolvedVersion {
            id: "1.21.1".into(),
            root_id: "1.21.1".into(),
            main_class: String::new(),
            libraries: vec![json!({
                "name": "com.google.guava:guava:32.1.3-jre",
                "downloads": {"artifact": {"path": "com/google/guava/guava/32.1.3-jre/guava-32.1.3-jre.jar"}}
            })],
            jvm_args: vec![],
            game_args: vec![],
            minecraft_arguments: None,
            asset_index_id: "17".into(),
            java_major: 21,
            version_type: "release".into(),
        };
        let paths = library_paths(&resolved, &default_features());
        assert_eq!(paths, vec!["com/google/guava/guava/32.1.3-jre/guava-32.1.3-jre.jar"]);
    }
}
