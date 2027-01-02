//! Новости FenixCraft из двух источников: админ-панель бекенда (`GET {BACKEND}/news`)
//! и стена сообщества ВК из публичного виджета — ключ доступа для него не нужен
//! (порт подхода v1). Виджет отдаётся в Windows-1251, парсим HTML вручную.
//! Если оба источника пусты — отдаём встроенный запасной набор.
use serde::{Deserialize, Serialize};
use tauri::command;
use crate::net::api;

/// Публичный виджет стены сообщества fenixcraft (gid 48931528), без токена.
const VK_WIDGET_URL: &str = "https://vk.ru/widget_community.php?gid=48931528&mode=2&no_cover=1";
const VK_BASE_URL: &str = "https://vk.ru";
const BROWSER_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const MAX_WIDGET_BYTES: usize = 4 * 1024 * 1024;
const TITLE_LENGTH: usize = 70;
const NEWS_TAG: &str = "VK.RU/FENIXCRAFT";
const EMPTY_POST_TITLE: &str = "Запись сообщества";

/// Один пост ленты в виде карточки новостной ленты.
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
    /// "backend" — посты с сервера/ВК, "offline" — встроенный запасной набор.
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

/// Запасные новости на случай недоступности обоих источников.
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

fn decode_entities(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        output.push_str(&rest[..start]);
        rest = &rest[start..];
        let decoded = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let entity = &rest[1..end];
            let character = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => entity
                    .strip_prefix('#')
                    .and_then(|code| code.parse::<u32>().ok())
                    .and_then(char::from_u32),
            };
            character.map(|character| (character, end))
        });
        match decoded {
            Some((character, end)) => {
                output.push(character);
                rest = &rest[end + 1..];
            }
            None => {
                output.push('&');
                rest = &rest[1..];
            }
        }
    }
    output.push_str(rest);
    output
}

/// Убирает разметку. Ссылка «Показать полностью» удаляется, а скрытое ею продолжение остаётся.
fn html_to_text(html: &str) -> String {
    let mut output = String::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        output.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find('>') else {
            rest = "";
            break;
        };
        let tag = &rest[..=end];
        if tag.starts_with("<br") {
            output.push('\n');
        }
        // Эмодзи в записях VK заданы картинками, сам символ лежит в alt.
        if tag.starts_with("<img") {
            if let Some(alt) = tag.split("alt=\"").nth(1).and_then(|part| part.split('"').next()) {
                output.push_str(alt);
            }
        }
        rest = &rest[end + 1..];
        let closing = if tag.contains("PostTextMore") {
            Some("</button>")
        } else if tag.contains("wall_post_more") {
            Some("</a>")
        } else {
            None
        };
        if let Some(close) = closing.and_then(|name| Some(rest.find(name)? + name.len())) {
            rest = &rest[close..];
        }
    }
    output.push_str(rest);
    decode_entities(&output).trim().to_string()
}

/// Содержимое блока от открывающего тега с учётом вложенных `<div>`.
fn inner_div(block: &str, marker: &str) -> Option<String> {
    let marker_at = block.find(marker)?;
    let content_start = marker_at + block[marker_at..].find('>')? + 1;
    let content = &block[content_start..];
    let mut depth = 1usize;
    let mut position = 0usize;
    while position < content.len() {
        let next_open = content[position..].find("<div");
        let next_close = content[position..].find("</div>")?;
        match next_open {
            Some(open) if open < next_close => {
                depth += 1;
                position += open + "<div".len();
            }
            _ => {
                depth -= 1;
                if depth == 0 {
                    return Some(content[..position + next_close].to_string());
                }
                position += next_close + "</div>".len();
            }
        }
    }
    None
}

fn background_images(block: &str) -> Vec<String> {
    block
        .split("background-image: url(")
        .skip(1)
        .filter_map(|part| part.split(')').next())
        .map(decode_entities)
        .filter(|url| url.starts_with("https://"))
        .collect()
}

fn post_title(text: &str) -> String {
    let first_line = text.lines().map(str::trim).find(|line| !line.is_empty());
    match first_line {
        Some(line) => line.chars().take(TITLE_LENGTH).collect(),
        None => EMPTY_POST_TITLE.to_string(),
    }
}

fn parse_post(block: &str) -> Option<(u64, NewsPost)> {
    let date_at = block.find("wcommunity_post_date")?;
    let header = &block[date_at..];
    let href_at = header.find("href=\"")? + "href=\"".len();
    let path = header[href_at..].split('"').next()?;
    let id: u64 = path.rsplit('_').next()?.parse().ok()?;
    let date_start = header.find('>')? + 1;
    let date = html_to_text(&header[date_start..date_start + header[date_start..].find("</a>")?]);
    let text = inner_div(block, "class=\"wall_post_text")
        .map(|html| html_to_text(&html))
        .unwrap_or_default();
    let images = background_images(block);
    let post = NewsPost {
        tag: NEWS_TAG.into(),
        title: post_title(&text),
        text,
        date,
        image: images.first().cloned().unwrap_or_default(),
        url: format!("{VK_BASE_URL}{path}"),
    };
    // Пустые записи (без текста и картинки) в ленту не берём.
    if post.text.is_empty() && post.image.is_empty() {
        return None;
    }
    Some((id, post))
}

/// Разбирает страницу виджета. Закреплённые записи идут в ней первыми,
/// поэтому порядок задаётся номером записи: новые сначала.
pub fn parse_community_widget(html: &str) -> Vec<NewsPost> {
    let mut posts: Vec<(u64, NewsPost)> = html
        .split("class=\"wcommunity_post\"")
        .skip(1)
        .filter_map(parse_post)
        .collect();
    posts.sort_by_key(|(id, _)| std::cmp::Reverse(*id));
    posts.into_iter().map(|(_, post)| post).collect()
}

/// Стена ВК из публичного виджета сообщества (без токена, как в v1).
async fn fetch_vk_widget(client: &reqwest::Client) -> Vec<NewsPost> {
    let Ok(response) = client
        .get(VK_WIDGET_URL)
        .header("User-Agent", BROWSER_USER_AGENT)
        .header("Accept-Language", "ru-RU,ru;q=0.9")
        .send()
        .await
    else {
        return Vec::new();
    };
    if !response.status().is_success() {
        return Vec::new();
    }
    let Ok(bytes) = response.bytes().await else {
        return Vec::new();
    };
    let bytes = &bytes[..bytes.len().min(MAX_WIDGET_BYTES)];
    // Страница виджета отдаётся в кодировке Windows-1251.
    let (html, _, _) = encoding_rs::WINDOWS_1251.decode(&bytes);
    parse_community_widget(&html)
}

/// Посты админ-панели бекенда; при любой ошибке — пустой список.
async fn fetch_backend_posts(client: &reqwest::Client) -> Vec<NewsPost> {
    let url = format!("{}/news", api::backend_base());
    let Ok(response) = client.get(&url).send().await else {
        return Vec::new();
    };
    if !response.status().is_success() {
        return Vec::new();
    }
    let Ok(payload) = response.json::<BackendNewsResponse>().await else {
        return Vec::new();
    };
    if payload.success {
        payload.posts
    } else {
        Vec::new()
    }
}

/// Получить ленту новостей: админ-панель + стена ВК (виджет сообщества).
/// Команда не падает: при ошибке источника берём второй, при пустоте обоих —
/// офлайн-набор.
#[command]
pub async fn get_news() -> NewsFeed {
    let Ok(client) = api::client(std::time::Duration::from_secs(10)) else {
        return fallback_feed();
    };
    let (backend, vk) = tokio::join!(fetch_backend_posts(&client), fetch_vk_widget(&client));
    // Слияние: сначала админ-панель, затем стена ВК; дубликаты по ссылке отбрасываем.
    let mut posts = backend;
    let mut seen: Vec<String> = posts.iter().map(|post| post.url.clone()).collect();
    for post in vk {
        if !post.url.is_empty() && seen.contains(&post.url) {
            continue;
        }
        seen.push(post.url.clone());
        posts.push(post);
    }
    if posts.is_empty() {
        return fallback_feed();
    }
    NewsFeed {
        source: "backend",
        posts,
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

    #[test]
    fn widget_posts_are_parsed_and_sorted_newest_first() {
        let html = r#"<div id="page_wall_posts"><div class="wcommunity_post">
  <div class="wcommunity_post_header"><a class="wcommunity_post_date" href="/wall-48931528_100">1 января 2026 в 10:00</a></div>
  <div class="wall_post_cont"><div class="wall_post_text">Первый пост&amp;порт</div></div>
</div><div class="wcommunity_post">
  <div class="wcommunity_post_header"><a class="wcommunity_post_date" href="/wall-48931528_250">2 января 2026 в 12:00</a></div>
  <div class="wall_post_cont"><div class="wall_post_text">Второй пост</div>
  <div class="page_post_sized_thumbs"><a style="background-image: url(https://sun9-15.vkuserphoto.ru/a.jpg?size=604&amp;quality=95)"></a></div></div>
</div></div>"#;
        let posts = parse_community_widget(html);
        assert_eq!(posts.len(), 2);
        // Закреп/порядок виджета не важен — новые записи сверху.
        assert_eq!(posts[0].title, "Второй пост");
        assert_eq!(posts[1].title, "Первый пост&порт");
        assert_eq!(posts[0].url, "https://vk.ru/wall-48931528_250");
        assert_eq!(posts[0].image, "https://sun9-15.vkuserphoto.ru/a.jpg?size=604&quality=95");
        assert_eq!(posts[0].tag, NEWS_TAG);
        assert_eq!(posts[0].date, "2 января 2026 в 12:00");
    }

    #[test]
    fn widget_merge_deduplicates_by_url() {
        // Слияние проверяется на уровне чистых данных: один и тот же url — одна карточка.
        let mut posts = vec![NewsPost {
            tag: "новость".into(),
            title: "Из админки".into(),
            text: "".into(),
            date: "".into(),
            image: "".into(),
            url: "https://vk.ru/wall-48931528_250".into(),
        }];
        let vk = vec![NewsPost {
            tag: NEWS_TAG.into(),
            title: "Из ВК".into(),
            text: "".into(),
            date: "".into(),
            image: "".into(),
            url: "https://vk.ru/wall-48931528_250".into(),
        }];
        let mut seen: Vec<String> = posts.iter().map(|post| post.url.clone()).collect();
        for post in vk {
            if !post.url.is_empty() && seen.contains(&post.url) {
                continue;
            }
            seen.push(post.url.clone());
            posts.push(post);
        }
        assert_eq!(posts.len(), 1);
    }
}