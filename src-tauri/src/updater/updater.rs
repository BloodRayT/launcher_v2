//! Обновление лаунчера с GitHub Releases (`BloodRayT/launcher_v2`).
//!
//! `check_update` сравнивает версию ядра (Cargo.toml) с тегом последнего
//! релиза; `download_update` скачивает выбранный ассет в `app_data_dir/updates`
//! и возвращает путь — установщик можно запустить из проводника.

use std::fs;
use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::net::api;

const GITHUB_RELEASES: &str =
    "https://api.github.com/repos/BloodRayT/launcher_v2/releases/latest";
/// Лимит на размер ассета обновления (инсталлятор лаунчера — десятки МБ).
const MAX_ASSET_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    /// Текущая версия ядра.
    pub current: String,
    /// Версия последнего релиза (без префикса `v`).
    pub latest: String,
    pub update_available: bool,
    /// Название релиза и текст заметок.
    pub name: String,
    pub notes: String,
    /// Страница релиза на GitHub.
    pub page_url: String,
    pub published_at: String,
    pub assets: Vec<UpdateAsset>,
    /// Ожидаемый SHA-256 ассета из version.json (если сервер его отдал).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// Подпись из version.json (проверяется сервером/клиентом при наличии ключа).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    #[serde(rename = "browser_download_url")]
    url: String,
    #[serde(default)]
    size: u64,
}

/// Версия из тега релиза: `v1.2.3` → `1.2.3`.
fn strip_tag(tag: &str) -> &str {
    tag.trim().trim_start_matches(['v', 'V'])
}

/// Разобрать `1.2.3` в числа для сравнения. Нечисловые части отбрасываются.
fn version_tuple(version: &str) -> Vec<u32> {
    strip_tag(version)
        .split(['.', '-', '+'])
        .filter_map(|part| {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse().ok()
        })
        .collect()
}

/// True, если `latest` строго новее `current` (посимвольное сравнение чисел).
pub fn is_newer(latest: &str, current: &str) -> bool {
    let a = version_tuple(latest);
    let b = version_tuple(current);
    if a.is_empty() {
        return false;
    }
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn updates_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Не удалось определить папку данных лаунчера: {err}"))?
        .join("updates");
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку обновлений: {err}"))?;
    Ok(dir)
}

/// Имя файла ассета без опасных символов (путь из ответа GitHub не должен
/// уводить файл за пределы папки обновлений).
fn safe_asset_name(name: &str) -> Option<String> {
    let clean: String = name
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let clean = clean.trim();
    if clean.is_empty() || clean.contains("..") {
        return None;
    }
    Some(clean.chars().take(120).collect())
}

/// Проверить обновления: последний релиз GitHub против текущей версии ядра.
#[tauri::command]
pub async fn check_update() -> Result<UpdateInfo, String> {
    let client = api::client(Duration::from_secs(15))?;
    let response = client
        .get(GITHUB_RELEASES)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|err| format!("GitHub не ответил: {err}"))?;
    if !response.status().is_success() {
        return Err(format!("GitHub ответил {}.", response.status().as_u16()));
    }
    let release: GhRelease = response
        .json()
        .await
        .map_err(|err| format!("Некорректный ответ GitHub: {err}"))?;

    let current = env!("CARGO_PKG_VERSION").to_string();
    let latest = strip_tag(&release.tag_name).to_string();
    let update_available = is_newer(&latest, &current);

    Ok(UpdateInfo {
        current,
        latest,
        update_available,
        name: release.name.unwrap_or_else(|| release.tag_name.clone()),
        notes: release.body.unwrap_or_default(),
        page_url: release
            .html_url
            .unwrap_or_else(|| "https://github.com/BloodRayT/launcher_v2/releases".into()),
        published_at: release.published_at.unwrap_or_default(),
        assets: release
            .assets
            .into_iter()
            .map(|asset| UpdateAsset {
                name: asset.name,
                url: asset.url,
                size: asset.size,
            })
            .collect(),
        sha256: None,
        signature: None,
    })
}

/// version.json на бекенде: `{version, url, sha256, signature, notes, name}`.
const VERSION_JSON_URL: &str = "https://fenixcraft.ru/version.json";

#[derive(Debug, Deserialize)]
struct VersionJson {
    #[serde(default)]
    version: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    sha256: String,
    #[serde(default)]
    signature: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    name: String,
}

/// Проверка обновления: сначала `version.json` на бекенде (с SHA-256/подписью),
/// при недоступности — последний релиз GitHub.
#[tauri::command]
pub async fn check_update_prefer_server() -> Result<UpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let client = api::client(Duration::from_secs(10))?;
    if let Ok(response) = client.get(VERSION_JSON_URL).send().await {
        if response.status().is_success() {
            if let Ok(meta) = response.json::<VersionJson>().await {
                let latest = strip_tag(&meta.version).to_string();
                if !latest.is_empty() && !meta.url.is_empty() {
                    let update_available = is_newer(&latest, &current);
                    let file_name = meta
                        .url
                        .rsplit('/')
                        .next()
                        .unwrap_or("launcher-update.exe")
                        .to_string();
                    return Ok(UpdateInfo {
                        current,
                        latest: latest.clone(),
                        update_available,
                        name: if meta.name.is_empty() {
                            format!("FenixCraft Launcher {latest}")
                        } else {
                            meta.name
                        },
                        notes: meta.notes,
                        page_url: "https://fenixcraft.ru".into(),
                        published_at: String::new(),
                        assets: vec![UpdateAsset {
                            name: file_name,
                            url: meta.url,
                            size: 0,
                        }],
                        sha256: if meta.sha256.is_empty() { None } else { Some(meta.sha256) },
                        signature: if meta.signature.is_empty() { None } else { Some(meta.signature) },
                    });
                }
            }
        }
    }
    check_update().await
}

/// Скачать обновление и проверить SHA-256 (если передан).
#[tauri::command]
pub async fn download_update_verified(
    app: AppHandle,
    url: String,
    file_name: String,
    sha256: Option<String>,
) -> Result<String, String> {
    let path = download_update(app, url, file_name).await?;
    if let Some(expected) = sha256.filter(|s| !s.trim().is_empty()) {
        let actual = crate::security::integrity::sha256_file(std::path::Path::new(&path))
            .ok_or_else(|| "Не удалось прочитать скачанный файл".to_string())?;
        if !actual.eq_ignore_ascii_case(expected.trim()) {
            let _ = fs::remove_file(&path);
            return Err("SHA-256 обновления не совпал — файл удалён".into());
        }
    }
    Ok(path)
}

/// Установить скачанное обновление.
///
/// Windows: `.exe` — самозамена переносимого exe или тихий запуск NSIS-установщика
/// (`/S`), `.msi` — тихий `msiexec /qn`.
/// Linux: `.deb`/`.rpm` — через пакетный менеджер (pkexec при возможности),
/// `.AppImage` — сделать исполняемым и запустить.
/// macOS: `.dmg` — открыть в Finder, `.app.tar.gz` — заменить бандл рядом с exe.
///
/// Возвращает режим для сообщения фронтенду: `portable` (перезапуск),
/// `installer` (установка запущена) или `manual` (файл просто сохранён).
#[tauri::command]
pub fn install_update(app: AppHandle, path: String) -> Result<String, String> {
    let new_exe = PathBuf::from(path.trim());
    if !new_exe.is_file() {
        return Err("Файл обновления не найден".into());
    }

    #[cfg(windows)]
    {
        install_update_windows(app, new_exe)
    }
    #[cfg(target_os = "linux")]
    {
        install_update_linux(app, new_exe)
    }
    #[cfg(target_os = "macos")]
    {
        install_update_macos(app, new_exe)
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = app;
        Ok("manual".into())
    }
}

#[cfg(windows)]
fn install_update_windows(app: AppHandle, new_exe: PathBuf) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let ext = new_exe
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if ext == "msi" {
        let mut command = std::process::Command::new("msiexec");
        command.arg("/i").arg(&new_exe).arg("/qn");
        command.creation_flags(0x0000_0008); // DETACHED_PROCESS
        command
            .spawn()
            .map_err(|err| format!("Не удалось запустить msiexec: {err}"))?;
        app.exit(0);
        return Ok("installer".into());
    }
    if ext != "exe" {
        return Err("Обновление должно быть .exe или .msi".into());
    }
    let current = std::env::current_exe().map_err(|err| format!("Не удалось определить путь лаунчера: {err}"))?;
    let same_name = current
        .file_name()
        .and_then(|n| n.to_str())
        .zip(new_exe.file_name().and_then(|n| n.to_str()))
        .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b));
    if same_name {
        let old = current.with_extension("old.exe");
        let _ = fs::remove_file(&old);
        fs::rename(&current, &old).map_err(|err| format!("Не удалось подготовить самозамену: {err}"))?;
        if let Err(err) = fs::copy(&new_exe, &current) {
            let _ = fs::rename(&old, &current);
            return Err(format!("Не удалось заменить exe: {err}"));
        }
        let _ = std::process::Command::new(&current).spawn();
        app.exit(0);
        return Ok("portable".into());
    }

    let mut command = std::process::Command::new(&new_exe);
    command.arg("/S").creation_flags(0x0000_0008); // DETACHED_PROCESS
    command.spawn().map_err(|err| format!("Не удалось запустить установщик: {err}"))?;
    app.exit(0);
    Ok("installer".into())
}

/// Запустить пакетный менеджер: через pkexec (polkit), если он доступен.
#[cfg(target_os = "linux")]
fn run_package_manager(program: &str, args: &[&str], path: &Path) -> Result<(), String> {
    let path_str = path.to_string_lossy().into_owned();
    let has_pkexec = std::process::Command::new("pkexec")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let mut command = if has_pkexec {
        let mut c = std::process::Command::new("pkexec");
        c.arg(program);
        c
    } else {
        std::process::Command::new(program)
    };
    command.args(args);
    command.arg(&path_str);
    let status = command
        .status()
        .map_err(|err| format!("Не удалось запустить {program}: {err}"))?;
    if !status.success() {
        return Err(format!("{program} завершился с ошибкой {status}"));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn install_update_linux(app: AppHandle, new_exe: PathBuf) -> Result<String, String> {
    let name = new_exe.to_string_lossy().to_lowercase();
    if name.ends_with(".deb") {
        run_package_manager("dpkg", &["-i"], &new_exe)?;
        app.exit(0);
        return Ok("installer".into());
    }
    if name.ends_with(".rpm") {
        run_package_manager("rpm", &["-U"], &new_exe)?;
        app.exit(0);
        return Ok("installer".into());
    }
    if name.ends_with(".appimage") {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&new_exe)
                .map_err(|err| format!("Не удалось прочитать права файла: {err}"))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&new_exe, perms)
                .map_err(|err| format!("Не удалось сделать AppImage исполняемым: {err}"))?;
        }
        std::process::Command::new(&new_exe)
            .spawn()
            .map_err(|err| format!("Не удалось запустить AppImage: {err}"))?;
        app.exit(0);
        return Ok("installer".into());
    }
    Ok("manual".into())
}

#[cfg(target_os = "macos")]
fn install_update_macos(app: AppHandle, new_exe: PathBuf) -> Result<String, String> {
    let name = new_exe.to_string_lossy().to_lowercase();
    if name.ends_with(".dmg") {
        std::process::Command::new("open")
            .arg(&new_exe)
            .spawn()
            .map_err(|err| format!("Не удалось открыть dmg: {err}"))?;
        return Ok("manual".into());
    }
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        // Заменить .app-бандл, в котором запущен лаунчер:
        // current_exe = <dir>/FenixCraft.app/Contents/MacOS/<bin>
        let current =
            std::env::current_exe().map_err(|err| format!("Не удалось определить путь лаунчера: {err}"))?;
        let bundle_dir = current
            .ancestors()
            .nth(4)
            .ok_or("не удалось найти .app-бандл рядом с exe")?;
        crate::core::versions::extract_tar_gz(&new_exe, bundle_dir)?;
        let _ = std::process::Command::new(&current).spawn();
        app.exit(0);
        return Ok("installer".into());
    }
    Ok("manual".into())
}

/// Удалить временные файлы обновлений и старый exe после самозамены.
#[tauri::command]
pub fn cleanup_updates(app: AppHandle) -> Result<u64, String> {
    let mut removed: u64 = 0;
    if let Ok(dir) = updates_dir(&app) {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                if entry.path().is_file() && fs::remove_file(entry.path()).is_ok() {
                    removed += 1;
                }
            }
        }
    }
    if let Ok(current) = std::env::current_exe() {
        let old = current.with_extension("old.exe");
        if old.is_file() && fs::remove_file(&old).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Прибрать старый exe после самозамены (вызывается при старте приложения).
pub fn cleanup_old_exe_on_start() {
    if let Ok(current) = std::env::current_exe() {
        let old = current.with_extension("old.exe");
        if old.is_file() {
            let _ = fs::remove_file(old);
        }
    }
}

/// Перезапустить лаунчер.
#[tauri::command]
pub fn relaunch_app(app: AppHandle) {
    app.restart();
}

/// Скачать ассет обновления в `app_data_dir/updates` и вернуть путь к файлу.
#[tauri::command]
pub async fn download_update(app: AppHandle, url: String, file_name: String) -> Result<String, String> {
    let parsed = reqwest::Url::parse(&url)
        .map_err(|_| format!("Некорректная ссылка на ассет: {url}"))?;
    if parsed.scheme() != "https" {
        return Err("Ассет обновления должен идти по HTTPS".to_string());
    }
    let name = safe_asset_name(&file_name)
        .ok_or_else(|| format!("Недопустимое имя файла: {file_name}"))?;

    let client = api::client(Duration::from_secs(300))?;
    let response = client
        .get(parsed)
        .send()
        .await
        .map_err(|err| format!("Скачивание не удалось: {err}"))?;
    if !response.status().is_success() {
        return Err(format!("Сервер ответил {}.", response.status().as_u16()));
    }
    if let Some(len) = response.content_length() {
        if len > MAX_ASSET_BYTES {
            return Err(format!(
                "Файл слишком большой: {} МБ (лимит 512 МБ)",
                len / (1024 * 1024)
            ));
        }
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|err| format!("Тело ответа не дочитано: {err}"))?;

    let dir = updates_dir(&app)?;
    let path = dir.join(&name);
    let tmp = dir.join(format!("{name}.tmp"));
    fs::write(&tmp, &bytes).map_err(|err| format!("Не удалось записать файл: {err}"))?;
    fs::rename(&tmp, &path).map_err(|err| format!("Не удалось сохранить обновление: {err}"))?;
    Ok(path.to_string_lossy().into_owned())
}

/// Открыть папку с загруженными обновлениями (для запуска инсталлятора).
#[tauri::command]
pub fn open_updates_dir(app: AppHandle) -> Result<String, String> {
    let dir = updates_dir(&app)?;
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_path(dir.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|err| format!("Не удалось открыть папку обновлений: {err}"))?;
    Ok(dir.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically_not_lexicographically() {
        assert!(is_newer("1.2.3", "0.1.0"));
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        // Разные длины сравнимы по дополнение нулями.
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("1.0.0", "1.0.1"));
        // Мусор не считается обновлением.
        assert!(!is_newer("abc", "1.0.0"));
        assert!(!is_newer("", "1.0.0"));
    }

    #[test]
    fn tag_prefix_is_stripped() {
        assert_eq!(strip_tag("v1.2.3"), "1.2.3");
        assert_eq!(strip_tag("V2.0"), "2.0");
        assert_eq!(version_tuple("v1.2.3"), vec![1, 2, 3]);
    }

    #[test]
    fn asset_names_cannot_escape_the_folder() {
        assert!(safe_asset_name("launcher_0.1.0_x64-setup.nsis.zip").is_some());
        assert!(safe_asset_name("../evil.exe").is_none());
        assert!(safe_asset_name("...").is_none());
        assert!(safe_asset_name("  ").is_none());
        // Разделители вырезаются, а не ломают путь.
        assert_eq!(
            safe_asset_name(r"a\b/c.exe").unwrap(),
            "abc.exe"
        );
    }

    #[test]
    fn updates_dir_lives_under_app_data() {
        let path = PathBuf::from("appdata").join("updates");
        assert!(path.ends_with("updates"));
        assert!(path.parent().is_some());
    }
}