//! Установка загрузчиков: Fabric, Quilt (мета-серверы), Forge и NeoForge
//! (официальные установщики в headless-режиме `--installClient`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

use crate::core::progress::Reporter;
use crate::launch::progress::LaunchStatus;
use crate::net::api;
use crate::net::download::{download_to_file, fetch_bytes, DownloadState};

const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
const QUILT_META: &str = "https://meta.quiltmc.org/v3";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const NEOFORGE_LEGACY_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/forge";

pub fn loader_label(loader: &str) -> &'static str {
    match loader {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        _ => "Vanilla",
    }
}

fn xml_versions(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + "<version>".len()..];
        let Some(end) = after.find("</version>") else { break };
        let version = after[..end].trim();
        if !version.is_empty() {
            out.push(version.to_string());
        }
        rest = &after[end + "</version>".len()..];
    }
    out
}

async fn fetch_json(client: &reqwest::Client, url: &str, state: &DownloadState) -> Result<Value, String> {
    let bytes = fetch_bytes(client, url, 8 * 1024 * 1024, state).await?;
    serde_json::from_slice(&bytes).map_err(|err| format!("Некорректный ответ {url}: {err}"))
}

async fn fetch_text(client: &reqwest::Client, url: &str, state: &DownloadState) -> Result<String, String> {
    let bytes = fetch_bytes(client, url, 8 * 1024 * 1024, state).await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn loader_prefix_for_mc(mc: &str) -> String {
    let parts: Vec<&str> = mc.split('.').collect();
    if parts.first() == Some(&"1") && parts.len() >= 3 {
        format!("{}.{}.", parts[1], parts[2])
    } else if parts.first() == Some(&"1") && parts.len() == 2 {
        format!("{}.0.", parts[1])
    } else {
        format!("{mc}.")
    }
}

/// Список доступных версий загрузчика для указанной версии Minecraft.
#[tauri::command]
pub async fn list_loader_versions(
    mc: String,
    loader: String,
    state: tauri::State<'_, Arc<DownloadState>>,
) -> Result<Vec<String>, String> {
    let client = api::client(Duration::from_secs(20))?;
    let versions = match loader.as_str() {
        "fabric" => {
            let url = format!("{FABRIC_META}/versions/loader/{mc}");
            let data = fetch_json(&client, &url, state.inner()).await?;
            data.as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item["loader"]["version"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        }
        "quilt" => {
            let url = format!("{QUILT_META}/versions/loader/{mc}");
            let data = fetch_json(&client, &url, state.inner()).await?;
            data.as_array()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item["loader"]["version"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        }
        "forge" => {
            let xml = fetch_text(&client, &format!("{FORGE_MAVEN}/maven-metadata.xml"), state.inner()).await?;
            let prefix = format!("{mc}-");
            xml_versions(&xml)
                .into_iter()
                .filter_map(|v| v.strip_prefix(&prefix).map(str::to_string))
                .collect()
        }
        "neoforge" => {
            let (url, legacy) = if mc == "1.20.1" {
                (format!("{NEOFORGE_LEGACY_MAVEN}/maven-metadata.xml"), true)
            } else {
                (format!("{NEOFORGE_MAVEN}/maven-metadata.xml"), false)
            };
            let xml = fetch_text(&client, &url, state.inner()).await?;
            let all = xml_versions(&xml);
            let prefix = if legacy { format!("{mc}-") } else { loader_prefix_for_mc(&mc) };
            let filtered: Vec<String> = all
                .iter()
                .filter(|v| v.starts_with(&prefix))
                .map(|v| if legacy { v[prefix.len()..].to_string() } else { v.clone() })
                .collect();
            if filtered.is_empty() {
                all
            } else {
                filtered
            }
        }
        _ => Vec::new(),
    };
    let mut versions = versions;
    versions.reverse();
    Ok(versions)
}

async fn install_meta_loader(
    client: &reqwest::Client,
    game_dir: &Path,
    mc: &str,
    loader: &str,
    loader_version: &str,
    state: &DownloadState,
    rep: &Reporter,
    base: &str,
    preferred: &str,
) -> Result<String, String> {
    let requested = loader_version.trim().to_string();
    let listing_url = format!("{base}/versions/loader/{mc}");
    let data = fetch_json(client, &listing_url, state).await?;
    let items = data.as_array().cloned().unwrap_or_default();
    let chosen = if !requested.is_empty() {
        // Пользователь мог указать точную версию — доверяем ей.
        requested
    } else if loader == "fabric" {
        items
            .iter()
            .find(|item| item["loader"]["stable"].as_bool() == Some(true))
            .or_else(|| items.first())
            .and_then(|item| item["loader"]["version"].as_str().map(str::to_string))
            .ok_or_else(|| "Не удалось определить версию Fabric для этой версии Minecraft".to_string())?
    } else {
        items
            .first()
            .and_then(|item| item["loader"]["version"].as_str().map(str::to_string))
            .ok_or_else(|| "Не удалось определить версию Quilt для этой версии Minecraft".to_string())?
    };
    rep.launch(LaunchStatus::Preparing, 90, format!("{preferred} {chosen}…"));
    let profile_url = format!("{base}/versions/loader/{mc}/{chosen}/profile/json");
    let profile = fetch_json(client, &profile_url, state).await?;
    let id = profile["id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{loader}-loader-{chosen}-{mc}"));
    if !crate::security::integrity::is_safe_profile_id(&id) {
        return Err(format!("Некорректный идентификатор версии загрузчика: {id}"));
    }
    let dir = game_dir.join("versions").join(&id);
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку версии: {err}"))?;
    let json = serde_json::to_string_pretty(&profile).map_err(|err| err.to_string())?;
    fs::write(dir.join(format!("{id}.json")), json)
        .map_err(|err| format!("Не удалось сохранить профиль загрузчика: {err}"))?;
    Ok(id)
}

fn scan_installed_versions(game_dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(game_dir.join("versions")) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

fn version_inherits(game_dir: &Path, id: &str) -> Option<String> {
    let path = game_dir.join("versions").join(id).join(format!("{id}.json"));
    let text = fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value["inheritsFrom"].as_str().map(str::to_string)
}

#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
fn hide_window(_command: &mut Command) {}

fn run_installer(java_exe: &Path, installer: &Path, game_dir: &Path, rep: &Reporter) -> Result<(), String> {
    fs::create_dir_all(game_dir).map_err(|err| format!("Не удалось создать папку игры: {err}"))?;
    let profiles = game_dir.join("launcher_profiles.json");
    if !profiles.exists() {
        let _ = fs::write(&profiles, "{\"profiles\":{}}");
    }
    let mut command = Command::new(java_exe);
    command
        .arg("-jar")
        .arg(installer)
        .arg("--installClient")
        .arg(game_dir)
        .current_dir(game_dir)
        .stdin(std::process::Stdio::null());
    hide_window(&mut command);
    rep.launch(LaunchStatus::Preparing, 92, format!("Установщик {}…", installer.file_name().and_then(|n| n.to_str()).unwrap_or("загрузчика")));
    let output = command
        .output()
        .map_err(|err| format!("Не удалось запустить установщик загрузчика: {err}"))?;
    if !output.status.success() {
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let tail: Vec<&str> = text.lines().rev().take(12).collect();
        return Err(format!(
            "Установщик загрузчика завершился с ошибкой ({}). {}",
            output.status.code().map(|c| c.to_string()).unwrap_or_else(|| "?".into()),
            tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
        ));
    }
    Ok(())
}

async fn install_forge_family(
    client: &reqwest::Client,
    game_dir: &Path,
    mc: &str,
    loader: &str,
    loader_version: &str,
    java_exe: &Path,
    state: &DownloadState,
    rep: &Reporter,
) -> Result<String, String> {
    let legacy = loader == "neoforge" && mc == "1.20.1";
    let (meta_url, artifact_base) = if loader == "forge" {
        (format!("{FORGE_MAVEN}/maven-metadata.xml"), FORGE_MAVEN.to_string())
    } else if legacy {
        (format!("{NEOFORGE_LEGACY_MAVEN}/maven-metadata.xml"), NEOFORGE_LEGACY_MAVEN.to_string())
    } else {
        (format!("{NEOFORGE_MAVEN}/maven-metadata.xml"), NEOFORGE_MAVEN.to_string())
    };
    let xml = fetch_text(client, &meta_url, state).await?;
    let all = xml_versions(&xml);
    let full_version = if loader == "forge" {
        let prefix = format!("{mc}-");
        let requested = loader_version.trim();
        if !requested.is_empty() {
            let candidate = if requested.starts_with(&prefix) { requested.to_string() } else { format!("{prefix}{requested}") };
            if !all.contains(&candidate) {
                return Err(format!("Forge {requested} для Minecraft {mc} не найден"));
            }
            candidate
        } else {
            all.iter()
                .rev()
                .find(|v| v.starts_with(&prefix) && !v.contains("beta"))
                .or_else(|| all.iter().rev().find(|v| v.starts_with(&prefix)))
                .cloned()
                .ok_or_else(|| format!("Forge для Minecraft {mc} не найден в maven"))?
        }
    } else {
        let prefix = if legacy { format!("{mc}-") } else { loader_prefix_for_mc(mc) };
        let requested = loader_version.trim();
        if !requested.is_empty() {
            let candidate = if requested.starts_with(&prefix) || legacy {
                if all.contains(&requested.to_string()) { requested.to_string() } else { format!("{prefix}{requested}") }
            } else {
                requested.to_string()
            };
            if !all.contains(&candidate) {
                return Err(format!("NeoForge {requested} для Minecraft {mc} не найден"));
            }
            candidate
        } else {
            let filtered: Vec<&String> = all.iter().filter(|v| v.starts_with(&prefix) && !v.contains("beta")).collect();
            filtered
                .last()
                .copied()
                .cloned()
                .or_else(|| all.iter().rev().find(|v| v.starts_with(&prefix)).cloned())
                .ok_or_else(|| format!("NeoForge для Minecraft {mc} не найден в maven"))?
        }
    };
    let file_name = if legacy {
        format!("forge-{full_version}-installer.jar")
    } else if loader == "forge" {
        format!("forge-{full_version}-installer.jar")
    } else {
        format!("neoforge-{full_version}-installer.jar")
    };
    let url = format!("{artifact_base}/{full_version}/{file_name}");
    let installers_dir = game_dir.join("installers");
    fs::create_dir_all(&installers_dir).map_err(|err| format!("Не удалось создать папку установщиков: {err}"))?;
    let installer = installers_dir.join(&file_name);
    rep.launch(LaunchStatus::Downloading, 86, format!("Скачивание {}…", file_name));
    download_to_file(client, &url, &installer, None, 64 * 1024 * 1024, state).await?;

    let before = scan_installed_versions(game_dir);
    let java = java_exe.to_path_buf();
    let dir = game_dir.to_path_buf();
    let jar = installer.clone();
    let rep_clone = rep.clone();
    tokio::task::spawn_blocking(move || run_installer(&java, &jar, &dir, &rep_clone))
        .await
        .map_err(|err| format!("Установщик не завершился: {err}"))??;

    let after = scan_installed_versions(game_dir);
    let mut candidates: Vec<String> = after
        .into_iter()
        .filter(|id| !before.contains(id))
        .filter(|id| version_inherits(game_dir, id).as_deref() == Some(mc))
        .collect();
    if candidates.is_empty() {
        candidates = scan_installed_versions(game_dir)
            .into_iter()
            .filter(|id| version_inherits(game_dir, id).as_deref() == Some(mc))
            .filter(|id| {
                let lower = id.to_lowercase();
                if loader == "forge" {
                    lower.contains("forge") && !lower.contains("neoforge")
                } else {
                    lower.contains("neoforge")
                }
            })
            .collect();
    }
    candidates.sort();
    candidates
        .pop()
        .ok_or_else(|| format!("Установщик {} не создал версию Minecraft {mc}", loader_label(loader)))
}

/// Установить загрузчик для уже установленной ванильной версии.
/// Возвращает идентификатор итоговой версии в `versions/`.
pub async fn ensure_loader(
    game_dir: &Path,
    mc: &str,
    loader: &str,
    loader_version: &str,
    java_exe: &Path,
    state: &Arc<DownloadState>,
    rep: &Reporter,
) -> Result<String, String> {
    let client = api::client(Duration::from_secs(30))?;
    match loader {
        "" | "vanilla" => Ok(mc.to_string()),
        "fabric" => {
            install_meta_loader(&client, game_dir, mc, "fabric", loader_version, state, rep, FABRIC_META, "Fabric").await
        }
        "quilt" => {
            install_meta_loader(&client, game_dir, mc, "quilt", loader_version, state, rep, QUILT_META, "Quilt").await
        }
        "forge" | "neoforge" => {
            install_forge_family(&client, game_dir, mc, loader, loader_version, java_exe, state, rep).await
        }
        other => Err(format!("Неизвестный загрузчик «{other}»")),
    }
}

/// Переустановить загрузчик, даже если версия уже есть (кнопка в UI).
#[tauri::command]
pub async fn install_loader(
    app: tauri::AppHandle,
    mc: String,
    loader: String,
    loader_version: Option<String>,
    java_path: Option<String>,
) -> Result<String, String> {
    let config = crate::core::config::load_config_inner(&app);
    let game_dir = PathBuf::from(&config.game_dir);
    let state = Arc::new(DownloadState::default());
    let rep = Reporter::new(app.clone());
    let version = loader_version.unwrap_or_default();
    let java = match java_path.filter(|p| !p.trim().is_empty()) {
        Some(path) => PathBuf::from(path),
        None => crate::java::manager::ensure_java_inner(&app, &mc, &config, &state, &rep, &game_dir).await?,
    };
    rep.launch(LaunchStatus::Preparing, 85, format!("Установка {}…", loader_label(&loader)));
    ensure_loader(&game_dir, &mc, &loader, &version, &java, &state, &rep).await
}
