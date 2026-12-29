//! Косметика профиля: каталог скинов и плащей, скин с Ely.by и свой PNG-скин.
//!
//! Каталог приходит с бэкенда (`GET /skins/catalog`): каждый предмет — PNG по URL.
//! Успешный ответ кэшируется в `app_data_dir/cosmetics.json` (работает офлайн);
//! если бекенд недоступен и кэша нет — встроенный набор (палитры).
//! Скин Ely.by и загруженные файлы сохраняются в `app_data_dir/skins`.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::net::backend;

const COSMETICS_FILE: &str = "cosmetics.json";
const MAX_SKIN_BYTES: usize = 1024 * 1024;
const LY_UA: &str = "FenixCraftLauncher/0.1 (+https://fenixcraft.ru)";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Palette {
    pub hair: String,
    pub skin: String,
    pub shirt: String,
    pub pants: String,
    pub shoes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinItem {
    pub id: String,
    pub name: String,
    /// Палитра для SVG-превью (встроенный набор).
    #[serde(default)]
    pub palette: Option<Palette>,
    /// PNG-текстура 64×64/64×32 по URL (каталог бэкенда).
    #[serde(default)]
    pub url: Option<String>,
    /// Тонкие руки (модель Alex).
    #[serde(default)]
    pub slim: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloakItem {
    pub id: String,
    pub name: String,
    /// CSS-градиент для превью (встроенный набор).
    #[serde(default)]
    pub style: Option<String>,
    /// PNG плаща по URL (каталог бэкенда).
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticsCatalog {
    /// "backend" — загружен из cosmetics.json, "bundled" — встроенный набор.
    pub source: String,
    pub skins: Vec<SkinItem>,
    pub cloaks: Vec<CloakItem>,
}

fn palette(hair: &str, skin: &str, shirt: &str, pants: &str, shoes: &str) -> Palette {
    Palette {
        hair: hair.into(),
        skin: skin.into(),
        shirt: shirt.into(),
        pants: pants.into(),
        shoes: shoes.into(),
    }
}

fn skin(id: &str, name: &str, palette: Palette) -> SkinItem {
    SkinItem {
        id: id.into(),
        name: name.into(),
        palette: Some(palette),
        url: None,
        slim: false,
    }
}

fn cloak(id: &str, name: &str, style: &str) -> CloakItem {
    CloakItem {
        id: id.into(),
        name: name.into(),
        style: Some(style.into()),
        url: None,
    }
}

/// Встроенный каталог скинов и плащей (совпадает с `src/lib/data/cosmetics.ts`).
pub fn bundled_catalog() -> CosmeticsCatalog {
    CosmeticsCatalog {
        source: "bundled".into(),
        skins: vec![
            skin("steve", "Стив", palette("#3b2a1a", "#c6906a", "#0e9aa7", "#3b4ba8", "#4b5563")),
            skin("alex", "Алекс", palette("#c26a1b", "#f1c6a8", "#4f8f3a", "#7a5230", "#5b4334")),
            skin("phoenix", "Феникс", palette("#7c2d12", "#e8a87c", "#f4590a", "#3b1d12", "#fbbf24")),
            skin("frost", "Ледяной", palette("#cfe8ff", "#e6f1fb", "#3b82f6", "#1e3a8a", "#93c5fd")),
            skin("shadow", "Тень", palette("#0f172a", "#8b7d8f", "#1f2937", "#111827", "#4b5563")),
            skin("emerald", "Изумруд", palette("#3f2d1d", "#d8a27c", "#10b981", "#065f46", "#a7f3d0")),
            skin("royal", "Королевский", palette("#fde68a", "#e9bfa1", "#7c3aed", "#312e81", "#fbbf24")),
            skin("sunset", "Закат", palette("#b45309", "#f0b58f", "#fb7185", "#7c2d12", "#fde68a")),
        ],
        cloaks: vec![
            cloak("cloak-ember", "Плащ Феникса", "linear-gradient(135deg,#ff8a1e,#b91c1c 55%,#ffd166)"),
            cloak("cloak-night", "Ночное небо", "linear-gradient(135deg,#0f172a,#312e81 55%,#38bdf8)"),
            cloak("cloak-aurora", "Аврора", "linear-gradient(135deg,#0e7490,#34d399 50%,#a78bfa)"),
            cloak("cloak-forest", "Лесной", "linear-gradient(135deg,#14532d,#65a30d 55%,#fde68a)"),
            cloak("cloak-royal", "Королевский", "linear-gradient(135deg,#7c3aed,#f59e0b 55%,#fde68a)"),
            cloak("cloak-void", "Бездна", "linear-gradient(135deg,#1e1b4b,#6d28d9 55%,#c084fc)"),
        ],
    }
}

/// Элемент каталога бэкенда: `{"id","name","url","slim"?}`.
#[derive(Debug, Deserialize)]
struct BackendItem {
    id: String,
    name: String,
    url: String,
    #[serde(default)]
    #[allow(dead_code)]
    slim: bool,
}

/// Разобрать ответ `GET /skins/catalog` (`{"skins":[...],"capes":[...]}`).
fn parse_backend_catalog(value: &Value) -> Option<CosmeticsCatalog> {
    let skins_raw = value.get("skins")?.as_array()?;
    let cloaks_raw = value.get("capes").and_then(Value::as_array).cloned().unwrap_or_default();
    let skins: Vec<SkinItem> = skins_raw
        .iter()
        .filter_map(|item| serde_json::from_value::<BackendItem>(item.clone()).ok())
        .map(|item| SkinItem {
            id: item.id,
            name: item.name,
            palette: None,
            url: Some(item.url),
            slim: item.slim,
        })
        .collect();
    if skins.is_empty() {
        return None;
    }
    let cloaks: Vec<CloakItem> = cloaks_raw
        .into_iter()
        .filter_map(|item| serde_json::from_value::<BackendItem>(item).ok())
        .map(|item| CloakItem {
            id: item.id,
            name: item.name,
            style: None,
            url: Some(item.url),
        })
        .collect();
    Some(CosmeticsCatalog {
        source: "backend".into(),
        skins,
        cloaks,
    })
}

/// Каталог скинов и плащей: сначала бэкенд (кэш в `cosmetics.json`),
/// затем локальный кэш, затем встроенный набор.
#[tauri::command]
pub async fn list_cosmetics(app: AppHandle) -> CosmeticsCatalog {
    let dir = app.path().app_data_dir().ok();
    let path = dir.as_ref().map(|d| d.join(COSMETICS_FILE));

    // 1. Живой каталог с бэкенда; успех — сохраняем в кэш для офлайна.
    let remote = backend::get_or_fallback("/skins/catalog", &[]).await;
    if let Some(catalog) = parse_backend_catalog(&remote) {
        if let (Some(path), Ok(text)) = (&path, serde_json::to_string(&catalog)) {
            let _ = fs::write(path, text);
        }
        return catalog;
    }

    // 2. Локальный кэш (косметика, полученная от бэкенда раньше).
    if let Some(path) = &path {
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(mut catalog) = serde_json::from_str::<CosmeticsCatalog>(&text) {
                if !catalog.skins.is_empty() {
                    catalog.source = "backend".into();
                    return catalog;
                }
            }
        }
    }

    // 3. Встроенный набор.
    bundled_catalog()
}

fn skins_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Не удалось определить папку данных лаунчера: {err}"))?
        .join("skins");
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку скинов: {err}"))?;
    Ok(dir)
}

/// Проверить, что байты — PNG 64×64 или 64×32 (формат скина Minecraft).
fn png_dimensions(data: &[u8]) -> Result<(u32, u32), String> {
    const SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if data.len() < 24 || &data[..8] != SIG {
        return Err("Файл не является PNG-изображением".into());
    }
    if &data[12..16] != b"IHDR" {
        return Err("Повреждённый PNG: нет заголовка IHDR".into());
    }
    let width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
    let height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
    Ok((width, height))
}

fn validate_skin_png(data: &[u8]) -> Result<(u32, u32), String> {
    if data.len() > MAX_SKIN_BYTES {
        return Err("Скин слишком большой: максимум 1 МБ".into());
    }
    let (w, h) = png_dimensions(data)?;
    if (w, h) != (64, 64) && (w, h) != (64, 32) {
        return Err(format!(
            "Нужен скин Minecraft 64×64 или 64×32 пикселя, а получено {w}×{h}"
        ));
    }
    Ok((w, h))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadedSkin {
    pub name: String,
    pub path: String,
    pub width: u32,
    pub height: u32,
}

/// Сохранить свой скин (PNG 64×64 / 64×32) в папку данных.
#[tauri::command]
pub fn upload_skin(app: AppHandle, file_name: String, data: Vec<u8>) -> Result<UploadedSkin, String> {
    let (width, height) = validate_skin_png(&data)?;
    let stem: String = file_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("skin.png")
        .trim_end_matches(".png")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(32)
        .collect();
    let stem = if stem.is_empty() { "skin".to_string() } else { stem };
    let name = format!("custom-{stem}.png");
    let path = skins_dir(&app)?.join(&name);
    fs::write(&path, &data).map_err(|err| format!("Не удалось сохранить скин: {err}"))?;
    Ok(UploadedSkin {
        name: format!("{stem}.png"),
        path: path.to_string_lossy().into_owned(),
        width,
        height,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElySkin {
    /// Канонический ник с Ely.by.
    pub nick: String,
    pub uuid: String,
    /// PNG-байты скина (фронтенд превращает в data URL для превью).
    pub skin: Vec<u8>,
    pub cloak: Option<Vec<u8>>,
    pub skin_path: String,
    pub cloak_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct ElyProfile {
    id: String,
    name: String,
}

async fn fetch_png(client: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    let res = client.get(url).send().await.ok()?;
    if !res.status().is_success() {
        return None;
    }
    let bytes = res.bytes().await.ok()?;
    (png_dimensions(&bytes).is_ok()).then(|| bytes.to_vec())
}

/// Загрузить скин (и плащ, если есть) игрока с Ely.by по нику.
#[tauri::command]
pub async fn fetch_ely_skin(app: AppHandle, nick: String) -> Result<ElySkin, String> {
    let nick = nick.trim().to_string();
    let valid = (3..=16).contains(&nick.len())
        && nick.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid {
        return Err("Ник: 3–16 символов — латиница, цифры и _".into());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(LY_UA)
        .build()
        .map_err(|err| format!("Не удалось создать HTTP-клиент: {err}"))?;

    let profile_url = format!(
        "https://authserver.ely.by/api/users/profiles/minecraft/{nick}"
    );
    let res = client
        .get(&profile_url)
        .send()
        .await
        .map_err(|err| format!("Ely.by не ответил: {err}"))?;
    if !res.status().is_success() {
        return Err(format!("Игрок «{nick}» не найден на Ely.by"));
    }
    let profile: ElyProfile = res
        .json()
        .await
        .map_err(|err| format!("Некорректный ответ Ely.by: {err}"))?;

    let skin_url = format!("https://skinsystem.ely.by/skins/{}.png", profile.name);
    let skin = fetch_png(&client, &skin_url)
        .await
        .ok_or_else(|| format!("У игрока «{}» нет скина на Ely.by", profile.name))?;
    validate_skin_png(&skin)?;

    let cloak_url = format!("https://skinsystem.ely.by/cloaks/{}.png", profile.name);
    let cloak = fetch_png(&client, &cloak_url).await;

    let dir = skins_dir(&app)?;
    let lower = profile.name.to_ascii_lowercase();
    let skin_path = dir.join(format!("ely-{lower}.png"));
    fs::write(&skin_path, &skin).map_err(|err| format!("Не удалось сохранить скин: {err}"))?;
    let cloak_path = if let Some(cloak_bytes) = &cloak {
        let path = dir.join(format!("ely-{lower}-cloak.png"));
        fs::write(&path, cloak_bytes).map_err(|err| format!("Не удалось сохранить плащ: {err}"))?;
        Some(path.to_string_lossy().into_owned())
    } else {
        None
    };

    Ok(ElySkin {
        nick: profile.name,
        uuid: profile.id,
        skin,
        cloak,
        skin_path: skin_path.to_string_lossy().into_owned(),
        cloak_path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_has_skins_and_cloaks() {
        let catalog = bundled_catalog();
        assert!(catalog.skins.len() >= 8);
        assert!(catalog.cloaks.len() >= 5);
        assert!(catalog.skins.iter().any(|s| s.id == "steve"));
        // Встроенный набор — палитры, без URL.
        assert!(catalog.skins.iter().all(|s| s.palette.is_some() && s.url.is_none()));
        assert!(catalog.cloaks.iter().all(|c| c.style.is_some() && c.url.is_none()));
    }

    #[test]
    fn parses_backend_catalog() {
        let value = serde_json::json!({
            "skins": [
                {"id": "knight", "name": "Knight", "url": "https://fenixcraft.ru/api/launcher/skins/skins/knight.png", "slim": false},
                {"id": "alex_slim", "name": "Alex slim", "url": "https://fenixcraft.ru/api/launcher/skins/skins/alex_slim.png", "slim": true}
            ],
            "capes": [
                {"id": "wings", "name": "Wings", "url": "https://fenixcraft.ru/api/launcher/skins/capes/wings.png"}
            ]
        });
        let catalog = parse_backend_catalog(&value).expect("каталог должен разбираться");
        assert_eq!(catalog.source, "backend");
        assert_eq!(catalog.skins.len(), 2);
        assert_eq!(catalog.skins[1].slim, true);
        assert!(catalog.skins[0].url.as_deref().unwrap().ends_with("knight.png"));
        assert!(catalog.skins[0].palette.is_none());
        assert_eq!(catalog.cloaks.len(), 1);
        assert!(catalog.cloaks[0].url.as_deref().unwrap().ends_with("wings.png"));
    }

    #[test]
    fn backend_catalog_without_skins_is_rejected() {
        assert!(parse_backend_catalog(&serde_json::json!({"skins": [], "capes": []})).is_none());
        assert!(parse_backend_catalog(&serde_json::json!({"unsupported": true})).is_none());
    }

    #[test]
    fn rejects_non_png_and_wrong_size() {
        assert!(validate_skin_png(b"not a png").is_err());
        let mut png = Vec::new();
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        png.extend_from_slice(&[0, 0, 0, 13]);
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&64u32.to_be_bytes());
        png.extend_from_slice(&64u32.to_be_bytes());
        assert_eq!(validate_skin_png(&png), Ok((64, 64)));
        png[16..20].copy_from_slice(&32u32.to_be_bytes());
        assert!(validate_skin_png(&png).is_err());
    }
}
