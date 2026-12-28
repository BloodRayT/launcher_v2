//! Запуск игры: построение classpath, аргументы JVM, spawn процесса Java,
//! стриминг stdout/stderr в UI через события Tauri.

pub mod process;