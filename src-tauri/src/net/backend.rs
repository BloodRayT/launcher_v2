//! Единый клиент REST-контракта бекенда `fenixcraft.ru/api/launcher/...`.
//! Серверные разделы (соцсеть, кланы, чат, ивенты, админка, фидбек, публикация
//! сборок) пока могут быть не развёрнуты: на 404/сетевой сбой читающие команды
//! возвращают `{"unsupported": true, "available": false}`, а изменяющие — ошибку.

use std::time::Duration;

use serde_json::{json, Value};

use crate::net::api;

/// Ответ бекенда: HTTP-статус и разобранный JSON.
#[derive(Debug, Clone)]
pub struct BackendResponse {
    pub status: u16,
    pub body: Value,
    /// Сервер недоступен или ответил 404 (раздел ещё не реализован на бекенде).
    pub unsupported: bool,
}

fn url_for(path: &str) -> Result<String, String> {
    let path = path.trim();
    if !path.starts_with('/') || path.starts_with("//") || path.contains("..") {
        return Err(format!("Недопустимый путь API: {path}"));
    }
    // Небольшая защита от подмены пути вне /api/launcher.
    if path.contains('\\') || path.contains(' ') {
        return Err(format!("Недопустимый путь API: {path}"));
    }
    Ok(format!("{}{path}", api::backend_base()))
}

/// Вызвать бекенд. `method` — GET/POST/PUT/DELETE/PATCH.
pub async fn call(
    method: &str,
    path: &str,
    body: Option<Value>,
    timeout_secs: u64,
) -> Result<BackendResponse, String> {
    let url = url_for(path)?;
    dispatch(method, url, body, None, timeout_secs).await
}

/// Вызвать бекенд с Bearer-токеном (админ-кабинет: /panel/* и /admin/*).
/// Тот же контракт, что и у [`call`], плюс заголовок Authorization.
pub async fn call_auth(
    method: &str,
    path: &str,
    body: Option<Value>,
    token: Option<&str>,
    timeout_secs: u64,
) -> Result<BackendResponse, String> {
    let url = url_for(path)?;
    dispatch(method, url, body, token, timeout_secs).await
}

async fn dispatch(
    method: &str,
    url: String,
    body: Option<Value>,
    token: Option<&str>,
    timeout_secs: u64,
) -> Result<BackendResponse, String> {
    let client = api::client(Duration::from_secs(timeout_secs.clamp(3, 120)))?;
    let mut request = match method.to_ascii_uppercase().as_str() {
        "GET" => client.get(&url),
        "POST" => client.post(&url),
        "PUT" => client.put(&url),
        "DELETE" => client.delete(&url),
        "PATCH" => client.patch(&url),
        other => return Err(format!("Неподдерживаемый метод API: {other}")),
    };
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(payload) = body {
        request = request.json(&payload);
    }
    let response = match request.send().await {
        Ok(response) => response,
        Err(err) => {
            return Ok(BackendResponse {
                status: 0,
                body: json!({
                    "unsupported": true,
                    "available": false,
                    "error": format!("Сервер недоступен: {err}")
                }),
                unsupported: true,
            });
        }
    };
    let status = response.status().as_u16();
    let body = response.json::<Value>().await.unwrap_or(Value::Null);
    let unsupported = matches!(status, 404 | 405 | 501) || status == 0;
    let body = if unsupported {
        let mut map = body.as_object().cloned().unwrap_or_default();
        map.insert("unsupported".into(), Value::Bool(true));
        map.insert("available".into(), Value::Bool(false));
        if !map.contains_key("error") {
            map.insert(
                "error".into(),
                Value::String("Раздел пока не подключён на сервере".into()),
            );
        }
        Value::Object(map)
    } else {
        body
    };
    Ok(BackendResponse {
        status,
        body,
        unsupported,
    })
}

/// GET с мягким фоллбеком: при недоступности/404 возвращает `{"available": false}`.
pub async fn get_or_fallback(path: &str, params: &[(&str, String)]) -> Value {
    let mut query = String::new();
    for (key, value) in params {
        if value.is_empty() {
            continue;
        }
        query.push(if query.is_empty() { '?' } else { '&' });
        query.push_str(&urlencoding(key));
        query.push('=');
        query.push_str(&urlencoding(value));
    }
    match call("GET", &format!("{path}{query}"), None, 15).await {
        Ok(resp) if !resp.unsupported && resp.status < 400 => resp.body,
        Ok(resp) => resp.body,
        Err(err) => json!({"unsupported": true, "available": false, "error": err}),
    }
}

/// Изменяющий запрос: ошибки возвращаем текстом для UI.
pub async fn mutate(method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    let resp = call(method, path, body, 25).await?;
    if resp.unsupported {
        let message = resp
            .body
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Раздел пока не подключён на сервере");
        return Err(message.to_string());
    }
    if resp.status >= 400 {
        let message = resp
            .body
            .get("error")
            .or_else(|| resp.body.get("errorMessage"))
            .and_then(Value::as_str)
            .unwrap_or("Сервер отклонил запрос");
        return Err(message.to_string());
    }
    Ok(resp.body)
}

/// Минимальное URL-кодирование параметров запроса (без лишних зависимостей).
pub fn urlencoding(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_cannot_escape_api_prefix() {
        assert!(url_for("/modpacks").is_ok());
        assert!(url_for("modpacks").is_err());
        assert!(url_for("//evil.example/x").is_err());
        assert!(url_for("/../admin").is_err());
        assert!(url_for("/a b").is_err());
    }

    #[test]
    fn url_encoding_escapes_special_chars() {
        assert_eq!(urlencoding("Иван Иванов"), "%D0%98%D0%B2%D0%B0%D0%BD%20%D0%98%D0%B2%D0%B0%D0%BD%D0%BE%D0%B2");
        assert_eq!(urlencoding("a-b_c.d~"), "a-b_c.d~");
    }
}
