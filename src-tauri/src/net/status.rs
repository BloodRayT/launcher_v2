//! Мониторинг игровых серверов FenixCraft по протоколу Minecraft Server List Ping.
//!
//! Раз в [`POLL_INTERVAL`] секунд фоновый tokio-цикл опрашивает серверы по TCP
//! (handshake → status request → JSON), кладёт агрегированный снимок в
//! `RwLock`-состояние [`ServersStatusState`] и отправляет событие
//! `servers-status` в WebView. Формат совпадает с `ServersStatusPayload`
//! в `src/lib/stores/servers.svelte.ts`.

use std::io;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::RwLock;
use tokio::time::timeout;

pub const EVENT_SERVERS_STATUS: &str = "servers-status";

/// Интервал опроса серверов (по спеке — 30–60 с).
pub const POLL_INTERVAL: Duration = Duration::from_secs(45);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const READ_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_PACKET_LEN: usize = 2 * 1024 * 1024;
/// Версия протокола в handshake (1.21.1). Для status-запроса серверы её не проверяют.
const STATUS_PROTOCOL: i32 = 767;

struct MonitoredServer {
    id: &'static str,
    name: &'static str,
    host: &'static str,
    port: u16,
}

/// Серверы, за которыми следит лаунчер: play (сборка 1.21.1) и play2 (сборка 26.2).
const MONITORED_SERVERS: &[MonitoredServer] = &[
    MonitoredServer {
        id: "survival",
        name: "FenixCraft",
        host: "play.fenixcraft.ru",
        port: 25565,
    },
    MonitoredServer {
        id: "fenix-26.2",
        name: "FenixCraft 26.2",
        host: "play2.fenixcraft.ru",
        port: 25565,
    },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub id: String,
    pub name: String,
    pub address: String,
    pub online: bool,
    pub players_online: u32,
    pub players_max: u32,
    pub version: Option<String>,
    pub latency_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServersStatusPayload {
    pub online_servers: u32,
    pub total_servers: u32,
    pub total_players: u32,
    pub max_players: u32,
    pub servers: Vec<ServerStatus>,
    /// Unix-время (мс), когда снят снимок.
    pub updated_at: u64,
}

/// Последний снимок мониторинга. Живёт в Tauri managed state.
#[derive(Default)]
pub struct ServersStatusState {
    snapshot: RwLock<Option<ServersStatusPayload>>,
}

impl ServersStatusState {
    pub async fn snapshot(&self) -> Option<ServersStatusPayload> {
        self.snapshot.read().await.clone()
    }

    async fn store(&self, payload: &ServersStatusPayload) {
        *self.snapshot.write().await = Some(payload.clone());
    }
}

/// Команда для WebView: мгновенно отдать последний снимок, не дожидаясь
/// следующего тика мониторинга (при старте может быть `null`).
#[tauri::command]
pub async fn get_servers_status(
    state: tauri::State<'_, ServersStatusState>,
) -> Result<Option<ServersStatusPayload>, String> {
    Ok(state.snapshot().await)
}

/// Запустить фоновый цикл мониторинга. Первый опрос — сразу, дальше раз в
/// [`POLL_INTERVAL`]. Ошибки сети не роняют цикл: сервер просто помечается offline.
pub fn spawn_monitor(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let payload = collect_status().await;
            if let Some(state) = app.try_state::<ServersStatusState>() {
                state.store(&payload).await;
            }
            let _ = app.emit(EVENT_SERVERS_STATUS, &payload);
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    });
}

async fn collect_status() -> ServersStatusPayload {
    let mut servers = Vec::with_capacity(MONITORED_SERVERS.len());

    for target in MONITORED_SERVERS {
        let status = match ping_server(target.host, target.port).await {
            Ok(reply) => ServerStatus {
                id: target.id.to_string(),
                name: target.name.to_string(),
                address: display_address(target.host, target.port),
                online: true,
                players_online: reply.players_online,
                players_max: reply.players_max,
                version: reply.version,
                latency_ms: Some(reply.latency_ms),
            },
            Err(err) => {
                eprintln!("[servers] {}: {err}", target.host);
                ServerStatus {
                    id: target.id.to_string(),
                    name: target.name.to_string(),
                    address: display_address(target.host, target.port),
                    online: false,
                    players_online: 0,
                    players_max: 0,
                    version: None,
                    latency_ms: None,
                }
            }
        };
        servers.push(status);
    }

    let online_servers = servers.iter().filter(|s| s.online).count() as u32;
    let total_servers = servers.len() as u32;
    let total_players = servers
        .iter()
        .filter(|s| s.online)
        .map(|s| s.players_online)
        .sum();
    let max_players = servers
        .iter()
        .filter(|s| s.online)
        .map(|s| s.players_max)
        .sum();

    ServersStatusPayload {
        online_servers,
        total_servers,
        total_players,
        max_players,
        servers,
        updated_at: now_unix_ms(),
    }
}

fn display_address(host: &str, port: u16) -> String {
    if port == 25565 {
        host.to_string()
    } else {
        format!("{host}:{port}")
    }
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

// --- Minecraft Server List Ping (TCP, protocol 767+) ---

#[derive(Debug, PartialEq, Eq)]
struct PingReply {
    players_online: u32,
    players_max: u32,
    version: Option<String>,
    latency_ms: u64,
}

#[derive(Debug, Deserialize)]
struct StatusResponse {
    #[serde(default)]
    version: Option<VersionInfo>,
    #[serde(default)]
    players: Option<PlayersInfo>,
}

#[derive(Debug, Deserialize)]
struct VersionInfo {
    #[serde(default)]
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PlayersInfo {
    #[serde(default)]
    online: u32,
    #[serde(default)]
    max: u32,
}

async fn ping_server(host: &str, port: u16) -> Result<PingReply, String> {
    let stream = timeout(CONNECT_TIMEOUT, TcpStream::connect((host, port)))
        .await
        .map_err(|_| "таймаут подключения".to_string())?
        .map_err(|err| format!("соединение не установлено: {err}"))?;
    let mut stream = stream;
    let _ = stream.set_nodelay(true);

    // Handshake (next state = 1, status) + status request (id 0, пустое тело).
    let mut handshake = Vec::with_capacity(16 + host.len());
    write_varint(&mut handshake, 0x00);
    write_varint(&mut handshake, STATUS_PROTOCOL);
    write_varint(&mut handshake, host.len() as i32);
    handshake.extend_from_slice(host.as_bytes());
    handshake.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut handshake, 1);

    let mut packet = Vec::with_capacity(handshake.len() + 6);
    write_varint(&mut packet, handshake.len() as i32);
    packet.extend_from_slice(&handshake);
    packet.extend_from_slice(&[0x01, 0x00]);

    timeout(CONNECT_TIMEOUT, stream.write_all(&packet))
        .await
        .map_err(|_| "таймаут отправки запроса".to_string())?
        .map_err(|err| format!("ошибка отправки запроса: {err}"))?;

    let request_started = Instant::now();
    let body = timeout(READ_TIMEOUT, async {
        let len = read_varint_async(&mut stream).await?;
        if len <= 0 || len as usize > MAX_PACKET_LEN {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("некорректная длина пакета: {len}"),
            ));
        }
        let mut body = vec![0u8; len as usize];
        stream.read_exact(&mut body).await?;
        Ok::<Vec<u8>, io::Error>(body)
    })
    .await
    .map_err(|_| "сервер не ответил вовремя".to_string())?
    .map_err(|err| format!("ошибка чтения ответа: {err}"))?;
    let latency_ms = request_started.elapsed().as_millis() as u64;

    parse_status_packet(&body, latency_ms)
}

fn parse_status_packet(body: &[u8], latency_ms: u64) -> Result<PingReply, String> {
    let mut pos = 0usize;
    let packet_id = read_varint_from_slice(body, &mut pos)?;
    if packet_id != 0 {
        return Err(format!("неожиданный id пакета: {packet_id}"));
    }
    let json_len = read_varint_from_slice(body, &mut pos)?;
    if json_len < 0 {
        return Err("отрицательная длина JSON".to_string());
    }
    let start = pos;
    let end = start
        .checked_add(json_len as usize)
        .ok_or_else(|| "переполнение длины JSON".to_string())?;
    let slice = body
        .get(start..end)
        .ok_or_else(|| "JSON выходит за границы пакета".to_string())?;
    let text = std::str::from_utf8(slice).map_err(|_| "ответ сервера не в UTF-8".to_string())?;
    parse_status_json(text, latency_ms)
}

fn parse_status_json(text: &str, latency_ms: u64) -> Result<PingReply, String> {
    let response: StatusResponse =
        serde_json::from_str(text).map_err(|err| format!("некорректный JSON статуса: {err}"))?;
    let (players_online, players_max) = response
        .players
        .map(|p| (p.online, p.max))
        .unwrap_or((0, 0));
    let version = response
        .version
        .and_then(|v| v.name)
        .filter(|name| !name.trim().is_empty());
    Ok(PingReply {
        players_online,
        players_max,
        version,
        latency_ms,
    })
}

fn write_varint(out: &mut Vec<u8>, value: i32) {
    let mut rest = value as u32;
    loop {
        let mut byte = (rest & 0x7f) as u8;
        rest >>= 7;
        if rest != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if rest == 0 {
            break;
        }
    }
}

fn read_varint_from_slice(buf: &[u8], pos: &mut usize) -> Result<i32, String> {
    let mut result: u32 = 0;
    let mut shift = 0u32;
    loop {
        let byte = *buf
            .get(*pos)
            .ok_or_else(|| "неожиданный конец пакета".to_string())?;
        *pos += 1;
        result |= ((byte & 0x7f) as u32) << shift;
        if byte & 0x80 == 0 {
            return Ok(result as i32);
        }
        shift += 7;
        if shift >= 35 {
            return Err("слишком длинный varint".to_string());
        }
    }
}

async fn read_varint_async<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<i32> {
    let mut result: u32 = 0;
    let mut shift = 0u32;
    for _ in 0..5 {
        let byte = reader.read_u8().await?;
        result |= ((byte & 0x7f) as u32) << shift;
        if byte & 0x80 == 0 {
            return Ok(result as i32);
        }
        shift += 7;
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "слишком длинный varint",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_varint(value: i32) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_varint(&mut bytes, value);
        bytes
    }

    #[test]
    fn varint_roundtrip() {
        for value in [0, 1, 127, 128, 255, 767, 16384, 25565, i32::MAX] {
            let bytes = encode_varint(value);
            let mut pos = 0;
            assert_eq!(read_varint_from_slice(&bytes, &mut pos).unwrap(), value);
            assert_eq!(pos, bytes.len());
        }
    }

    #[test]
    fn parses_status_json() {
        let json = r#"{"version":{"name":"1.21.1","protocol":767},"players":{"max":20,"online":7},"description":{"text":"FenixCraft"}}"#;
        let reply = parse_status_json(json, 42).unwrap();
        assert_eq!(reply.players_online, 7);
        assert_eq!(reply.players_max, 20);
        assert_eq!(reply.version.as_deref(), Some("1.21.1"));
        assert_eq!(reply.latency_ms, 42);
    }

    #[test]
    fn parses_status_packet() {
        let json = r#"{"players":{"max":20,"online":3}}"#;
        let mut packet = vec![0x00];
        write_varint(&mut packet, json.len() as i32);
        packet.extend_from_slice(json.as_bytes());
        let reply = parse_status_packet(&packet, 10).unwrap();
        assert_eq!(reply.players_online, 3);
        assert_eq!(reply.players_max, 20);
        assert_eq!(reply.version, None);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_status_json("not json", 0).is_err());
        assert!(parse_status_packet(&[0x05], 0).is_err());
    }

    #[test]
    #[ignore = "живой сетевой запрос к play.fenixcraft.ru"]
    fn live_ping_play_fenixcraft_ru() {
        let reply = tauri::async_runtime::block_on(ping_server("play.fenixcraft.ru", 25565))
            .expect("пинг play.fenixcraft.ru");
        eprintln!("live ping reply: {reply:?}");
        assert!(reply.players_max > 0);
    }
}
