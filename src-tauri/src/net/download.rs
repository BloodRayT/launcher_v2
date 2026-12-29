//! Загрузчик файлов с проверкой контрольных сумм, ограничением размера и
//! отменой. Используется установщиком версий, Java, Modrinth и .mrpack.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use futures_util::StreamExt;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};

/// Общее состояние отмены текущей загрузки (устанавливается командой cancel).
#[derive(Default)]
pub struct DownloadState {
    pub cancel: AtomicBool,
}

impl DownloadState {
    pub fn reset(&self) {
        self.cancel.store(false, Ordering::SeqCst);
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

/// Ожидаемая контрольная сумма файла.
#[derive(Debug, Clone)]
pub enum Hash {
    Sha1(String),
    Sha256(String),
    Sha512(String),
}

impl Hash {
    pub fn matches(&self, actual_hex: &str) -> bool {
        match self {
            Hash::Sha1(expected) | Hash::Sha256(expected) | Hash::Sha512(expected) => {
                !expected.is_empty() && expected.eq_ignore_ascii_case(actual_hex)
            }
        }
    }
    pub fn matches_bytes(&self, bytes: &[u8]) -> bool {
        let actual = match self {
            Hash::Sha1(_) => sha1_bytes(bytes),
            Hash::Sha256(_) => sha256_bytes(bytes),
            Hash::Sha512(_) => sha512_bytes(bytes),
        };
        self.matches(&actual)
    }
    pub fn matches_file(&self, path: &Path) -> bool {
        let actual = match self {
            Hash::Sha1(_) => sha1_file(path),
            Hash::Sha256(_) => sha256_file(path),
            Hash::Sha512(_) => sha512_file(path),
        };
        actual.as_deref().is_some_and(|hex| self.matches(hex))
    }
}

pub fn sha512_bytes(bytes: &[u8]) -> String {
    hex(&Sha512::digest(bytes))
}

pub fn sha512_file(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha512::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Some(hex(&hasher.finalize()))
}

pub const CANCELLED: &str = "Загрузка отменена.";

pub fn is_cancelled_error(err: &str) -> bool {
    err == CANCELLED
}

pub fn sha1_bytes(bytes: &[u8]) -> String {
    hex(&Sha1::digest(bytes))
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub fn sha1_file(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Some(hex(&hasher.finalize()))
}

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
    Some(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Скачать URL в память с ограничением размера.
pub async fn fetch_bytes(
    client: &reqwest::Client,
    url: &str,
    max_bytes: usize,
    state: &DownloadState,
) -> Result<Vec<u8>, String> {
    if state.is_cancelled() {
        return Err(CANCELLED.to_string());
    }
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|err| format!("Сеть недоступна ({url}): {err}"))?;
    if !response.status().is_success() {
        return Err(format!("Сервер ответил {} на {url}", response.status().as_u16()));
    }
    if let Some(len) = response.content_length() {
        if len as usize > max_bytes {
            return Err(format!("Ответ превышает допустимый размер ({max_bytes} байт)"));
        }
    }
    let mut out = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if state.is_cancelled() {
            return Err(CANCELLED.to_string());
        }
        let chunk = chunk.map_err(|err| format!("Обрыв загрузки: {err}"))?;
        if out.len() + chunk.len() > max_bytes {
            return Err(format!("Ответ превышает допустимый размер ({max_bytes} байт)"));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// Скачать файл в `dest` с проверкой суммы, ограничением размера и отменой.
/// Уже существующий файл с верной суммой не перекачивается.
pub async fn download_to_file(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected: Option<&Hash>,
    max_bytes: u64,
    state: &DownloadState,
) -> Result<u64, String> {
    if let Some(hash) = expected {
        if dest.is_file() && hash.matches_file(dest) {
            return Ok(fs::metadata(dest).map(|m| m.len()).unwrap_or(0));
        }
    }
    if state.is_cancelled() {
        return Err(CANCELLED.to_string());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Не удалось создать папку {}: {err}", parent.display()))?;
    }

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|err| format!("Сеть недоступна: {err}"))?;
    if !response.status().is_success() {
        return Err(format!("Сервер ответил {} на {url}", response.status().as_u16()));
    }
    if let Some(len) = response.content_length() {
        if len > max_bytes {
            return Err(format!("Файл больше допустимого размера ({max_bytes} байт)"));
        }
    }

    let tmp = temp_sibling(dest, "part");
    let mut file = File::create(&tmp)
        .map_err(|err| format!("Не удалось создать файл {}: {err}", tmp.display()))?;
    let mut written: u64 = 0;
    let mut stream = response.bytes_stream();
    let result: Result<(), String> = async {
        while let Some(chunk) = stream.next().await {
            if state.is_cancelled() {
                return Err(CANCELLED.to_string());
            }
            let chunk = chunk.map_err(|err| format!("Обрыв загрузки: {err}"))?;
            written += chunk.len() as u64;
            if written > max_bytes {
                return Err(format!("Файл больше допустимого размера ({max_bytes} байт)"));
            }
            file.write_all(&chunk)
                .map_err(|err| format!("Ошибка записи {}: {err}", tmp.display()))?;
        }
        file.flush().map_err(|err| format!("Ошибка записи: {err}"))?;
        Ok(())
    }
    .await;
    drop(file);
    if let Err(err) = result {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }

    if let Some(hash) = expected {
        if !hash.matches_file(&tmp) {
            let _ = fs::remove_file(&tmp);
            return Err(format!(
                "Контрольная сумма не совпала для {}",
                dest.file_name().and_then(|n| n.to_str()).unwrap_or("файла")
            ));
        }
    }
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp, dest)
        .map_err(|err| format!("Не удалось сохранить {}: {err}", dest.display()))?;
    Ok(written)
}

fn temp_sibling(dest: &Path, suffix: &str) -> PathBuf {
    let name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let nonce = uuid::Uuid::new_v4().simple().to_string();
    dest.with_file_name(format!(".{name}.{}.{suffix}", &nonce[..8]))
}
