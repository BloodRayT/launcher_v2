//! События прогресса запуска: Rust → WebView по каналу `launch-progress`.
//! Формат совпадает с `LaunchProgressPayload` в `src/lib/stores/launch.svelte.ts`.

use serde::Serialize;
use tauri::{AppHandle, Emitter};

pub const EVENT_LAUNCH_PROGRESS: &str = "launch-progress";

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LaunchStatus {
    Preparing,
    Downloading,
    Launching,
    Running,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchProgress {
    pub status: LaunchStatus,
    /// Процент 0–100.
    pub progress: u8,
    pub message: String,
}

/// Отправить снимок прогресса во все окна. Ошибку доставки глотаем:
/// UI не должен падать из-за закрытого/уничтоженного окна.
pub fn emit(app: &AppHandle, status: LaunchStatus, progress: u8, message: impl Into<String>) {
    let payload = LaunchProgress {
        status,
        progress: progress.min(100),
        message: message.into(),
    };
    let _ = app.emit(EVENT_LAUNCH_PROGRESS, payload);
}
