//! Скины в игре через authlib-injector (https://github.com/yushijinhun/authlib-injector,
//! AGPL-3.0): библиотека скачивается при первом использовании и проверяется по SHA-256.
//! JVM получает `-javaagent:<jar>=<url>/api/yggdrasil/` и предзагруженные метаданные
//! Yggdrasil, после чего игра спрашивает скины у сервера, а не у Mojang.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use tauri::AppHandle;

use crate::core::config::app_data_dir;
use crate::net::api;
use crate::net::download::{download_to_file, fetch_bytes, DownloadState, Hash};

pub const VERSION: &str = "1.2.8";
pub const NAME: &str = "authlib-injector-1.2.8.jar";
pub const URL: &str = "https://github.com/yushijinhun/authlib-injector/releases/download/v1.2.8/authlib-injector-1.2.8.jar";
pub const SHA256: &str = "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10";
pub const YGGDRASIL_ROOT: &str = "/api/yggdrasil/";
const MAX_JAR_BYTES: u64 = 8 * 1024 * 1024;

/// Скачать/проверить jar authlib-injector, вернуть путь.
pub async fn ensure_jar(dir: &Path, state: &DownloadState) -> Result<PathBuf, String> {
    let path = dir.join(NAME);
    let hash = Hash::Sha256(SHA256.to_string());
    if path.is_file() && hash.matches_file(&path) {
        return Ok(path);
    }
    fs::create_dir_all(dir).map_err(|err| format!("Не удалось создать папку данных: {err}"))?;
    let client = api::client(Duration::from_secs(60))?;
    download_to_file(&client, URL, &path, Some(&hash), MAX_JAR_BYTES, state).await?;
    Ok(path)
}

/// Метаданные Yggdrasil сервера (проверяем, что сервер поддерживает скины).
async fn fetch_meta(server: &str, state: &DownloadState) -> Result<(String, Vec<u8>), String> {
    let base = server.trim().trim_end_matches('/');
    if !base.starts_with("https://") && !base.starts_with("http://") {
        return Err("authlib_url должен начинаться с https:// или http://".into());
    }
    let url = format!("{base}{YGGDRASIL_ROOT}");
    let client = api::client(Duration::from_secs(15))?;
    let bytes = fetch_bytes(&client, &url, 512 * 1024, state).await?;
    let text = String::from_utf8_lossy(&bytes);
    if !text.contains("signaturePublickey") {
        return Err("Сервер скинов не поддерживает authlib-injector".into());
    }
    Ok((url, bytes))
}

/// JVM-аргументы для authlib-injector. Пустой `authlib_url` — пустой список.
pub async fn jvm_args(
    app: &AppHandle,
    authlib_url: &str,
    state: &DownloadState,
) -> Result<Vec<String>, String> {
    let server = authlib_url.trim();
    if server.is_empty() {
        return Ok(Vec::new());
    }
    let (url, meta) = fetch_meta(server, state).await?;
    let dir = app_data_dir(app)?;
    let jar = ensure_jar(&dir, state).await?;
    let prefetched = base64::engine::general_purpose::STANDARD.encode(&meta);
    Ok(vec![
        format!("-javaagent:{}={url}", jar.display()),
        format!("-Dauthlibinjector.yggdrasil.prefetched={prefetched}"),
    ])
}

/// JVM-аргумент для входа и скинов Ely.by (как в v1): `ely.by` — встроенный
/// псевдоним authlib-injector, он сам подставляет адреса Ely.by и выключает Mojang.
pub fn ely_javaagent_arg(jar: &Path) -> String {
    format!("-javaagent:{}=ely.by", jar.display())
}

/// Проверка настройки скинов из UI (кнопка «Проверить сервер скинов»).
#[tauri::command]
pub async fn check_authlib_server(url: String) -> Result<String, String> {
    let state = DownloadState::default();
    let (endpoint, bytes) = fetch_meta(&url, &state).await?;
    Ok(format!(
        "Сервер скинов доступен: {endpoint} ({} байт метаданных)",
        bytes.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_sha256_is_valid_hex() {
        assert!(crate::security::integrity::is_sha256_hex(SHA256));
        assert!(URL.ends_with(NAME));
    }

    #[test]
    fn ely_javaagent_points_to_ely_by_jvm_alias() {
        let jar = Path::new("data").join(NAME);
        assert_eq!(
            ely_javaagent_arg(&jar),
            format!("-javaagent:{}=ely.by", jar.display())
        );
    }
}
