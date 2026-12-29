//! Шифрование секретов средствами Windows DPAPI: расшифровать может только тот же
//! пользователь на этом же компьютере. Формат сохранения — строка `dpapi:<base64>`.
//! Незашифрованные старые значения возвращаются как есть.

pub const PREFIX: &str = "dpapi:";

#[cfg(windows)]
fn crypt(protect: bool, data: &[u8]) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        if protect {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                0,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                0,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return None;
    }
    let bytes = unsafe {
        if output.pbData.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
        }
    };
    if !output.pbData.is_null() {
        unsafe {
            LocalFree(output.pbData as *mut core::ffi::c_void);
        }
    }
    Some(bytes)
}

#[cfg(not(windows))]
fn crypt(_protect: bool, _data: &[u8]) -> Option<Vec<u8>> {
    None
}

/// Зашифровать строку. При ошибке или на других ОС возвращается исходная строка
/// (поведение как в Texel: не блокировать вход из-за DPAPI).
pub fn protect(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    match crypt(true, text.as_bytes()) {
        Some(encrypted) => format!(
            "{PREFIX}{}",
            base64::engine::general_purpose::STANDARD.encode(encrypted)
        ),
        None => text.to_string(),
    }
}

/// Расшифровать строку. Открытые значения возвращаются как есть; чужие — `None`.
pub fn unprotect(text: &str) -> Option<String> {
    if !text.starts_with(PREFIX) {
        return Some(text.to_string());
    }
    let raw = base64::engine::general_purpose::STANDARD
        .decode(&text[PREFIX.len()..])
        .ok()?;
    let plain = crypt(false, &raw)?;
    String::from_utf8(plain).ok()
}

/// Зашифрован ли секрет.
pub fn is_sealed(text: &str) -> bool {
    text.starts_with(PREFIX)
}

// Импорт Engine для decode в unprotect.
use base64::Engine as _;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_values_pass_through() {
        assert_eq!(unprotect("plain-token").as_deref(), Some("plain-token"));
        assert!(!is_sealed("plain-token"));
        assert_eq!(protect(""), "");
    }

    #[cfg(windows)]
    #[test]
    fn roundtrip_through_dpapi() {
        let sealed = protect("secret-token-123");
        assert!(is_sealed(&sealed));
        assert_ne!(sealed, "secret-token-123");
        assert_eq!(unprotect(&sealed).as_deref(), Some("secret-token-123"));
        assert!(unprotect("dpapi:not-base64!!").is_none());
    }
}
