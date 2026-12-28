//! Промокоды на кейсы.
//!
//! Промокоды и пять уровней кейсов (`simple` → `platinum`) описаны в
//! `promocodes.yaml`: при первом обращении файл создаётся в `app_data_dir`
//! из встроенной копии, дальше его можно править без пересборки лаунчера.
//! Использованные коды хранятся в `promo_used.json` рядом.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const PROMO_FILE: &str = "promocodes.yaml";
const USED_FILE: &str = "promo_used.json";
const DEFAULT_YAML: &str = include_str!("../../resources/promocodes.yaml");

#[derive(Debug, Clone, Deserialize)]
pub struct CaseInfo {
    pub name: String,
    pub tier: u8,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PromoEntry {
    pub code: String,
    pub case: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PromoFile {
    pub cases: HashMap<String, CaseInfo>,
    pub promocodes: Vec<PromoEntry>,
}

/// Результат успешного ввода промокода.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromoRedeem {
    /// Код в каноническом виде из YAML.
    pub code: String,
    /// Идентификатор уровня кейса: simple / uncommon / rare / epic / platinum.
    pub case_id: String,
    /// Название кейса из YAML.
    pub case_name: String,
    /// Уровень 1..5 (от простого к платиновому).
    pub tier: u8,
    pub description: String,
}

fn promo_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Не удалось определить папку данных лаунчера: {err}"))?;
    fs::create_dir_all(&dir).map_err(|err| format!("Не удалось создать папку данных: {err}"))?;
    Ok(dir)
}

/// Прочитать YAML с промокодами (создаёт файл по умолчанию при первом запуске).
fn load_promo_file(app: &AppHandle) -> Result<PromoFile, String> {
    let path = promo_dir(app)?.join(PROMO_FILE);
    let text = if path.exists() {
        fs::read_to_string(&path)
            .map_err(|err| format!("Не удалось прочитать {PROMO_FILE}: {err}"))?
    } else {
        fs::write(&path, DEFAULT_YAML)
            .map_err(|err| format!("Не удалось создать {PROMO_FILE}: {err}"))?;
        DEFAULT_YAML.to_string()
    };
    parse_promo_yaml(&text)
}

fn parse_promo_yaml(text: &str) -> Result<PromoFile, String> {
    serde_yaml::from_str::<PromoFile>(text)
        .map_err(|err| format!("Ошибка в {PROMO_FILE}: {err}"))
}

/// Найти промокод без учёта регистра и пробелов по краям.
fn lookup_promo<'a>(file: &'a PromoFile, raw: &str) -> Option<&'a PromoEntry> {
    let needle = raw.trim();
    if needle.is_empty() {
        return None;
    }
    file.promocodes
        .iter()
        .find(|entry| entry.code.eq_ignore_ascii_case(needle))
}

fn load_used(app: &AppHandle) -> Vec<String> {
    let path = promo_dir(app).map(|dir| dir.join(USED_FILE));
    let Ok(path) = path else {
        return Vec::new();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<String>>(&text).ok())
        .unwrap_or_default()
}

fn save_used(app: &AppHandle, used: &[String]) -> Result<(), String> {
    let dir = promo_dir(app)?;
    let json = serde_json::to_string_pretty(used)
        .map_err(|err| format!("Не удалось сериализовать список промокодов: {err}"))?;
    let tmp = dir.join("promo_used.json.tmp");
    fs::write(&tmp, json).map_err(|err| format!("Не удалось сохранить промокоды: {err}"))?;
    fs::rename(&tmp, dir.join(USED_FILE))
        .map_err(|err| format!("Не удалось сохранить промокоды: {err}"))
}

/// Ввести промокод: проверить по `promocodes.yaml`, отметить использованным
/// и вернуть уровень кейса для открытия.
#[tauri::command]
pub fn redeem_promo(app: AppHandle, code: String) -> Result<PromoRedeem, String> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return Err("Введите промокод".into());
    }
    let file = load_promo_file(&app)?;
    let entry = lookup_promo(&file, trimmed).ok_or_else(|| "Промокод не найден".to_string())?;
    let case_id = entry.case.trim().to_lowercase();
    let case = file
        .cases
        .get(&case_id)
        .ok_or_else(|| format!("Для промокода не указан кейс «{case_id}» в promocodes.yaml"))?;

    let canonical = entry.code.trim().to_uppercase();
    let mut used = load_used(&app);
    if used.iter().any(|c| c.eq_ignore_ascii_case(&canonical)) {
        return Err("Этот промокод уже использован".into());
    }
    used.push(canonical.clone());
    save_used(&app, &used)?;

    Ok(PromoRedeem {
        code: canonical,
        case_id,
        case_name: case.name.clone(),
        tier: case.tier,
        description: entry.description.clone(),
    })
}

/// Путь к файлу промокодов в папке данных (для журнала/подсказок в UI).
pub fn promo_file_path(app: &AppHandle) -> Option<String> {
    promo_dir(app).ok().map(|dir| dir.join(PROMO_FILE).to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bundled_yaml_and_has_five_tiers() {
        let file = parse_promo_yaml(DEFAULT_YAML).expect("встроенный promocodes.yaml должен парситься");
        assert_eq!(file.cases.len(), 5);
        for (id, tier) in [
            ("simple", 1),
            ("uncommon", 2),
            ("rare", 3),
            ("epic", 4),
            ("platinum", 5),
        ] {
            assert_eq!(file.cases.get(id).map(|c| c.tier), Some(tier), "уровень {id}");
        }
        assert!(file.promocodes.iter().any(|p| p.case == "platinum"));
    }

    #[test]
    fn lookup_is_case_insensitive_and_trims() {
        let file = parse_promo_yaml(DEFAULT_YAML).unwrap();
        let found = lookup_promo(&file, "  fenix  ").expect("промокод FENIX должен находиться");
        assert_eq!(found.case, "simple");
        assert!(lookup_promo(&file, "no-such-code").is_none());
        assert!(lookup_promo(&file, "   ").is_none());
    }

    #[test]
    fn every_promo_points_to_known_case() {
        let file = parse_promo_yaml(DEFAULT_YAML).unwrap();
        for promo in &file.promocodes {
            assert!(file.cases.contains_key(&promo.case), "кейс {} у {}", promo.case, promo.code);
        }
    }
}
