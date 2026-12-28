//! Клиент API fenixcraft.ru: единая точка сборки HTTP-клиента и адрес бекенда.
//!
//! Бекенд агрегирует ВК, каталоги косметики, манифесты сборок и статусы.
//! Токен ВК живёт только на сервере, поэтому новости лаунчер тянет через него,
//! а не с api.vk.ru напрямую (там ещё и CORS мешает).

use std::time::Duration;

pub const BACKEND_URL: &str = "https://fenixcraft.ru/api/launcher";
pub const USER_AGENT: &str = "FenixCraftLauncher/0.1 (+https://fenixcraft.ru)";

/// Собрать HTTP-клиент с таймаутом и User-Agent (GitHub и бекенд его требуют).
pub fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(timeout)
        .user_agent(USER_AGENT)
        .build()
        .map_err(|err| format!("Не удалось создать HTTP-клиент: {err}"))
}

/// Нормализовать базовый URL бекенда (без завершающего слэша).
pub fn backend_base() -> String {
    BACKEND_URL.trim_end_matches('/').to_string()
}