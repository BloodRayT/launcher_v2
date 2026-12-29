//! Установка профиля сборки: Java, ванильный Minecraft, загрузчик и запись
//! `resolved_version` в `profiles.json`. Общий шаг для локальных сборок,
//! Modrinth `.mrpack` и сборок сообщества.

use std::sync::Arc;

use tauri::AppHandle;

use crate::core::config::load_config_inner;
use crate::core::profiles::{self, PackProfile};
use crate::core::progress::Reporter;
use crate::net::download::DownloadState;

/// Установить версию и загрузчик для профиля, обновив профиль на диске.
/// Возвращает идентификатор установленной версии в `versions/`.
pub async fn install_profile_version(
    app: &AppHandle,
    profile: &PackProfile,
    state: &Arc<DownloadState>,
    rep: &Reporter,
) -> Result<String, String> {
    let config = load_config_inner(app);
    let game_dir = std::path::PathBuf::from(&config.game_dir);
    std::fs::create_dir_all(&game_dir)
        .map_err(|err| format!("Не удалось создать папку игры: {err}"))?;
    let mc = profile.mc.trim();
    if mc.is_empty() {
        return Err("В сборке не указана версия Minecraft".into());
    }
    let java = crate::java::manager::ensure_java_inner(app, mc, &config, state, rep, &game_dir).await?;
    rep.launch(
        crate::launch::progress::LaunchStatus::Preparing,
        4,
        format!("Установка Minecraft {mc}…"),
    );
    crate::core::versions::ensure_vanilla(&game_dir, mc, rep, state).await?;
    let loader = profile.loader.trim().to_lowercase();
    let version_id = if loader.is_empty() || loader == "vanilla" {
        mc.to_string()
    } else {
        crate::core::loaders::ensure_loader(
            &game_dir,
            mc,
            &loader,
            &profile.loader_version,
            &java,
            state,
            rep,
        )
        .await?
    };
    let mut all = profiles::load_profiles(app);
    if let Some(slot) = all.iter_mut().find(|p| p.id == profile.id) {
        slot.resolved_version = version_id.clone();
        profiles::save_profiles(app, &all)?;
    }
    Ok(version_id)
}

/// Команда установки/обновления версии профиля (кнопка «Установить» в UI).
#[tauri::command]
pub async fn install_profile(
    app: AppHandle,
    profile_id: String,
    state: tauri::State<'_, Arc<DownloadState>>,
) -> Result<String, String> {
    let profile = profiles::get_profile(&app, profile_id.trim())
        .ok_or_else(|| "Сборка не найдена".to_string())?;
    state.reset();
    let rep = Reporter::new(app.clone());
    match install_profile_version(&app, &profile, state.inner(), &rep).await {
        Ok(version) => {
            rep.done(format!("Сборка «{}» установлена", profile.name));
            Ok(version)
        }
        Err(err) => {
            rep.fail(err.clone());
            Err(err)
        }
    }
}
