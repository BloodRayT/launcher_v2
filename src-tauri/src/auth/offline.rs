//! Пиратская авторизация: ник + офлайн-UUID, как в v1.
//!
//! Игра получает токен-заглушку и `--userType mojang`: сервер проекта (MixAuth)
//! узнаёт офлайн-профиль и просит пароль `/register` / `/login` уже в игре.

/// Токен-заглушка офлайн-игры (как в v1): игра ждёт непустой токен, сервер его не проверяет.
pub const OFFLINE_ACCESS_TOKEN: &str =
    "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJQbGF5ZXIiLCJuYW1lIjoiUGxheWVyIn0.signature";

/// Тип аккаунта для `--userType` (как в v1 для пиратки и Ely.by; Microsoft — `msa`).
pub const USER_TYPE: &str = "mojang";

/// Пиратский ник: 3–16 символов — латиница, цифры и `_` (как в v1).
pub fn valid_nick(nick: &str) -> bool {
    let len = nick.chars().count();
    (3..=16).contains(&len) && nick.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_nick_rules_match_v1() {
        assert!(valid_nick("Player"));
        assert!(valid_nick("Blood_RayT_1"));
        assert!(!valid_nick("ab"));
        assert!(!valid_nick("имя"));
        assert!(!valid_nick("too_long_nickname"));
        assert!(!valid_nick("bad-nick"));
        assert!(!valid_nick("has space"));
    }

    #[test]
    fn offline_token_looks_like_jwt_and_is_not_empty() {
        assert_eq!(OFFLINE_ACCESS_TOKEN.split('.').count(), 3);
        assert_eq!(USER_TYPE, "mojang");
    }
}
