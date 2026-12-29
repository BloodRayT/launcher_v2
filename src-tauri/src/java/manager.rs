//! Поиск установленной Java и подбор версии под сборку Minecraft.
//!
//! Сканируются типичные папки установки (Oracle, Adoptium, Microsoft, Zulu,
//! Corretto, Liberica, `.jdks` JetBrains, `JAVA_HOME`, PATH), каждая найдённая
//! Java проверяется вызовом `java.exe -version`. Для версии MC вычисляется
//! требуемая версия Java (1.21.x → 21, 26.x → 25), а если ничего не подходит —
//! даётся прямая ссылка на скачивание Temurin с Adoptium.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

/// Найденная в системе Java.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInstall {
    /// Путь к `java.exe` (на других ОС — к `java`).
    pub path: String,
    /// Мажорная версия (8, 11, 17, 21, 25…).
    pub version: u8,
    /// Строка версии целиком, как её выводит `java -version`.
    pub version_string: String,
    /// Vendor-папка или метка источника (Oracle, Adoptium, JAVA_HOME…).
    pub vendor: String,
}

/// Ответ проверки Java для сборки.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaCheck {
    /// Требуемая версия Java для выбранной версии Minecraft.
    pub required: u8,
    /// Всё найденное в системе.
    pub installed: Vec<JavaInstall>,
    /// Подходящая Java: минимальная из тех, что ≥ required (None — не нашлось).
    pub recommended: Option<JavaInstall>,
    /// Прямая ссылка на скачивание Temurin JRE (x64, Windows), если не хватает.
    pub download_url: Option<String>,
}

/// Требуемая версия Java для версии Minecraft.
///
/// Правила (спека FenixCraft): 26.x → 25; 1.21.x → 21; 1.18–1.20.4 → 17;
/// 1.17 → 16; всё старое → 8. Нераспознанную строку считаем современной (21).
pub fn required_java_for_mc(mc_version: &str) -> u8 {
    let version = mc_version.trim();
    let parts: Vec<&str> = version.split(['.', '-']).collect();
    let first = parts.first().and_then(|p| p.parse::<u32>().ok());
    let second = parts.get(1).and_then(|p| p.parse::<u32>().ok());
    match (first, second) {
        // Новая схема версий Minecraft: 26.x и дальше — Java 25.
        (Some(major), _) if major >= 26 => 25,
        // Старая схема 1.X.Y.
        (Some(1), Some(minor)) if minor >= 21 => 21,
        (Some(1), Some(minor)) if minor >= 18 => 17,
        (Some(1), Some(17)) => 16,
        (Some(1), Some(_)) => 8,
        _ => 21,
    }
}

/// Платформенные имена ОС и архитектуры для API Adoptium.
fn adoptium_os() -> &'static str {
    match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "mac",
        _ => "linux",
    }
}

fn adoptium_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "aarch64",
        _ => "x64",
    }
}

/// Прямая бинарная ссылка Adoptium (редирект на Temurin JRE: .zip/.msi для
/// Windows, .tar.gz для Linux и macOS).
pub fn adoptium_download_url(java_major: u8) -> String {
    format!(
        "https://api.adoptium.net/v3/binary/latest/{java_major}/ga/{}/{}/jre/hotspot/eclipse",
        adoptium_os(),
        adoptium_arch()
    )
}

/// Разобрать вывод `java -version` (`openjdk version "21.0.4" …` → 21).
/// Поддерживается старый формат `java version "1.8.0_412"` → 8.
pub fn parse_java_version(output: &str) -> Option<u8> {
    let quoted = output.split('"').nth(1)?;
    let head = quoted.split(['.', '_', '-', ' ']).next()?;
    let major: u32 = head.parse().ok()?;
    if major == 1 {
        // Формат Java 8 и старше: 1.8.0_412 — мажор во второй группе.
        let rest = quoted.split(['.', '_', '-', ' ']).nth(1)?;
        return rest.parse::<u32>().ok().and_then(|v| u8::try_from(v).ok());
    }
    u8::try_from(major).ok()
}

#[cfg(windows)]
fn no_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    // 0x08000000 = CREATE_NO_WINDOW: консоль не мигает при сканировании.
    command.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
fn no_window(_command: &mut Command) {}

/// Запустить `java.exe -version` и разобрать версию.
fn probe_java(exe: &Path, vendor: &str) -> Option<JavaInstall> {
    let mut command = Command::new(exe);
    command.arg("-version").stdin(std::process::Stdio::null());
    no_window(&mut command);
    let output = command.output().ok()?;
    // java -version пишет в stderr; stdout может быть пустым.
    let text = String::from_utf8_lossy(&output.stderr).to_string();
    let text = if text.trim().is_empty() {
        String::from_utf8_lossy(&output.stdout).to_string()
    } else {
        text
    };
    let version = parse_java_version(&text)?;
    let version_string = text
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();
    Some(JavaInstall {
        path: exe.to_string_lossy().into_owned(),
        version,
        version_string,
        vendor: vendor.to_string(),
    })
}

/// Папки-кандидаты на Windows: типичные места установки JDK/JRE.
#[cfg(windows)]
fn candidate_dirs() -> Vec<(PathBuf, &'static str)> {
    let mut dirs: Vec<(PathBuf, &'static str)> = Vec::new();
    let program_files = [
        std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into()),
        std::env::var("ProgramFiles(x86)").unwrap_or_default(),
    ];
    let vendors = [
        ("Java", "Oracle"),
        ("Eclipse Adoptium", "Adoptium"),
        ("Eclipse Foundation", "AdoptOpenJDK"),
        ("Microsoft", "Microsoft"),
        ("Zulu", "Azul Zulu"),
        ("Amazon Corretto", "Corretto"),
        ("BellSoft", "Liberica"),
        ("AdoptOpenJDK", "AdoptOpenJDK"),
    ];
    for base in program_files.into_iter().filter(|p| !p.is_empty()) {
        for (folder, vendor) in vendors {
            let root = Path::new(&base).join(folder);
            let Ok(entries) = std::fs::read_dir(&root) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && path.join("bin").join("java.exe").is_file() {
                    dirs.push((path, vendor));
                }
            }
        }
    }
    // JDK, скачанные IDE-ами JetBrains (IntelliJ и т.п.).
    if let Ok(home) = std::env::var("USERPROFILE") {
        let jdks = Path::new(&home).join(".jdks");
        if let Ok(entries) = std::fs::read_dir(jdks) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && path.join("bin").join("java.exe").is_file() {
                    dirs.push((path, "JetBrains"));
                }
            }
        }
    }
    dirs
}

#[cfg(not(windows))]
fn candidate_dirs() -> Vec<(PathBuf, &'static str)> {
    Vec::new()
}

/// Собрать список установленных Java (блокирующая работа с диском и процессами).
fn scan_java_inner() -> Vec<JavaInstall> {
    let mut found: Vec<JavaInstall> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();

    let push = |install: Option<JavaInstall>, seen: &mut Vec<PathBuf>, found: &mut Vec<JavaInstall>| {
        if let Some(install) = install {
            let key = Path::new(&install.path)
                .canonicalize()
                .unwrap_or_else(|_| PathBuf::from(&install.path));
            if !seen.contains(&key) {
                seen.push(key);
                found.push(install);
            }
        }
    };

    // JAVA_HOME — самый приоритетный источник.
    if let Ok(home) = std::env::var("JAVA_HOME") {
        let exe = Path::new(&home).join("bin").join(if cfg!(windows) { "java.exe" } else { "java" });
        if exe.is_file() {
            push(probe_java(&exe, "JAVA_HOME"), &mut seen, &mut found);
        }
    }

    for (dir, vendor) in candidate_dirs() {
        let exe = dir.join("bin").join(if cfg!(windows) { "java.exe" } else { "java" });
        push(probe_java(&exe, vendor), &mut seen, &mut found);
    }

    // java из PATH (если не пересёкся с предыдущими).
    let path_exe = if cfg!(windows) { "java.exe" } else { "java" };
    if let Ok(output) = Command::new("where").arg(path_exe).output().or_else(|_| {
        let mut c = Command::new("which");
        c.arg(path_exe);
        no_window(&mut c);
        c.output()
    }) {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(first) = text.lines().next() {
                let exe = Path::new(first.trim());
                if exe.is_file() {
                    push(probe_java(exe, "PATH"), &mut seen, &mut found);
                }
            }
        }
    }

    found.sort_by(|a, b| a.version.cmp(&b.version));
    found
}

/// Проверить Java для сборки: что требуется, что установлено, что скачать.
#[tauri::command]
pub async fn check_java(mc_version: String) -> Result<JavaCheck, String> {
    let required = required_java_for_mc(&mc_version);
    let installed = tokio::task::spawn_blocking(scan_java_inner)
        .await
        .map_err(|err| format!("Сканирование Java не завершилось: {err}"))?;

    let recommended = installed
        .iter()
        .filter(|install| install.version >= required)
        .min_by_key(|install| install.version)
        .cloned();

    let download_url = if recommended.is_none() && !installed.is_empty() {
        // Есть Java, но старее требуемой — подсказываем скачать новую.
        Some(adoptium_download_url(required))
    } else if installed.is_empty() {
        Some(adoptium_download_url(required))
    } else {
        None
    };

    Ok(JavaCheck {
        required,
        installed,
        recommended,
        download_url,
    })
}

/// Найти `bin/java.exe` внутри распакованной runtime-папки.
pub fn find_java_exe(dir: &Path) -> Option<PathBuf> {
    let names: [&str; 2] = if cfg!(windows) {
        ["java.exe", "javaw.exe"]
    } else {
        ["java", "java"]
    };
    let direct = dir.join("bin").join(names[0]);
    if direct.is_file() {
        return Some(direct);
    }
    let mut stack = vec![(dir.to_path_buf(), 0u8)];
    while let Some((current, depth)) = stack.pop() {
        if depth > 4 {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push((path, depth + 1));
            } else if let Some(file) = path.file_name().and_then(|n| n.to_str()) {
                if names.contains(&file) && path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    None
}

fn adoptium_zip_url(java_major: u8) -> String {
    format!(
        "https://api.adoptium.net/v3/binary/latest/{java_major}/ga/{}/{}/jre/hotspot/eclipse?project=jdk",
        adoptium_os(),
        adoptium_arch()
    )
}

/// Скачать и распаковать Temurin JRE в `game_dir/runtimes/temurin-<major>`.
/// Adoptium отдаёт zip на Windows и tar.gz на Linux/macOS — ссылка одна.
pub async fn install_java_runtime(
    game_dir: &Path,
    java_major: u8,
    state: &std::sync::Arc<crate::net::download::DownloadState>,
    rep: &crate::core::progress::Reporter,
) -> Result<PathBuf, String> {
    let root = game_dir.join("runtimes").join(format!("temurin-{java_major}"));
    if let Some(exe) = find_java_exe(&root) {
        return Ok(exe);
    }
    std::fs::create_dir_all(&root).map_err(|err| format!("Не удалось создать папку runtimes: {err}"))?;
    rep.launch(
        crate::launch::progress::LaunchStatus::Downloading,
        30,
        format!("Скачивание Java {java_major} (Temurin JRE)…"),
    );
    let archive_name = if cfg!(windows) {
        format!("temurin-{java_major}.zip")
    } else {
        format!("temurin-{java_major}.tar.gz")
    };
    let archive = root.join(&archive_name);
    let url = adoptium_zip_url(java_major);
    let client = crate::net::api::client(std::time::Duration::from_secs(600))?;
    crate::net::download::download_to_file(
        &client,
        &url,
        &archive,
        None,
        600 * 1024 * 1024,
        state,
    )
    .await?;
    rep.launch(
        crate::launch::progress::LaunchStatus::Preparing,
        55,
        format!("Распаковка Java {java_major}…"),
    );
    let archive_clone = archive.clone();
    let root_clone = root.clone();
    let is_tar_gz = archive_name.ends_with(".tar.gz");
    tokio::task::spawn_blocking(move || {
        if is_tar_gz {
            crate::core::versions::extract_tar_gz(&archive_clone, &root_clone)
        } else {
            crate::core::versions::extract_zip(&archive_clone, &root_clone, None, 1024 * 1024 * 1024)
        }
    })
    .await
    .map_err(|err| format!("Распаковка Java прервалась: {err}"))??;
    let _ = std::fs::remove_file(&archive);
    find_java_exe(&root).ok_or_else(|| {
        format!("В скачанном архиве Java {java_major} не найден bin/java")
    })
}

/// Подобрать или установить подходящую Java для версии Minecraft.
pub async fn ensure_java_inner(
    _app: &tauri::AppHandle,
    mc: &str,
    config: &crate::core::config::LauncherConfig,
    state: &std::sync::Arc<crate::net::download::DownloadState>,
    rep: &crate::core::progress::Reporter,
    game_dir: &Path,
) -> Result<PathBuf, String> {
    let required = required_java_for_mc(mc);
    let manual = config.java_path.trim();
    if !manual.is_empty() {
        let path = PathBuf::from(manual);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!("Указанная в настройках Java не найдена: {manual}"));
    }
    let installed = tokio::task::spawn_blocking(scan_java_inner)
        .await
        .map_err(|err| format!("Сканирование Java не завершилось: {err}"))?;
    if let Some(found) = installed
        .iter()
        .filter(|install| install.version >= required)
        .min_by_key(|install| install.version)
    {
        return Ok(PathBuf::from(&found.path));
    }
    if !config.auto_java {
        return Err(format!(
            "Java {required} не найдена, а автозагрузка Java отключена в настройках."
        ));
    }
    install_java_runtime(game_dir, required, state, rep).await
}

/// Команда установки Java под версию Minecraft (кнопка в настройках).
#[tauri::command]
pub async fn install_java(
    app: tauri::AppHandle,
    mc_version: String,
) -> Result<String, String> {
    let config = crate::core::config::load_config_inner(&app);
    let game_dir = PathBuf::from(&config.game_dir);
    let state = std::sync::Arc::new(crate::net::download::DownloadState::default());
    let rep = crate::core::progress::Reporter::new(app.clone());
    let exe = install_java_runtime(&game_dir, required_java_for_mc(&mc_version), &state, &rep).await?;
    Ok(exe.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mc_version_maps_to_required_java() {
        // Спека FenixCraft: 1.21.1 → 21, 26.x → 25.
        assert_eq!(required_java_for_mc("1.21.1"), 21);
        assert_eq!(required_java_for_mc("1.21.4"), 21);
        assert_eq!(required_java_for_mc("26.2"), 25);
        assert_eq!(required_java_for_mc("26.1.2"), 25);
        // Классика.
        assert_eq!(required_java_for_mc("1.20.1"), 17);
        assert_eq!(required_java_for_mc("1.18.2"), 17);
        assert_eq!(required_java_for_mc("1.17.1"), 16);
        assert_eq!(required_java_for_mc("1.16.5"), 8);
        assert_eq!(required_java_for_mc("1.12.2"), 8);
        // Мусор на входе — безопасный современный дефолт.
        assert_eq!(required_java_for_mc("???"), 21);
        assert_eq!(required_java_for_mc(""), 21);
    }

    #[test]
    fn java_version_output_is_parsed() {
        assert_eq!(
            parse_java_version("openjdk version \"21.0.4\" 2024-07-16\nOpenJDK 64-Bit Server VM"),
            Some(21)
        );
        assert_eq!(
            parse_java_version("java version \"1.8.0_412\"\nJava(TM) SE Runtime Environment"),
            Some(8)
        );
        assert_eq!(
            parse_java_version("openjdk 17.0.9 2023-10-17"),
            None // без кавычек парсер не угадывает
        );
        assert_eq!(parse_java_version("мусор"), None);
    }

    #[test]
    fn adoptium_url_points_to_jre_binary() {
        let url = adoptium_download_url(21);
        let os = match std::env::consts::OS {
            "windows" => "windows",
            "macos" => "mac",
            _ => "linux",
        };
        let expected = format!("https://api.adoptium.net/v3/binary/latest/21/ga/{os}/");
        assert!(url.starts_with(&expected), "url = {url}");
        assert!(url.contains("/jre/hotspot/eclipse"));
    }
}