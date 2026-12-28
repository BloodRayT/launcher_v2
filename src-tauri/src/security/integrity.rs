//! Целостность файлов сборок: SHA-256, безопасное склеивание путей из манифеста
//! и проверка идентификаторов профилей. Манифест приходит по сети, поэтому
//! каждый путь и хеш проверяются до записи на диск.

use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

/// Hex SHA-256: 64 символа [0-9a-fA-F].
pub fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// SHA-256 байтов в нижнем регистре hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// SHA-256 файла потоково (файлы сборок бывают крупными).
pub fn sha256_file(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    Some(out)
}

/// Безопасно склеить относительный путь из манифеста с корнем установки.
/// `None` для абсолютных путей, `..`, префиксов от дискового пространства
/// (`C:`) и пустых строк — манифест не должен выводить файлы за пределы roots.
pub fn safe_join(root: &Path, relative: &str) -> Option<PathBuf> {
    let relative = relative.trim();
    if relative.is_empty() {
        return None;
    }
    let path = Path::new(relative);
    if path.is_absolute() {
        return None;
    }
    let mut joined = root.to_path_buf();
    for component in path.components() {
        match component {
            Component::Normal(part) => joined.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if joined == root.to_path_buf() {
        return None;
    }
    Some(joined)
}

/// Имя сборки/профиля: латиница, цифры, точка, дефис и подчёркивание,
/// без `..` и разделителей — имя используется как имя папки инстанса.
pub fn is_safe_profile_id(profile: &str) -> bool {
    let profile = profile.trim();
    !profile.is_empty()
        && profile.len() <= 96
        && !profile.contains("..")
        && profile
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"hello world"),
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
        );
        assert!(is_sha256_hex(&sha256_hex(b"x")));
        assert!(!is_sha256_hex("z".repeat(64).as_str()));
        assert!(!is_sha256_hex("abc"));
    }

    #[test]
    fn safe_join_blocks_escapes_and_allows_normal_paths() {
        let root = Path::new("root");
        assert_eq!(
            safe_join(root, "mods/a.jar").unwrap(),
            Path::new("root/mods/a.jar")
        );
        assert_eq!(
            safe_join(root, "./config/b.txt").unwrap(),
            Path::new("root/config/b.txt")
        );
        assert!(safe_join(root, "../evil.exe").is_none());
        assert!(safe_join(root, "mods/../../evil.exe").is_none());
        assert!(safe_join(root, "/etc/passwd").is_none());
        assert!(safe_join(root, r"C:\Windows\evil.exe").is_none());
        assert!(safe_join(root, "   ").is_none());
        assert!(safe_join(root, ".").is_none());
    }

    #[test]
    fn profile_ids_are_folder_safe() {
        assert!(is_safe_profile_id("fenix-1.21.1"));
        assert!(is_safe_profile_id("1.21.11-fabric"));
        assert!(!is_safe_profile_id(".."));
        assert!(!is_safe_profile_id("a/b"));
        assert!(!is_safe_profile_id("a\\b"));
        assert!(!is_safe_profile_id(""));
        assert!(!is_safe_profile_id("сборка"));
    }

    #[test]
    fn sha256_file_matches_sha256_hex() {
        let dir = std::env::temp_dir().join("fenix-integrity-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.bin");
        std::fs::write(&path, b"fenix").unwrap();
        assert_eq!(sha256_file(&path).unwrap(), sha256_hex(b"fenix"));
        std::fs::remove_dir_all(&dir).ok();
    }
}