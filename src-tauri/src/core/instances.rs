//! Изолированные инстансы сборок: каждая сборка живёт в своей папке
//! `instances/<profile>` внутри игровой директории. Мировые данные, моду и
//! конфиги одной сборки не смешиваются с другой.

use std::fs;
use std::path::{Path, PathBuf};

use crate::security::integrity::is_safe_profile_id;

const INSTANCES_DIR: &str = "instances";
/// Файлы настроек, с которых удобно начинать новую сборку (оригинал остаётся).
const SEEDED_FILES: [&str; 2] = ["options.txt", "servers.dat"];

/// Папка игры конкретной сборки.
pub fn instance_dir(root: &Path, profile: &str) -> Result<PathBuf, String> {
    if !is_safe_profile_id(profile) {
        return Err(format!("Недопустимое имя сборки «{profile}»"));
    }
    Ok(root.join(INSTANCES_DIR).join(profile))
}

/// Создать папку сборки и один раз подсунуть ей стартовые настройки из корня.
/// Существующие файлы никогда не перезаписываются.
pub fn prepare_instance(root: &Path, profile: &str) -> Result<PathBuf, String> {
    let instance = instance_dir(root, profile)?;
    fs::create_dir_all(&instance)
        .map_err(|err| format!("Не удалось создать папку сборки: {err}"))?;
    for file in SEEDED_FILES {
        let from = root.join(file);
        let to = instance.join(file);
        if from.is_file() && !to.exists() {
            let _ = fs::copy(&from, &to);
        }
    }
    Ok(instance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_name_cannot_leave_the_instances_folder() {
        let root = Path::new("root");
        assert_eq!(
            instance_dir(root, "1.21.11-fabric").unwrap(),
            root.join(INSTANCES_DIR).join("1.21.11-fabric")
        );
        assert!(instance_dir(root, "..").is_err());
        assert!(instance_dir(root, "a/b").is_err());
        assert!(instance_dir(root, "").is_err());
    }

    #[test]
    fn instance_is_created_and_settings_seeded_once() {
        let dir = std::env::temp_dir().join(format!("fenix-instance-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("options.txt"), "old").unwrap();

        let instance = prepare_instance(&dir, "fenix-1.21.1").unwrap();
        assert!(instance.is_dir());
        assert_eq!(fs::read_to_string(instance.join("options.txt")).unwrap(), "old");

        // Настройки сборки не перезаписываются при повторной подготовке.
        fs::write(instance.join("options.txt"), "mine").unwrap();
        fs::write(dir.join("options.txt"), "changed").unwrap();
        prepare_instance(&dir, "fenix-1.21.1").unwrap();
        assert_eq!(
            fs::read_to_string(instance.join("options.txt")).unwrap(),
            "mine"
        );

        fs::remove_dir_all(&dir).ok();
    }
}