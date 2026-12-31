//! Сборка аргументов JVM и запуск процесса Java со стримингом лога игры.
//! Процесс живёт в `LaunchState`; отмена/остановка убивает его.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use crate::core::versions::{default_features, expand_args, ResolvedVersion};

pub const EVENT_GAME_LOG: &str = "game-log";
pub const EVENT_GAME_EXITED: &str = "game-exited";

/// Лог-строка игры, прилетает в UI (JournalPage / консоль запуска).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLogLine {
    /// "stdout" | "stderr"
    pub stream: &'static str,
    pub line: String,
}

/// Событие выхода игры.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameExited {
    pub code: Option<i32>,
    pub success: bool,
}

/// Общее состояние запущенной игры. Хранится в Tauri managed state.
#[derive(Default)]
pub struct LaunchState {
    pub child: Mutex<Option<Child>>,
    pub running: AtomicBool,
}

impl LaunchState {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone)]
pub struct AuthInfo {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    /// "mojang" (Ely.by, офлайн как в v1) или "msa" (Microsoft).
    pub user_type: String,
    /// XUID аккаунта Microsoft; "0" для Ely.by и офлайна.
    pub xuid: String,
    /// Сессия Ely.by подтверждена: к JVM подключается authlib-injector (`=ely.by`).
    pub ely_agent: bool,
}

/// Всё, что нужно для запуска конкретной версии.
#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub java_exe: PathBuf,
    pub game_dir: PathBuf,
    pub instance_dir: PathBuf,
    pub version_id: String,
    pub root_id: String,
    pub resolved: ResolvedVersion,
    pub auth: AuthInfo,
    pub memory_mb: u32,
    pub jvm_args: String,
    pub extra_jvm_args: Vec<String>,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    /// Адрес быстрого входа на сервер (host или host:port); None — одиночная игра.
    pub server: Option<String>,
    /// Загрузчик сборки ("vanilla", "fabric", "forge", "neoforge"): влияет на classpath.
    pub loader: String,
}

/// UUID офлайн-игры по нику: MD5("OfflinePlayer:<nick>") с версией 3.
pub fn offline_uuid(nick: &str) -> String {
    use md5::{Digest, Md5};
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{nick}").as_bytes());
    let mut bytes = hasher.finalize();
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Подставить `${key}` в строку шаблона.
pub fn substitute(template: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) => {
                let key = &after[..end];
                match vars.get(key) {
                    Some(value) => out.push_str(value),
                    None => {
                        out.push_str("${");
                        out.push_str(key);
                        out.push('}');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Разбить строку пользовательских JVM-аргументов (простая кавычка "...").
pub fn split_jvm_args(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Classpath: библиотеки по правилам + клиентский jar корневой версии.
pub fn classpath_entries(opts: &LaunchOptions) -> Vec<String> {
    let features = default_features();
    let libraries_dir = opts.game_dir.join("libraries");
    let mut entries: Vec<String> = Vec::new();
    for rel in crate::core::versions::library_paths(&opts.resolved, &features) {
        let path = libraries_dir.join(&rel);
        if path.is_file() {
            let text = path.to_string_lossy().into_owned();
            if !entries.contains(&text) {
                entries.push(text);
            }
        }
    }
    let client_jar = opts
        .game_dir
        .join("versions")
        .join(&opts.root_id)
        .join(format!("{}.jar", opts.root_id));
    // NeoForge и Forge используют свой пропатченный клиент: два клиента на classpath дают
    // конфликт модулей при старте. Вместо ванильного клиента кладём маленький jar с
    // version.json — по нему моды узнают версию игры (как в v1).
    if opts.loader.eq_ignore_ascii_case("neoforge") || opts.loader.eq_ignore_ascii_case("forge") {
        if let Ok(marker) = crate::core::skinloader::version_marker_jar(&client_jar) {
            entries.push(marker.to_string_lossy().into_owned());
        }
        return entries;
    }
    if client_jar.is_file() {
        entries.push(client_jar.to_string_lossy().into_owned());
    }
    entries
}

/// Быстрый вход на сервер (--quickPlayMultiplayer) появился в Minecraft 1.20;
/// версии 26.x и новее его тоже поддерживают.
pub fn supports_quick_play(version: &str) -> bool {
    let mut parts = version.split('.').map(|part| part.trim().parse::<u32>().unwrap_or(0));
    match (parts.next(), parts.next()) {
        (Some(1), Some(minor)) => minor >= 20,
        (Some(major), _) => major > 1,
        _ => false,
    }
}

/// Собрать полные аргументы java (без самого exe).
pub fn build_args(opts: &LaunchOptions) -> Vec<String> {
    let features = default_features();
    let sep = if cfg!(windows) { ";" } else { ":" };
    let classpath = classpath_entries(opts).join(sep);
    // Нативы распакованы ensure_vanilla в папку корневой (ванильной) версии.
    let natives = opts
        .game_dir
        .join("versions")
        .join(&opts.root_id)
        .join("natives");
    let memory = opts.memory_mb.clamp(512, 65536);
    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("natives_directory", natives.to_string_lossy().into_owned());
    vars.insert("launcher_name", "FenixCraft".into());
    vars.insert("launcher_version", env!("CARGO_PKG_VERSION").into());
    vars.insert("classpath", classpath);
    vars.insert("classpath_separator", sep.into());
    vars.insert(
        "library_directory",
        opts.game_dir.join("libraries").to_string_lossy().into_owned(),
    );
    vars.insert("version_name", opts.version_id.clone());
    vars.insert("game_directory", opts.instance_dir.to_string_lossy().into_owned());
    vars.insert(
        "assets_root",
        opts.game_dir.join("assets").to_string_lossy().into_owned(),
    );
    vars.insert("game_assets", opts.game_dir.join("assets").to_string_lossy().into_owned());
    vars.insert("assets_index_name", opts.resolved.asset_index_id.clone());
    vars.insert("auth_player_name", opts.auth.username.clone());
    vars.insert("auth_uuid", opts.auth.uuid.clone());
    vars.insert("auth_access_token", opts.auth.access_token.clone());
    vars.insert("auth_session", opts.auth.access_token.clone());
    vars.insert("auth_xuid", opts.auth.xuid.clone());
    vars.insert("clientid", String::new());
    vars.insert("user_type", opts.auth.user_type.clone());
    vars.insert("user_properties", "{}".into());
    vars.insert("version_type", opts.resolved.version_type.clone());
    vars.insert("resolution_width", opts.width.to_string());
    vars.insert("resolution_height", opts.height.to_string());

    let mut args: Vec<String> = Vec::new();
    args.push(format!("-Xmx{memory}M"));
    args.push(format!("-Xms{}M", memory.min(512)));
    for arg in split_jvm_args(&opts.jvm_args) {
        if arg.starts_with("-Xmx") || arg.starts_with("-Xms") {
            continue;
        }
        args.push(arg);
    }
    args.push(format!(
        "-Djava.library.path={}",
        natives.to_string_lossy()
    ));
    args.push("-Dminecraft.launcher.brand=FenixCraft".into());
    args.push(format!("-Dminecraft.launcher.version={}", env!("CARGO_PKG_VERSION")));
    for extra in &opts.extra_jvm_args {
        args.push(extra.clone());
    }
    for raw in expand_args(&opts.resolved.jvm_args, &features) {
        args.push(substitute(&raw, &vars));
    }
    args.push(opts.resolved.main_class.clone());

    if !opts.resolved.game_args.is_empty() {
        for raw in expand_args(&opts.resolved.game_args, &features) {
            args.push(substitute(&raw, &vars));
        }
    } else if let Some(legacy) = &opts.resolved.minecraft_arguments {
        for raw in legacy.split_whitespace() {
            args.push(substitute(raw, &vars));
        }
    }

    // Быстрый вход на сервер: --quickPlayMultiplayer поддерживается MC 1.20+ и 26.x.
    // Адрес передаёт UI (сервер выбранной сборки); пустой адрес — одиночная игра.
    if let Some(host) = opts.server.as_deref().map(str::trim).filter(|host| !host.is_empty()) {
        if supports_quick_play(&opts.root_id) {
            let target = if host.contains(':') {
                host.to_string()
            } else {
                format!("{host}:25565")
            };
            args.push("--quickPlayMultiplayer".into());
            args.push(target);
        }
    }
    args
}

#[cfg(windows)]
fn hide_console(command: &mut Command) {
    command.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}

/// Запустить процесс игры и настроить стриминг лога. Возвращает успех spawn.
pub async fn spawn(
    app: &AppHandle,
    opts: &LaunchOptions,
    state: Arc<LaunchState>,
) -> Result<(), String> {
    if state.is_running() {
        return Err("Игра уже запущена".into());
    }
    let args = build_args(opts);
    std::fs::create_dir_all(&opts.instance_dir)
        .map_err(|err| format!("Не удалось создать папку инстанса: {err}"))?;
    let mut command = Command::new(&opts.java_exe);
    command
        .args(&args)
        .current_dir(&opts.instance_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    hide_console(&mut command);
    let mut child = command
        .spawn()
        .map_err(|err| format!("Не удалось запустить Java ({}): {err}", opts.java_exe.display()))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    state.running.store(true, Ordering::SeqCst);
    *state.child.lock().await = Some(child);

    if let Some(out) = stdout {
        let app = app.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app.emit(
                    EVENT_GAME_LOG,
                    GameLogLine {
                        stream: "stdout",
                        line,
                    },
                );
            }
        });
    }
    if let Some(err) = stderr {
        let app = app.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app.emit(
                    EVENT_GAME_LOG,
                    GameLogLine {
                        stream: "stderr",
                        line,
                    },
                );
            }
        });
    }

    // Ожидание завершения процесса: периодический опрос, чтобы не держать мьютекс.
    let app = app.clone();
    let waiter_state = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            let mut guard = waiter_state.child.lock().await;
            let exit = match guard.as_mut() {
                Some(child) => match child.try_wait() {
                    Ok(Some(status)) => Some(status),
                    Ok(None) => None,
                    Err(_) => None,
                },
                None => {
                    return;
                }
            };
            if let Some(status) = exit {
                *guard = None;
                drop(guard);
                waiter_state.running.store(false, Ordering::SeqCst);
                let _ = app.emit(
                    EVENT_GAME_EXITED,
                    GameExited {
                        code: status.code(),
                        success: status.success(),
                    },
                );
                return;
            }
        }
    });
    Ok(())
}

/// Остановить игру (кнопка «Остановить» / отмена запуска).
pub async fn stop(state: &LaunchState) -> Result<bool, String> {
    let mut guard = state.child.lock().await;
    if let Some(child) = guard.as_mut() {
        child
            .kill()
            .await
            .map_err(|err| format!("Не удалось остановить игру: {err}"))?;
        *guard = None;
        state.running.store(false, Ordering::SeqCst);
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_uuid_is_stable_and_v3() {
        let a = offline_uuid("Player");
        let b = offline_uuid("Player");
        assert_eq!(a, b);
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "3");
        assert_ne!(offline_uuid("Player"), offline_uuid("Other"));
    }

    #[test]
    fn placeholders_are_substituted() {
        let mut vars = HashMap::new();
        vars.insert("auth_player_name", "Steve".to_string());
        vars.insert("classpath", "a.jar;b.jar".to_string());
        assert_eq!(
            substitute("--username ${auth_player_name} ${unknown}", &vars),
            "--username Steve ${unknown}"
        );
    }

    #[test]
    fn jvm_args_split_respects_quotes() {
        let args = split_jvm_args("-Xmx4G -Dfoo=\"a b\" -XX:+UseG1GC");
        assert_eq!(args, vec!["-Xmx4G", "-Dfoo=a b", "-XX:+UseG1GC"]);
    }

    #[test]
    fn quick_play_support_matches_minecraft_versions() {
        assert!(supports_quick_play("1.20"));
        assert!(supports_quick_play("1.20.1"));
        assert!(supports_quick_play("1.21.1"));
        assert!(supports_quick_play("26.2"));
        assert!(!supports_quick_play("1.19.4"));
        assert!(!supports_quick_play("1.12.2"));
        assert!(!supports_quick_play(""));
        assert!(!supports_quick_play("latest"));
    }
    #[test]
    fn forge_family_classpath_replaces_client_with_marker() {
        let dir = std::env::temp_dir().join(format!("fenix-cp-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let versions = dir.join("versions").join("1.21.1");
        std::fs::create_dir_all(&versions).unwrap();
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            writer
                .start_file("version.json", zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut writer, b"{}").unwrap();
            writer.finish().unwrap();
        }
        std::fs::write(versions.join("1.21.1.jar"), cursor.get_ref()).unwrap();
        let opts = LaunchOptions {
            java_exe: dir.join("java.exe"),
            game_dir: dir.clone(),
            instance_dir: dir.join("instance"),
            version_id: "neoforge-21.1.269".into(),
            root_id: "1.21.1".into(),
            resolved: ResolvedVersion {
                id: "neoforge-21.1.269".into(),
                root_id: "1.21.1".into(),
                main_class: "cpw.mods.bootstraplauncher.BootstrapLauncher".into(),
                libraries: vec![],
                jvm_args: vec![],
                game_args: vec![],
                minecraft_arguments: None,
                asset_index_id: "1.21.1".into(),
                java_major: 21,
                version_type: "release".into(),
            },
            auth: AuthInfo {
                username: "Steve".into(),
                uuid: "u".into(),
                access_token: "t".into(),
                user_type: "mojang".into(),
                xuid: "0".into(),
                ely_agent: false,
            },
            memory_mb: 4096,
            jvm_args: String::new(),
            extra_jvm_args: vec![],
            width: 800,
            height: 600,
            fullscreen: false,
            server: None,
            loader: "neoforge".into(),
        };
        let entries = classpath_entries(&opts);
        assert_eq!(entries.len(), 1, "ванильного клиента в classpath быть не должно");
        assert!(entries[0].ends_with("1.21.1-version.jar"));
        let vanilla = LaunchOptions {
            loader: "vanilla".into(),
            ..opts
        };
        let entries = classpath_entries(&vanilla);
        assert_eq!(entries.len(), 1);
        assert!(entries[0].ends_with("1.21.1.jar"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
