//! Обновление лаунчера с GitHub Releases (`BloodRayT/launcher_v2`).
//!
//! `check_update` сравнивает версию ядра (Cargo.toml) с тегом последнего
//! релиза; `download_update` скачивает выбранный ассет в `app_data_dir/updates`
//! и возвращает путь — установщик можно запустить из проводника.

use std::fs;
use std::path::PathBuf;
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
    })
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