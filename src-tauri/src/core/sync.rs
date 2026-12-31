//! Синхронизация файлов сборки с бекендом: манифест + SHA-256.
//!
//! Манифест (`GET {BACKEND}/manifest/{profile}`) описывает все файлы сборки
//! (моды, конфиги, ресурс-паки). Официальные сборки v2 лежат на бекенде v1 под
//! другими идентификаторами профилей, поэтому манифест запрашивается по
//! backend-id (`backend_manifest_id`), а кеш и отчёты — по id сборки v2.
//! Перед записью на диск манифест проверяется
//! целиком (пути не выходят за пределы инстанса, у каждого файла есть хеш),
//! затем файлы докачиваются параллельно (до 6 потоков) с проверкой размера
//! и SHA-256. Настройки игрока (`config/`, `options.txt`) не перезаписываются,
//! а конфиги меню (FancyMenu, Drippy Loading Screen, ToadLib) — обновляются
//! всегда, они управляются бекендом.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::Semaphore;

use crate::core::config::load_config;
use crate::core::instances;
use crate::net::api;
use crate::security::integrity::{is_safe_profile_id, is_sha256_hex, safe_join, sha256_file, sha256_hex};

const SYNC_CONCURRENCY: usize = 6;
const MAX_MANIFEST_BYTES: usize = 5 * 1024 * 1024;
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManifestFile {
    pub path: String,
    pub sha256: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub profile: String,
    #[serde(default)]
    pub enforce_mods: bool,
    pub files: Vec<ManifestFile>,
}

/// Итог синхронизации для UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    /// "fresh" — использован свежий манифест; "cached" — сервер недоступен,
    /// работали по сохранённому манифесту; "noProfile" — для сборки нет
    /// манифеста (штатно, ваниль); "unavailable" — сервер и кеш недоступны.
    pub outcome: &'static str,
    pub downloaded: u32,
    pub skipped: u32,
    pub removed_mods: u32,
    pub failed: Vec<String>,
    pub message: String,
}

/// Манифест приходит извне — проверяется целиком до изменения любых файлов.
pub fn validate_manifest(manifest: &Manifest, root: &Path) -> Result<(), String> {
    for file in &manifest.files {
        if safe_join(root, &file.path).is_none() {
            return Err(format!("недопустимый путь «{}»", file.path));
        }
        if !is_sha256_hex(&file.sha256) {
            return Err(format!("нет контрольной суммы у «{}»", file.path));
        }
    }
    Ok(())
}

/// Манифест должен относиться именно к запрошенной сборке.
fn check_profile(manifest: &Manifest, profile: &str) -> Result<(), String> {
    if manifest.profile == profile {
        Ok(())
    } else {
        Err(format!(
            "манифест относится к другой сборке «{}»",
            manifest.profile
        ))
    }
}

/// Официальные сборки v2 соответствуют профилям бекенда v1 под другими id:
/// на сервере файлы лежат в `storage/<backend-id>`, и манифест отдаётся только
/// под этим именем. Запрашиваем манифест по backend-id, а файл кеша и отчёты
/// подписываем id сборки v2. Все остальные сборки запрашиваются под своим именем.
fn backend_manifest_id(profile: &str) -> &str {
    match profile {
        "fenix-1.21.1" => "1.21.1-iris-neoforge",
        "fenix-26.2" => "26.2-iris-neoforge",
        other => other,
    }
}

/// Адрес файла из манифеста. HTTP допустим только если сам бекенд по HTTP
/// (локальная отладка).
pub fn resolve_file_url(base: &str, raw: &str) -> Result<String, String> {
    let invalid = || format!("недопустимый адрес файла «{raw}»");
    let resolved = match reqwest::Url::parse(raw) {
        Ok(absolute) => absolute,
        Err(_) => reqwest::Url::parse(&format!(
            "{}/{}",
            base.trim_end_matches('/'),
            raw.trim_start_matches('/')
        ))
        .map_err(|_| invalid())?,
    };
    match resolved.scheme() {
        "https" => Ok(resolved.to_string()),
        "http" if base.starts_with("http://") => Ok(resolved.to_string()),
        _ => Err(invalid()),
    }
}

/// Конфиги меню (FancyMenu, Drippy Loading Screen, ToadLib) управляются
/// бекендом: их нужно обновлять, даже если файл уже существует.
const MANAGED_CONFIG_PREFIXES: [&str; 2] = ["config/fancymenu/", "config/drippyloadingscreen/"];
const MANAGED_CONFIG_FILES: [&str; 1] = ["config/toadlib_config.txt"];

fn is_backend_managed_config(path: &str) -> bool {
    MANAGED_CONFIG_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
        || MANAGED_CONFIG_FILES.contains(&path)
}

/// Настройки игрока не перезаписываются, если они уже существуют.
fn is_player_owned(path: &str) -> bool {
    if is_backend_managed_config(path) {
        return false;
    }
    path.starts_with("config/") || path == "options.txt"
}

/// Локальный файл уже соответствует манифесту (размер и SHA-256) — качать нечего.
/// Проверка хеша на диске заметно дешевле повторной загрузки: при повторных
/// запусках синхронизация не качает сборку заново, а докачивает только изменённое.
fn local_matches(dest: &Path, file: &ManifestFile) -> bool {
    let Ok(meta) = fs::metadata(dest) else {
        return false;
    };
    if file.size > 0 && meta.len() != file.size {
        return false;
    }
    sha256_file(dest).is_some_and(|hash| hash == file.sha256.to_lowercase())
}

/// План закачки: что уже есть у игрока и совпадает с манифестом — пропускаем.
pub fn plan_downloads(
    manifest: &Manifest,
    root: &Path,
    base: &str,
) -> Result<Vec<(ManifestFile, PathBuf, String)>, String> {
    let mut items = Vec::new();
    for file in &manifest.files {
        let dest = safe_join(root, &file.path).ok_or_else(|| file.path.clone())?;
        if is_player_owned(&file.path) && dest.exists() {
            continue;
        }
        if dest.exists() && local_matches(&dest, file) {
            continue;
        }
        let url = resolve_file_url(base, &file.url)?;
        items.push((file.clone(), dest, url));
    }
    Ok(items)
}

/// Удаляет посторонние `.jar` из папки модов (только при enforce_mods и
/// только после успешной загрузки всех файлов). Возвращает число удалённых.
fn remove_foreign_mods(root: &Path, manifest: &Manifest) -> u32 {
    let allowed: HashSet<String> = manifest
        .files
        .iter()
        .filter(|file| file.path.starts_with("mods/"))
        .map(|file| file.sha256.to_lowercase())
        .collect();
    if !manifest.enforce_mods || allowed.is_empty() {
        return 0;
    }
    let Ok(entries) = fs::read_dir(root.join("mods")) else {
        return 0;
    };
    let mut removed = 0u32;
    for entry in entries.flatten() {
        let path = entry.path();
        let is_jar = path.is_file() && path.extension().is_some_and(|ext| ext == "jar");
        if !is_jar {
            continue;
        }
        // CustomSkinLoader ставит сам лаунчер: в манифесте его нет, но он нужен для скинов.
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.to_lowercase().starts_with("customskinloader"))
        {
            continue;
        }
        let foreign = crate::security::integrity::sha256_file(&path)
            .is_some_and(|hash| !allowed.contains(&hash.to_lowercase()));
        if foreign && fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Скачать один файл с проверкой размера и хеша, атомарно записать.
async fn download_one(
    client: &reqwest::Client,
    file: &ManifestFile,
    dest: &Path,
    url: &str,
) -> Result<u64, String> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|err| format!("{}: запрос не удался ({err})", file.path))?;
    if !response.status().is_success() {
        return Err(format!("{}: сервер ответил {}", file.path, response.status().as_u16()));
    }
    if let Some(len) = response.content_length() {
        if len > MAX_FILE_BYTES {
            return Err(format!("{}: файл больше 256 МБ", file.path));
        }
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|err| format!("{}: тело не дочитано ({err})", file.path))?;
    if file.size > 0 && bytes.len() as u64 != file.size {
        return Err(format!(
            "{}: размер {} байт, ожидалось {}",
            file.path,
            bytes.len(),
            file.size
        ));
    }
    if sha256_hex(&bytes) != file.sha256.to_lowercase() {
        return Err(format!("{}: контрольная сумма не совпала", file.path));
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("{}: не создана папка ({err})", file.path))?;
    }
    // Временный файл с суффиксом, а не с заменой расширения: так «a.jar» и
    // «a.tmp.jar» в одной папке не коллизируют.
    let tmp_name = dest
        .file_name()
        .map(|name| format!("{}.tmp", name.to_string_lossy()))
        .unwrap_or_else(|| "download.tmp".to_string());
    let tmp = dest.parent().unwrap_or(dest.as_ref()).join(tmp_name);
    fs::write(&tmp, &bytes).map_err(|err| format!("{}: запись не удалась ({err})", file.path))?;
    fs::rename(&tmp, dest).map_err(|err| format!("{}: сохранение не удалось ({err})", file.path))?;
    Ok(bytes.len() as u64)
}

fn load_cached_manifest(profile: &str, cache: &Path) -> Option<Manifest> {
    let manifest: Manifest = serde_json::from_slice(&fs::read(cache).ok()?).ok()?;
    check_profile(&manifest, profile).ok()?;
    Some(manifest)
}

enum Fetched {
    Manifest { manifest: Manifest, body: Vec<u8> },
    NoProfile,
    Unreachable(String),
}

async fn fetch_manifest(client: &reqwest::Client, url: &str) -> Fetched {
    let response = match client.get(url).send().await {
        Ok(response) => response,
        Err(err) => return Fetched::Unreachable(err.to_string()),
    };
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Fetched::NoProfile;
    }
    if !response.status().is_success() {
        return Fetched::Unreachable(format!("сервер ответил {}", response.status().as_u16()));
    }
    let body = match response.bytes().await {
        Ok(bytes) if bytes.len() <= MAX_MANIFEST_BYTES => bytes.to_vec(),
        Ok(_) => return Fetched::Unreachable("манифест больше 5 МБ".into()),
        Err(err) => return Fetched::Unreachable(err.to_string()),
    };
    match serde_json::from_slice::<Manifest>(&body) {
        Ok(manifest) => Fetched::Manifest { manifest, body },
        Err(err) => Fetched::Unreachable(format!("неверный ответ: {err}")),
    }
}

/// Синхронизировать папку сборки с бекендом. Команда для кнопки «Синхронизировать»
/// во вкладке «Сборки» и часть пайплайна запуска.
#[tauri::command]
pub async fn sync_profile(app: AppHandle, profile: String) -> Result<SyncReport, String> {
    let profile = profile.trim().to_string();
    if !is_safe_profile_id(&profile) {
        return Err(format!("Недопустимое имя сборки «{profile}»"));
    }
    let config = load_config(app.clone());
    let root = PathBuf::from(&config.game_dir);
    let game_dir = instances::instance_dir(&root, &profile)?;
    fs::create_dir_all(&game_dir)
        .map_err(|err| format!("Не удалось создать папку сборки: {err}"))?;

    let base = api::backend_base();
    let cache_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Не удалось определить папку данных: {err}"))?
        .join("manifests");
    fs::create_dir_all(&cache_dir).map_err(|err| format!("Не удалось создать папку манифестов: {err}"))?;
    let cache = cache_dir.join(format!("{profile}.json"));
    let manifest_id = backend_manifest_id(&profile);
    let url = format!("{base}/manifest/{manifest_id}");

    let client = api::client(Duration::from_secs(20))?;
    let (manifest, fresh) = match fetch_manifest(&client, &url).await {
        Fetched::Manifest { manifest, body } => {
            check_profile(&manifest, manifest_id)?;
            validate_manifest(&manifest, &game_dir)?;
            let _ = fs::write(&cache, &body);
            (manifest, true)
        }
        Fetched::NoProfile => {
            return Ok(SyncReport {
                outcome: "noProfile",
                downloaded: 0,
                skipped: 0,
                removed_mods: 0,
                failed: Vec::new(),
                message: format!("Для сборки «{profile}» на сервере нет манифеста — это ванильная сборка."),
            });
        }
        Fetched::Unreachable(reason) => {
            // Без бекенда сборки с модами не запускаем: игрок не должен зайти
            // на сервер с устаревшими файлами.
            let Some(manifest) = load_cached_manifest(manifest_id, &cache) else {
                return Ok(SyncReport {
                    outcome: "unavailable",
                    downloaded: 0,
                    skipped: 0,
                    removed_mods: 0,
                    failed: vec![reason],
                    message: "Сервер сборок недоступен и сохранённого манифеста нет.".into(),
                });
            };
            validate_manifest(&manifest, &game_dir)?;
            (manifest, false)
        }
    };

    let plan = plan_downloads(&manifest, &game_dir, &base)?;
    let http = api::client(Duration::from_secs(120))?;
    let permits = std::sync::Arc::new(Semaphore::new(SYNC_CONCURRENCY));

    let mut downloaded = 0u32;
    let skipped = (manifest.files.len() as u32).saturating_sub(plan.len() as u32);
    let mut failed: Vec<String> = Vec::new();

    let mut set = tokio::task::JoinSet::new();
    for (file, dest, url) in plan {
        let permits = permits.clone();
        let http = http.clone();
        set.spawn(async move {
            let _permit = permits
                .acquire_owned()
                .await
                .map_err(|_| "семафор закрыт".to_string())?;
            let bytes = download_one(&http, &file, &dest, &url).await?;
            Ok::<(String, u64), String>((file.path.clone(), bytes))
        });
    }
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok((_path, _bytes))) => downloaded += 1,
            Ok(Err(err)) => failed.push(err),
            Err(err) => failed.push(format!("задача скачивания паниковала: {err}")),
        }
    }

    let removed_mods = if fresh && failed.is_empty() {
        let root = game_dir.clone();
        let manifest = manifest.clone();
        tokio::task::spawn_blocking(move || remove_foreign_mods(&root, &manifest))
            .await
            .map_err(|err| format!("Удаление посторонних модов не завершилось: {err}"))?
    } else {
        0
    };

    let message = if failed.is_empty() {
        if fresh {
            format!("Сборка «{profile}» актуальна: скачано файлов — {downloaded}, проверено по хешу — {downloaded}.")
        } else {
            format!(
                "Сервер сборок недоступен, файлы проверены по сохранённому манифесту (скачано — {downloaded})."
            )
        }
    } else {
        format!(
            "Синхронизация с ошибками: успешно {downloaded}, с ошибками {}.",
            failed.len()
        )
    };

    Ok(SyncReport {
        outcome: if fresh { "fresh" } else { "cached" },
        downloaded,
        skipped,
        removed_mods,
        failed,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> ManifestFile {
        ManifestFile {
            path: path.to_string(),
            sha256: "a".repeat(64),
            size: 1,
            url: "https://x/f".to_string(),
        }
    }

    fn manifest(files: Vec<ManifestFile>) -> Manifest {
        Manifest {
            profile: "p".into(),
            enforce_mods: true,
            files,
        }
    }

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fenix-sync-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn manifest_of_another_profile_is_rejected() {
        let other = manifest(Vec::new());
        assert!(check_profile(&other, "p").is_ok());
        assert!(check_profile(&other, "another").is_err());
    }

    #[test]
    fn official_builds_map_to_backend_profile_ids() {
        assert_eq!(backend_manifest_id("fenix-1.21.1"), "1.21.1-iris-neoforge");
        assert_eq!(backend_manifest_id("fenix-26.2"), "26.2-iris-neoforge");
        // Локальные и модпаковые сборки запрашиваются под своим именем.
        assert_eq!(backend_manifest_id("my-local-build"), "my-local-build");
    }

    #[test]
    fn valid_manifest_is_accepted() {
        let good = manifest(vec![file("mods/a.jar"), file("options.txt")]);
        assert!(validate_manifest(&good, Path::new("root")).is_ok());
    }

    #[test]
    fn traversal_and_missing_hashes_are_rejected() {
        let traversal = manifest(vec![file("../../AppData/Startup/evil.exe")]);
        assert!(validate_manifest(&traversal, Path::new("root")).is_err());

        let no_hash = manifest(vec![ManifestFile {
            sha256: String::new(),
            ..file("mods/a.jar")
        }]);
        assert!(validate_manifest(&no_hash, Path::new("root")).is_err());
    }

    #[test]
    fn file_urls_are_resolved_and_restricted() {
        assert_eq!(
            resolve_file_url("https://b.test/api", "files/a.jar").unwrap(),
            "https://b.test/api/files/a.jar"
        );
        assert_eq!(
            resolve_file_url("https://b.test/api", "https://cdn.test/a.jar").unwrap(),
            "https://cdn.test/a.jar"
        );
        assert!(resolve_file_url("https://b.test/api", "http://cdn.test/a.jar").is_err());
        assert!(resolve_file_url("http://127.0.0.1:8000", "http://127.0.0.1:8000/a.jar").is_ok());
        assert!(resolve_file_url("https://b.test/api", "ftp://cdn.test/a.jar").is_err());
    }

    #[test]
    fn existing_player_settings_are_not_replaced() {
        let dir = test_dir("player-settings");
        fs::write(dir.join("options.txt"), "mine").unwrap();
        let m = manifest(vec![
            file("options.txt"),
            file("config/new.toml"),
            file("mods/a.jar"),
        ]);

        let items = plan_downloads(&m, &dir, "https://b.test").unwrap();
        let names: Vec<PathBuf> = items.into_iter().map(|(_, dest, _)| dest).collect();
        assert_eq!(names, vec![dir.join("config/new.toml"), dir.join("mods/a.jar")]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn existing_menu_configs_are_synced_from_backend() {
        let dir = test_dir("managed-configs");
        let managed = [
            "config/fancymenu/customization/fenixcraft_title.txt",
            "config/fancymenu/options.txt",
            "config/drippyloadingscreen/options.txt",
            "config/toadlib_config.txt",
        ];
        for path in managed {
            let dest = dir.join(path);
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::write(&dest, "old").unwrap();
        }
        fs::create_dir_all(dir.join("config/other")).unwrap();
        fs::write(dir.join("config/other/settings.toml"), "mine").unwrap();
        let m = manifest(
            managed
                .iter()
                .map(|path| file(path))
                .chain(std::iter::once(file("config/other/settings.toml")))
                .collect(),
        );

        let items = plan_downloads(&m, &dir, "https://b.test").unwrap();
        let names: Vec<PathBuf> = items.into_iter().map(|(_, dest, _)| dest).collect();
        let expected: Vec<PathBuf> = managed.iter().map(|path| dir.join(path)).collect();
        assert_eq!(names, expected);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn up_to_date_files_are_not_re_downloaded() {
        let dir = test_dir("up-to-date");
        let content = b"fenix".to_vec();
        let good = |path: &str| ManifestFile {
            path: path.to_string(),
            sha256: sha256_hex(&content),
            size: content.len() as u64,
            url: "https://x/f".to_string(),
        };
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::create_dir_all(dir.join("config/fancymenu")).unwrap();
        fs::write(dir.join("mods/a.jar"), &content).unwrap();
        fs::write(dir.join("mods/stale.jar"), b"stale").unwrap();
        fs::write(dir.join("config/fancymenu/options.txt"), &content).unwrap();

        let m = manifest(vec![
            good("mods/a.jar"),
            good("config/fancymenu/options.txt"),
            // Файл есть, но содержимое другое — качается заново.
            ManifestFile {
                sha256: "b".repeat(64),
                ..good("mods/stale.jar")
            },
            file("mods/missing.jar"),
        ]);

        let items = plan_downloads(&m, &dir, "https://b.test").unwrap();
        let names: Vec<PathBuf> = items.into_iter().map(|(_, dest, _)| dest).collect();
        assert_eq!(
            names,
            vec![dir.join("mods/stale.jar"), dir.join("mods/missing.jar")]
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn foreign_mods_are_removed_only_when_enforced_and_listed() {
        let dir = test_dir("foreign-mods");
        let mods = dir.join("mods");
        fs::create_dir_all(&mods).unwrap();
        let keep = mods.join("keep.jar");
        let foreign = mods.join("foreign.jar");
        let note = mods.join("note.txt");
        fs::write(&keep, "hello").unwrap();
        fs::write(&foreign, "other").unwrap();
        fs::write(&note, "text").unwrap();

        let mut m = manifest(vec![ManifestFile {
            sha256: crate::security::integrity::sha256_file(&keep).unwrap(),
            ..file("mods/keep.jar")
        }]);
        m.enforce_mods = false;
        assert_eq!(remove_foreign_mods(&dir, &m), 0);
        assert!(foreign.exists(), "enforcement is off");

        m.enforce_mods = true;
        assert_eq!(remove_foreign_mods(&dir, &m), 1);
        assert!(keep.exists());
        assert!(note.exists());
        assert!(!foreign.exists());
        fs::remove_dir_all(&dir).ok();
    }
}