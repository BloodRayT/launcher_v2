//! Новости FenixCraft со стены ВК (`https://vk.ru/fenixcraft`).
//!
//! Посты агрегирует бекенд (`GET {BACKEND}/news`), лаунчер только показывает.
//! Если сервер недоступен — отдаём встроенный запасной набор, чтобы страница
//! не пустовала офлайн. Формат поста совпадает с `vk_post_to_card` в бекенде.

use serde::{Deserialize, Serialize};
use tauri::command;

use crate::net::api;

/// Один пост со стены ВК в виде карточки новостной ленты.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsPost {
    /// Метка типа: обновление / ивент / стрим / другое.
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub title: String,
    /// Текст поста (может быть пустым, если есть картинка).
    #[serde(default)]
    pub text: String,
    /// Дата публикации в виде строки из бекенда.
    #[serde(default)]
    pub date: String,
    /// Прямая ссылка на картинку поста (если есть).
    #[serde(default)]
    pub image: String,
    /// Ссылка на пост ВК.
    #[serde(default)]
    pub url: String,
}

/// Ответ ленты: источник (бекенд или офлайн-фолбэк) и сами посты.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsFeed {
    /// "backend" — посты с сервера, "offline" — встроенный запасной набор.
    pub source: &'static str,
    pub posts: Vec<NewsPost>,
}

#[derive(Debug, Deserialize)]
struct BackendNewsResponse {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    posts: Vec<NewsPost>,
}

/// Запасные новости на случай недоступности бекенда.
fn fallback_feed() -> NewsFeed {
    NewsFeed {
        source: "offline",
        posts: vec![
            NewsPost {
                tag: "обновление".into(),
                title: "FenixCraft 1.21.1: NeoForge + Iris".into(),
                text: "Официальная сборка с шейдерами и оптимизацией уже в лаунчере. Выберите её во вкладке «Сборки» и играйте.".into(),
                date: "".into(),
                image: "".into(),
                url: "https://fenixcraft.ru".into(),
            },
            NewsPost {
                tag: "ивент".into(),
                title: "Ежедневные кейсы за игру".into(),
                text: "Играйте на сервере и получайте бесплатные кейсы: один — за 60 минут, с другом — за 30. До пяти в день.".into(),
                date: "".into(),
                image: "".into(),
                url: "https://fenixcraft.ru".into(),
            },
            NewsPost {
                tag: "новость".into(),
                title: "Лаунчер v2 уже в разработке".into(),
                text: "Новый лаунчер: FT coins, Clan-система, кейсы, синхронизация модов и автоподбор Java.".into(),
                date: "".into(),
                image: "".into(),
                url: "https://github.com/BloodRayT/launcher_v2".into(),
            },
        ],
    }
}

/// Получить ленту новостей. Команда не падает: при любой сетевой ошибке
/// возвращается офлайн-набор с `source: "offline"`.
#[command]
pub async fn get_news() -> NewsFeed {
    let Ok(client) = api::client(std::time::Duration::from_secs(10)) else {
        return fallback_feed();
    };
    let url = format!("{}/news", api::backend_base());
    let Ok(response) = client.get(&url).send().await else {
        return fallback_feed();
    };
    if !response.status().is_success() {
        return fallback_feed();
    }
    let Ok(payload) = response.json::<BackendNewsResponse>().await else {
        return fallback_feed();
    };
    if !payload.success || payload.posts.is_empty() {
        return fallback_feed();
    }
    NewsFeed {
        source: "backend",
        posts: payload.posts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_feed_is_not_empty_and_wellformed() {
        let feed = fallback_feed();
        assert_eq!(feed.source, "offline");
        assert!(!feed.posts.is_empty());
        for post in &feed.posts {
            assert!(!post.title.is_empty(), "у карточки должен быть заголовок");
        }
    }

    #[test]
    fn backend_payload_is_parsed_from_snake_case_fields() {
        let payload: BackendNewsResponse = serde_json::from_str(
            r#"{"success":true,"posts":[{"tag":"ивент","title":"Праздник","text":"","date":"2026-12-29","image":"https://x/i.png","url":"https://vk.com/wall-1"}]}"#,
        )
        .unwrap();
        assert!(payload.success);
        assert_eq!(payload.posts.len(), 1);
        assert_eq!(payload.posts[0].title, "Праздник");
        assert_eq!(payload.posts[0].image, "https://x/i.png");
    }
}