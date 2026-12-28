// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/

pub mod auth;
pub mod core;
pub mod java;
pub mod launch;
pub mod net;
pub mod security;
pub mod updater;

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            use tauri::Manager;
            app.manage(net::status::ServersStatusState::default());
            net::status::spawn_monitor(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            launch::launch_profile,
            net::status::get_servers_status,
            core::config::load_config,
            core::config::save_config,
            core::config::get_app_version,
            core::config::open_game_dir,
            core::config::save_journal,
            core::promo::redeem_promo,
            core::cosmetics::list_cosmetics,
            core::cosmetics::upload_skin,
            core::cosmetics::fetch_ely_skin,
            core::news::get_news,
            core::sync::sync_profile,
            core::telegram::request_telegram_link,
            core::telegram::get_telegram_link,
            core::telegram::confirm_telegram_link,
            core::telegram::unlink_telegram,
            auth::ely::ely_login,
            auth::ely::get_ely_session,
            auth::ely::ely_refresh,
            auth::ely::ely_logout,
            java::manager::check_java,
            updater::updater::check_update,
            updater::updater::download_update,
            updater::updater::open_updates_dir
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
