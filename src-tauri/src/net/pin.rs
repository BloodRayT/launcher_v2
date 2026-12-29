//! Закреплённый IP сервера: сначала пробуем запомненный/вшитый адрес, и только
//! если он не отвечает — спрашиваем DNS. TLS по-прежнему проверяет сертификат на
//! имя домена, поэтому чужой сервер на старом IP не получит данные.

use std::fs;
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

/// Вшитый при сборке IP (переменная окружения FENIX_PINNED_IP), может быть пуст.
pub fn pinned_ip() -> String {
    option_env!("FENIX_PINNED_IP").unwrap_or("").trim().to_string()
}

fn read_remembered(store: &Path) -> String {
    fs::read_to_string(store)
        .map(|text| text.trim().chars().take(45).collect())
        .unwrap_or_default()
}

fn remember(store: &Path, ip: &str) {
    if let Some(parent) = store.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(store, ip);
}

/// Кандидаты адресов: запомненный, вшитый, затем системный DNS (без дублей).
pub fn candidate_ips(host: &str, remembered: &str, pinned: &str) -> Vec<IpAddr> {
    let mut out: Vec<IpAddr> = Vec::new();
    for raw in [remembered, pinned] {
        if let Ok(ip) = raw.trim().parse::<IpAddr>() {
            if !out.contains(&ip) {
                out.push(ip);
            }
        }
    }
    if let Ok(found) = (host, 443u16).to_socket_addrs() {
        for addr in found {
            if !out.contains(&addr.ip()) {
                out.push(addr.ip());
            }
        }
    }
    out
}

/// Проверить TCP-соединение с адресом.
fn reachable(ip: IpAddr, port: u16, timeout: Duration) -> bool {
    TcpStream::connect_timeout(&SocketAddr::new(ip, port), timeout).is_ok()
}

/// Найти рабочий IP для `host:port`, запомнить его и вернуть.
pub fn resolve_pinned(host: &str, port: u16, store: &Path) -> Result<IpAddr, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err("Не указан хост".into());
    }
    let remembered = read_remembered(store);
    let pinned = pinned_ip();
    let ips = candidate_ips(host, &remembered, &pinned);
    if ips.is_empty() {
        return Err(format!("Не удалось определить адрес {host}"));
    }
    for ip in &ips {
        if reachable(*ip, port, Duration::from_secs(3)) {
            remember(store, &ip.to_string());
            return Ok(*ip);
        }
    }
    Err(format!("Ни один адрес {host} не отвечает на порту {port}"))
}

/// Команда: проверить/закрепить IP сервера бекенда (для диагностики сети).
#[tauri::command]
pub fn resolve_backend_ip(app: tauri::AppHandle) -> Result<String, String> {
    let store = crate::core::config::app_data_dir(&app)?.join("netpin.txt");
    let ip = resolve_pinned("fenixcraft.ru", 443, &store)?;
    Ok(ip.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_and_pinned_go_first_without_duplicates() {
        let ips = candidate_ips("localhost", "127.0.0.1", "10.0.0.5");
        assert_eq!(ips.first(), Some(&IpAddr::from([127, 0, 0, 1])));
        if let Ok(pinned) = "10.0.0.5".parse::<IpAddr>() {
            assert!(ips.contains(&pinned));
        }
    }

    #[test]
    fn bad_host_is_an_error() {
        let store = std::env::temp_dir().join("fenix-netpin-test.txt");
        assert!(resolve_pinned("", 443, &store).is_err());
    }
}
