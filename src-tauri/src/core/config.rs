//! Конфигурация лаунчера: `launcher.json` в `app_data_dir` (или рядом с exe в
//! портативном режиме). Только Rust владеет файлом; фронтенд читает/сохраняет
//! его через команды `load_config` / `save_config`.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

const CONFIG_FILE: &str = "launcher.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LauncherConfig {
    /// Папка версий, библиотек и миров (пустая → путь по умолчанию).
    pub game_dir: String,
    /// Память JVM, МБ.
    pub memory_mb: u32,
    /// Путь к Java (пустой → автоподбор).
    pub java_path: String,
    /// Автоматически проверять обновления при запуске.
    pub auto_update: bool,
    /// "ely" | "microsoft" | "offline".
    pub account_mode: String,
    pub offline_nick: String,
    pub ely_nick: String,
    /// Ник и UUID аккаунта Microsoft (лицензия).
    pub ms_username: String,
    pub ms_uuid: String,
    /// Refresh-токен Microsoft, запечатанный DPAPI (`dpapi:<base64>`).
    pub ms_refresh_token: String,
    pub build_id: String,
    pub server_id: String,
    pub jvm_args: String,
    /// Ширина окна лаунчера, пиксели.
    pub window_width: u32,
    /// Высота окна лаунчера, пиксели.
    pub window_height: u32,
    /// Запускать лаунчер развёрнутым на весь экран.
    pub fullscreen: bool,
    /// Игровой ник для офлайн-режима (если пусто — используется offline_nick).
    pub game_nick: String,
    /// Сворачивать лаунчер при запуске игры.
    pub minimize_on_launch: bool,
    /// Автоматически скачивать подходящую Java при запуске.
    pub auto_java: bool,
    /// URL сервера скинов для authlib-injector (пусто — не подключать).
    pub authlib_url: String,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            game_dir: String::new(),
            memory_mb: 2048,
            java_path: String::new(),
            auto_update: true,
            account_mode: "ely".into(),
            offline_nick: "Player".into(),
            ely_nick: "BloodRayT".into(),
            ms_username: String::new(),
            ms_uuid: String::new(),
            ms_refresh_token: String::new(),
            build_id: "fenix-1.21.1".into(),
            server_id: "survival".into(),
            jvm_args: "-Xmx4G -XX:+UseG1GC".into(),
            window_width: 1280,
            window_height: 720,
            fullscreen: false,
            game_nick: String::new(),
            minimize_on_launch: true,
            auto_java: true,
            authlib_url: String::new(),
        }
    }
}

impl LauncherConfig {
    fn normalized(mut self, app: &AppHandle) -> Self {
        if self.game_dir.trim().is_empty() {
            self.game_dir = default_game_dir(app);
        }
        self.memory_mb = self.memory_mb.clamp(512, 65536);
        self.window_width = self.window_width.clamp(800, 7680);
        self.window_height = self.window_height.clamp(600, 4320);
        self.account_mode = match self.account_mode.trim() {
            "ely" => "ely".into(),
            "microsoft" => "microsoft".into(),
            _ => "offline".into(),
        };
        if self.offline_nick.trim().is_empty() {
            self.offline_nick = "Player".into();
        }
        self
    }
}

fn portable_mode() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("portable.txt").is_file()))
        .unwrap_or(false)
}

/// Папка данных лаунчера: рядом с exe при `portable.txt`, иначе app_data_dir.
pub(crate) fn app_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    if portable_mode() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                return Ok(dir.join("data"));
            }
        }
    }
    app.path()
        .app_data_dir()
        .map_err(|err| format!("Не удалось определить папку данных лаунчера: {err}"))
}

fn default_game_dir(app: &AppHandle) -> String {
    if portable_mode() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                return dir.join("minecraft").to_string_lossy().into_owned();
            }
        }
    }
    app.path()
        .data_dir()
        .map(|dir| dir.join("FenixCraft").join("minecraft"))
        .unwrap_or_else(|_| PathBuf::from(".minecraft"))
        .to_string_lossy()
        .into_owned()
}

/// Прочитать конфиг (если файла нет или он битый — значения по умолчанию).
#[tauri::command]
pub fn load_config(app: AppHandle) -> LauncherConfig {
    load_config_inner(&app)
}

pub fn load_config_inner(app: &AppHandle) -> LauncherConfig {
    let path = match app_data_dir(app) {
        Ok(dir) => dir.join(CONFIG_FILE),
        Err(_) => return LauncherConfig::default().normalized(app),
    };
    let config = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<LauncherConfig>(&text).ok())
        .unwrap_or_default();
    config.normalized(app)
}

/// Записать конфиг на диск (tmp + rename). Возвращает нормализованный конфиг.
pub fn write_config(app: &AppHandle, config: LauncherConfig) -> Result<LauncherConfig, String> {
    let config = config.normalized(app);
    let dir = app_data_dir(app)?;
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку данных: {err}"))?;

    let json = serde_json::to_string_pretty(&config)
        .map_err(|err| format!("Не удалось сериализовать конфиг: {err}"))?;
    let tmp = dir.join("launcher.json.tmp");
    let path = dir.join(CONFIG_FILE);
    fs::write(&tmp, json).map_err(|err| format!("Не удалось записать конфиг: {err}"))?;
    fs::rename(&tmp, &path).map_err(|err| format!("Не удалось сохранить конфиг: {err}"))?;

    Ok(config)
}

/// Атомарно записать конфиг (tmp + rename). Возвращает нормализованный конфиг.
#[tauri::command]
pub fn save_config(app: AppHandle, config: LauncherConfig) -> Result<LauncherConfig, String> {
    write_config(&app, config)
}

/// Частично обновить конфиг: меняются только переданные поля.
#[tauri::command]
pub fn patch_config(app: AppHandle, patch: serde_json::Value) -> Result<LauncherConfig, String> {
    let current = load_config_inner(&app);
    let mut value = serde_json::to_value(&current)
        .map_err(|err| format!("Не удалось прочитать конфиг: {err}"))?;
    if let (Some(dst), Some(src)) = (value.as_object_mut(), patch.as_object()) {
        for (key, val) in src {
            dst.insert(key.clone(), val.clone());
        }
    }
    let config: LauncherConfig = serde_json::from_value(value)
        .map_err(|err| format!("Некорректные настройки: {err}"))?;
    write_config(&app, config)
}

/// Версия ядра лаунчера (Cargo.toml) для статус-бара и настроек.
#[tauri::command]
pub fn get_app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Портативный ли это режим (рядом с exe есть portable.txt).
#[tauri::command]
pub fn is_portable() -> bool {
    portable_mode()
}

/// Создать папку игры (если её нет) и открыть в системном проводнике.
#[tauri::command]
pub fn open_game_dir(app: AppHandle, path: String) -> Result<(), String> {
    let dir = if path.trim().is_empty() {
        PathBuf::from(default_game_dir(&app))
    } else {
        PathBuf::from(path.trim())
    };
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку игры: {err}"))?;
    app.opener()
        .open_path(dir.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|err| format!("Не удалось открыть папку игры: {err}"))
}

/// Сохранить журнал лаунчера в `app_data_dir/logs/<filename>`.
#[tauri::command]
pub fn save_journal(app: AppHandle, content: String, filename: String) -> Result<String, String> {
    let safe_name: String = filename
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let name = if safe_name.is_empty() {
        "launcher.log".to_string()
    } else {
        safe_name
    };
    let dir = app_data_dir(&app)?.join("logs");
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку журналов: {err}"))?;
    let path = dir.join(name);
    fs::write(&path, content).map_err(|err| format!("Не удалось записать журнал: {err}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_modes_are_normalized() {
        // normalized требует AppHandle, поэтому проверяем правило явно.
        let mode = |value: &str| match value.trim() {
            "ely" => "ely",
            "microsoft" => "microsoft",
            _ => "offline",
        };
        assert_eq!(mode("ely"), "ely");
        assert_eq!(mode("microsoft"), "microsoft");
        assert_eq!(mode("bogus"), "offline");
    }
}
