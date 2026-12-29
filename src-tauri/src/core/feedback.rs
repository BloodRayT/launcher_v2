//! Обратная связь: сбор очищенного журнала (личные строки, почта, IP, UUID и
//! длинные токены вырезаются) и отправка/чтение обращений через бекенд.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::core::config::load_config_inner;
use crate::net::backend;

const LOG_LIMIT: usize = 20_000;
const MAX_GAME_LOG_READ: u64 = 2_000_000;

struct Patterns {
    private: Regex,
    path_user: Regex,
    email: Regex,
    ip: Regex,
    uuid: Regex,
    token: Regex,
    problem: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| Patterns {
        private: Regex::new(
            r"(?i)\[CHAT]|Connecting to|accessToken|Session ID|Setting user|--username|--uuid|--accessToken",
        )
        .unwrap(),
        path_user: Regex::new(r"(?i)\b[a-z]:[\\/]+users[\\/]+[^\\/]+").unwrap(),
        email: Regex::new(r"[\w.+-]+@[\w-]+\.[\w.]+").unwrap(),
        ip: Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}(?::\d+)?\b").unwrap(),
        uuid: Regex::new(r"[0-9a-fA-F]{8}-(?:[0-9a-fA-F]{4}-){3}[0-9a-fA-F]{12}").unwrap(),
        token: Regex::new(r"[A-Za-z0-9_\-]{32,}").unwrap(),
        problem: Regex::new(r"\bERROR\b|FATAL|Exception|Caused by|Incompatible|requires|Fix:|Reason:|Ошибка|^\s+- ").unwrap(),
    })
}

fn is_private(line: &str) -> bool {
    patterns().private.is_match(line)
}

/// Очистить строку журнала от персональных данных.
pub fn clean_line(line: &str) -> String {
    let pats = patterns();
    let mut out = pats.path_user.replace_all(line, "…").into_owned();
    if let Ok(user) = std::env::var("USERNAME") {
        if user.len() > 2 {
            if let Ok(re) = regex::Regex::new(&format!("(?i){}", regex::escape(&user))) {
                out = re.replace_all(&out, "<пользователь>").into_owned();
            }
        }
    }
    out = pats.email.replace_all(&out, "<почта>").into_owned();
    out = pats.ip.replace_all(&out, "<адрес>").into_owned();
    out = pats.uuid.replace_all(&out, "<id>").into_owned();
    out = pats.token.replace_all(&out, "<скрыто>").into_owned();
    out.chars().take(220).collect()
}

fn clean_lines<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<String> {
    lines
        .filter(|line| !line.trim().is_empty() && !is_private(line))
        .map(clean_line)
        .collect()
}

fn latest_game_log(app: &AppHandle) -> Option<PathBuf> {
    let config = load_config_inner(app);
    let root = PathBuf::from(&config.game_dir);
    let mut candidates: Vec<PathBuf> = Vec::new();
    let direct = root.join("logs").join("latest.log");
    if direct.is_file() {
        candidates.push(direct);
    }
    if let Ok(entries) = fs::read_dir(root.join("instances")) {
        for entry in entries.flatten() {
            let log = entry.path().join("logs").join("latest.log");
            if log.is_file() {
                candidates.push(log);
            }
        }
    }
    candidates
        .into_iter()
        .filter_map(|path| {
            let mtime = fs::metadata(&path).ok().and_then(|m| m.modified().ok())?;
            Some((mtime, path))
        })
        .max_by_key(|(mtime, _)| *mtime)
        .map(|(_, path)| path)
}

/// Собрать текст для письма разработчику: журнал лаунчера, ошибки игры и хвост
/// последнего игрового лога. Личные строки и значения вырезаются.
#[tauri::command]
pub fn collect_feedback_log(app: AppHandle, history: Vec<String>) -> String {
    let mut out = vec![
        format!(
            "Windows {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
        String::new(),
        "=== Лаунчер ===".to_string(),
    ];
    let tail: Vec<&str> = history
        .iter()
        .rev()
        .take(80)
        .rev()
        .map(String::as_str)
        .collect();
    out.extend(clean_lines(tail.into_iter()));

    let Some(path) = latest_game_log(&app) else {
        out.push(String::new());
        out.push("Журнала игры нет: игра ещё не запускалась.".into());
        let text = out.join("\n");
        return text.chars().rev().take(LOG_LIMIT).collect::<String>().chars().rev().collect();
    };
    let mut file = match File::open(&path) {
        Ok(file) => file,
        Err(_) => return out.join("\n"),
    };
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = file.seek(SeekFrom::Start(size.saturating_sub(MAX_GAME_LOG_READ)));
    let mut raw = String::new();
    let _ = file.read_to_string(&mut raw);
    let game = clean_lines(raw.lines());
    let mut seen = std::collections::HashSet::new();
    let errors: Vec<String> = game
        .iter()
        .filter(|line| patterns().problem.is_match(line))
        .filter(|line| seen.insert((*line).clone()))
        .take(60)
        .cloned()
        .collect();

    let head: String = out.join("\n").chars().take(5000).collect();
    let middle: String = errors.join("\n").chars().take(6000).collect();
    let prefix = format!("{head}\n\n=== Ошибки игры ===\n{middle}\n\n=== Конец журнала игры ===\n");
    let remaining = LOG_LIMIT.saturating_sub(prefix.len());
    let tail_lines: Vec<String> = game
        .iter()
        .rev()
        .take(100)
        .rev()
        .cloned()
        .collect::<Vec<_>>();
    let tail_text = tail_lines.join("\n");
    let tail_chars: String = tail_text
        .chars()
        .rev()
        .take(remaining)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{prefix}{tail_chars}")
}

/// Отправить обращение разработчику вместе с очищенным журналом.
#[tauri::command]
pub async fn feedback_send(
    app: AppHandle,
    text: String,
    contact: Option<String>,
    history: Option<Vec<String>>,
) -> Result<Value, String> {
    let body = json!({
        "text": text.trim().chars().take(5000).collect::<String>(),
        "contact": contact.unwrap_or_default().chars().take(200).collect::<String>(),
        "log": collect_feedback_log(app.clone(), history.unwrap_or_default()),
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
    });
    backend::mutate("POST", "/feedback", Some(body)).await
}

#[tauri::command]
pub async fn feedback_mine() -> Value {
    backend::get_or_fallback("/feedback/mine", &[]).await
}

#[tauri::command]
pub async fn feedback_seen(upto: i64) -> Result<Value, String> {
    backend::mutate("POST", "/feedback/seen", Some(json!({ "upto": upto }))).await
}

#[tauri::command]
pub async fn feedback_inbox() -> Value {
    backend::get_or_fallback("/feedback", &[]).await
}

#[tauri::command]
pub async fn feedback_new() -> Value {
    backend::get_or_fallback("/feedback/new", &[]).await
}

#[tauri::command]
pub async fn feedback_mark(id: i64, done: bool) -> Result<Value, String> {
    backend::mutate("PUT", &format!("/feedback/{id}"), Some(json!({ "done": done }))).await
}

#[tauri::command]
pub async fn feedback_reply(id: i64, text: String) -> Result<Value, String> {
    backend::mutate(
        "POST",
        &format!("/feedback/{id}/reply"),
        Some(json!({ "text": text.trim().chars().take(4000).collect::<String>() })),
    )
    .await
}

#[tauri::command]
pub async fn feedback_reply_ai(id: i64) -> Result<Value, String> {
    backend::mutate("POST", &format!("/feedback/{id}/reply-ai"), Some(json!({}))).await
}

#[tauri::command]
pub async fn feedback_delete(id: i64) -> Result<Value, String> {
    backend::mutate("DELETE", &format!("/feedback/{id}"), None).await
}

/// Сохранить очищенный журнал в файл (например, для ручной отправки).
#[tauri::command]
pub fn save_feedback_log(app: AppHandle, history: Vec<String>) -> Result<String, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Не удалось определить папку данных: {err}"))?
        .join("logs");
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку логов: {err}"))?;
    let path = dir.join("feedback.txt");
    let text = collect_feedback_log(app, history);
    fs::write(&path, &text).map_err(|err| format!("Не удалось записать файл: {err}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_data_is_removed() {
        let line = "Connecting to play.fenixcraft.ru";
        assert!(is_private(line));
        let cleaned = clean_line(r"C:\Users\BloodRayT\AppData token 192.168.1.5 mail user@example.com");
        assert!(!cleaned.contains("BloodRayT"));
        assert!(!cleaned.contains("192.168.1.5"));
        assert!(!cleaned.contains("user@example.com"));
        let long = clean_line(&format!("abcd {}", "a".repeat(40)));
        assert!(long.contains("<скрыто>"));
    }
}
