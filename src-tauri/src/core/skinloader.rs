//! Скины и плащи в игре: мод CustomSkinLoader берёт их с бекенда FenixCraft
//! по нику игрока. Манифесты сборок моды не раздаёт, поэтому мод ставит сам
//! лаунчер (через Modrinth); без мода игра запустится со скинами Mojang/Ely.by.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::net::api;
use crate::net::download::{download_to_file, DownloadState, Hash};

const MOD_SLUG: &str = "customskinloader";
/// Версия формата конфига; мод обновит его сам, сохранив список источников.
const CONFIG_VERSION: &str = "15.1";
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Если будущая версия игры сломает один из патчей мода, игра запустится без скинов, а не вылетит.
pub const IGNORE_PATCH_FAILURE_FLAG: &str = "-Dcustomskinloader.ignorePatchFailure=true";

/// Где мод ищет свой конфиг внутри папки сборки.
pub fn config_path(instance_dir: &Path) -> PathBuf {
    instance_dir
        .join("CustomSkinLoader")
        .join("CustomSkinLoader.json")
}

/// Сначала скин с бекенда FenixCraft, затем Ely.by, Mojang и локальные файлы.
pub fn loader_config(backend_url: &str) -> String {
    let base = backend_url.trim_end_matches('/');
    let config = serde_json::json!({
        "version": CONFIG_VERSION,
        "loadlist": [
            {
                "name": "FenixCraft",
                "type": "Legacy",
                "checkPNG": false,
                "skin": format!("{base}/skins/player/{{USERNAME}}.png"),
                "model": "auto",
                "cape": format!("{base}/skins/cape/{{USERNAME}}.png"),
                "elytra": format!("{base}/skins/cape/{{USERNAME}}.png"),
            },
            // Скины игроков Ely.by, которые не выбрали скин в лаунчере.
            { "name": "ElyBy", "type": "ElyByAPI", "root": "https://skinsystem.ely.by/textures/" },
            { "name": "Mojang", "type": "MojangAPI" },
            {
                "name": "LocalSkin",
                "type": "Legacy",
                "checkPNG": false,
                "skin": "LocalSkin/skins/{USERNAME}.png",
                "model": "auto",
                "cape": "LocalSkin/capes/{USERNAME}.png",
                "elytra": "LocalSkin/elytras/{USERNAME}.png",
            },
        ],
        "enableDynamicSkull": true,
        "enableTransparentSkin": true,
    });
    serde_json::to_string_pretty(&config).unwrap_or_default()
}

/// Конфиг пишется при каждом запуске: адрес бекенда мог смениться.
pub fn write_loader_config(instance_dir: &Path, backend_url: &str) -> Result<(), String> {
    let path = config_path(instance_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Не удалось создать папку {} {}: {err}", parent.display(), MOD_SLUG))?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, loader_config(backend_url))
        .map_err(|err| format!("Не удалось записать конфиг CustomSkinLoader: {err}"))?;
    fs::rename(&tmp, &path)
        .map_err(|err| format!("Не удалось сохранить конфиг CustomSkinLoader: {err}"))?;
    Ok(())
}

/// Есть ли уже jar CustomSkinLoader в папке модов сборки.
fn has_mod(mods_dir: &Path) -> bool {
    fs::read_dir(mods_dir)
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry.path().is_file()
                    && entry.path().extension().is_some_and(|ext| ext == "jar")
                    && entry
                        .file_name()
                        .to_string_lossy()
                        .to_lowercase()
                        .starts_with(MOD_SLUG)
            })
        })
        .unwrap_or(false)
}

/// Ставит мод CustomSkinLoader через Modrinth, если его ещё нет. Ошибки сеть/сервера
/// не фатальны: вызывающий код показывает предупреждение и запускает игру без скинов лаунчера.
pub async fn ensure_skin_mod(
    mods_dir: &Path,
    minecraft: &str,
    loader: &str,
    state: &DownloadState,
) -> Result<(), String> {
    // Без загрузчика моды не загружаются вообще; ванильной сборке мод не нужен.
    if loader.is_empty() || loader == "vanilla" || has_mod(mods_dir) {
        return Ok(());
    }
    let versions = crate::core::modrinth::get_modrinth_versions(
        MOD_SLUG.to_string(),
        Some(minecraft.to_string()),
        Some(loader.to_string()),
    )
    .await?;
    let version = versions
        .first()
        .ok_or_else(|| format!("CustomSkinLoader не найден для Minecraft {minecraft} ({loader})"))?;
    let files = version["files"].as_array().cloned().unwrap_or_default();
    let primary = files
        .iter()
        .find(|file| file["primary"].as_bool() == Some(true))
        .or_else(|| files.first())
        .cloned()
        .ok_or_else(|| "У CustomSkinLoader нет файлов".to_string())?;
    let url = primary["url"].as_str().unwrap_or_default();
    let filename = primary["filename"].as_str().unwrap_or_default();
    if !crate::core::modrinth::allowed_modrinth_url(url) {
        return Err("Подозрительная ссылка на файл CustomSkinLoader".into());
    }
    if filename.is_empty()
        || !filename.ends_with(".jar")
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains("..")
    {
        return Err(format!("Недопустимое имя файла: {filename}"));
    }
    let sha1 = primary["hashes"]["sha1"].as_str().unwrap_or_default().to_string();
    let hash = if sha1.is_empty() { None } else { Some(Hash::Sha1(sha1)) };
    let client = api::client(Duration::from_secs(60))?;
    fs::create_dir_all(mods_dir)
        .map_err(|err| format!("Не удалось создать папку модов: {err}"))?;
    download_to_file(
        &client,
        url,
        &mods_dir.join(filename),
        hash.as_ref(),
        MAX_FILE_BYTES,
        state,
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn launcher_skins_come_first_then_mojang() {
        let config: Value =
            serde_json::from_str(&loader_config("http://fenixcraft.ru/api/launcher/")).unwrap();
        let list = config["loadlist"].as_array().unwrap();

        assert_eq!(list[0]["type"], "Legacy");
        assert_eq!(
            list[0]["skin"],
            "http://fenixcraft.ru/api/launcher/skins/player/{USERNAME}.png"
        );
        assert_eq!(
            list[0]["cape"],
            "http://fenixcraft.ru/api/launcher/skins/cape/{USERNAME}.png"
        );
        assert_eq!(list[1]["type"], "ElyByAPI");
        assert_eq!(list[2]["type"], "MojangAPI");
    }

    #[test]
    fn config_lands_where_the_mod_reads_it() {
        let dir = std::env::temp_dir().join(format!("fenix-csl-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        write_loader_config(&dir, "http://backend.test").unwrap();

        let written = fs::read_to_string(
            dir.join("CustomSkinLoader")
                .join("CustomSkinLoader.json"),
        )
        .unwrap();
        assert!(written.contains("http://backend.test/skins/player/{USERNAME}.png"));
        fs::remove_dir_all(&dir).ok();
    }
}