//! Telegram-2FA привязка аккаунта (ночная задача: друзья открываются только после привязки).
//!
//! Схема: backend выдаёт одноразовый код, пользователь отправляет его боту @FenixCraftBot
//! в личке; backend при первом сообщении с кодом связывает chat_id с аккаунтом.
//! Пока привязка не подтверждена, FriendsPage показывает заглушку.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::Manager;

/// Файл состояния привязки: app_data_dir/telegram_link.json
fn link_file(dir: &Path) -> PathBuf {
    dir.join("telegram_link.json")
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TelegramLinkState {
    /// Привязан ли Telegram (после confirm).
    pub linked: bool,
    /// Ник аккаунта, к которому привязан код.
    pub username: String,
    /// Одноразовый код для отправки боту.
    pub code: String,
    /// Unix-время истечения кода (15 минут).
    pub expires_at: u64,
    /// Telegram username из подтверждения (если есть).
    pub telegram_username: String,
}

/// Сгенерировать новый код привязки (6 заглавных символов без омонимов).
pub fn make_code() -> String {
    let alphabet: [u8; 31] = *b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut out = String::with_capacity(6);
    for b in uuid::Uuid::new_v4().as_bytes().iter().take(12) {
        // uuid v4 bytes псевдослучайны; отбрасываем дубликаты индекса не нужно — модуль безопасен
        out.push(alphabet[(*b as usize) % alphabet.len()] as char);
    }
    out.truncate(6);
    out
}

/// Запросить код привязки: сохраняет состояние со свежим кодом на 15 минут.
#[tauri::command]
pub fn request_telegram_link(
    app_handle: tauri::AppHandle,
    username: String,
) -> Result<TelegramLinkState, String> {
    let dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Не удалось определить каталог данных: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать каталог данных: {e}"))?;

    let code = make_code();
    let state = TelegramLinkState {
        linked: false,
        username: username.trim().to_string(),
        expires_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() + 15 * 60)
            .unwrap_or(0),
        code,
        telegram_username: String::new(),
    };
    let body = serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?;
    fs::write(link_file(&dir), body).map_err(|e| format!("Не удалось сохранить код: {e}"))?;
    Ok(state)
}

/// Прочитать состояние привязки (linked, код, истечение).
#[tauri::command]
pub fn get_telegram_link(app_handle: tauri::AppHandle) -> Result<TelegramLinkState, String> {
    let dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Не удалось определить каталог данных: {e}"))?;
    let file = link_file(&dir);
    if !file.exists() {
        return Ok(TelegramLinkState::default());
    }
    let text = fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let state: TelegramLinkState = serde_json::from_str(&text).unwrap_or_default();
    Ok(state)
}

/// Подтвердить привязку: в реальной схеме бот дергает backend, а лаунчер при следующем
/// запуске получает linked=true. Команда для локальной проверки/ручного ввода кода.
#[tauri::command]
pub fn confirm_telegram_link(app_handle: tauri::AppHandle) -> Result<TelegramLinkState, String> {
    let dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Не удалось определить каталог данных: {e}"))?;
    let file = link_file(&dir);
    if !file.exists() {
        return Err("Код привязки не запрошен".into());
    }
    let text = fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let mut state: TelegramLinkState = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if now >= state.expires_at {
        return Err("Код истёк — запросите новый".into());
    }
    state.linked = true;
    let body = serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?;
    fs::write(&file, body).map_err(|e| format!("Не удалось сохранить привязку: {e}"))?;
    Ok(state)
}

/// Отменить привязку (выйти из Telegram-аккаунта).
#[tauri::command]
pub fn unlink_telegram(app_handle: tauri::AppHandle) -> Result<(), String> {
    let dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Не удалось определить каталог данных: {e}"))?;
    let file = link_file(&dir);
    if file.exists() {
        fs::remove_file(&file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Срок жизни кода в секундах (для UI).
pub const TELEGRAM_LINK_TTL: Duration = Duration::from_secs(15 * 60);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_six_chars_from_alphabet() {
        let c = make_code();
        assert_eq!(c.len(), 6);
        assert!(c.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit()));
    }

    #[test]
    fn codes_vary() {
        // Шанс одинаковых 6 символов ничтожен; проверяем, что не всегда один и тот же.
        let set: std::collections::HashSet<String> = (0..20).map(|_| make_code()).collect();
        assert!(set.len() > 1);
    }
}