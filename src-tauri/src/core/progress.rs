//! Единый репортёр прогресса: этапы запуска идут в `launch-progress`,
//! установка модов/сборок — в `install-progress`.

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::launch::progress::{self as launch_progress, LaunchStatus};

pub const EVENT_INSTALL_PROGRESS: &str = "install-progress";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgress {
    pub progress: u8,
    pub message: String,
    pub done: bool,
    pub failed: bool,
}

#[derive(Clone)]
pub struct Reporter {
    app: AppHandle,
}

impl Reporter {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }

    pub fn app(&self) -> &AppHandle {
        &self.app
    }

    /// Прогресс запуска игры (status: preparing/downloading/launching/running/error).
    pub fn launch(&self, status: LaunchStatus, pct: u8, message: impl Into<String>) {
        launch_progress::emit(&self.app, status, pct, message);
    }

    /// Промежуточный прогресс установки/операции в разделе сборок.
    pub fn info(&self, pct: u8, message: impl Into<String>) {
        self.install(pct, message.into(), false, false);
    }

    pub fn done(&self, message: impl Into<String>) {
        self.install(100, message.into(), true, false);
    }

    pub fn fail(&self, message: impl Into<String>) {
        self.install(0, message.into(), false, true);
    }

    pub fn install(&self, pct: u8, message: String, done: bool, failed: bool) {
        let _ = self.app.emit(
            EVENT_INSTALL_PROGRESS,
            InstallProgress {
                progress: pct.min(100),
                message,
                done,
                failed,
            },
        );
    }
}
