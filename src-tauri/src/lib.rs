// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/

use std::sync::Arc;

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
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            use tauri::Manager;
            app.manage(net::status::ServersStatusState::default());
            app.manage(Arc::new(launch::process::LaunchState::default()));
            app.manage(Arc::new(net::download::DownloadState::default()));
            updater::updater::cleanup_old_exe_on_start();
            net::status::spawn_monitor(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            // Запуск игры
            launch::launch_profile,
            launch::cancel_launch,
            launch::is_game_running,
            // Сеть и статус серверов
            net::status::get_servers_status,
            net::pin::resolve_backend_ip,
            // Конфиг и окружение
            core::config::load_config,
            core::config::save_config,
            core::config::patch_config,
            core::config::get_app_version,
            core::config::is_portable,
            core::config::open_game_dir,
            core::config::save_journal,
            // Профили сборок, версии, загрузчики
            core::profiles::list_profiles,
            core::profiles::create_profile,
            core::profiles::save_profile,
            core::profiles::delete_profile,
            core::profiles::select_profile,
            core::versions::list_mc_versions,
            core::loaders::list_loader_versions,
            core::loaders::install_loader,
            core::install::install_profile,
            // Java
            java::manager::check_java,
            java::manager::install_java,
            // Sync, новости, косметика, Telegram
            core::sync::sync_profile,
            core::news::get_news,
            core::cosmetics::list_cosmetics,
            core::cosmetics::upload_skin,
            core::cosmetics::fetch_ely_skin,
            core::telegram::request_telegram_link,
            core::telegram::get_telegram_link,
            core::telegram::confirm_telegram_link,
            core::telegram::unlink_telegram,
            // Авторизация Ely.by (не менять)
            auth::ely::ely_login,
            auth::ely::get_ely_session,
            auth::ely::ely_refresh,
            auth::ely::ely_logout,
            // Авторизация Microsoft (device code, лицензия)
            auth::microsoft::ms_login_available,
            auth::microsoft::ms_login_start,
            auth::microsoft::ms_login_cancel,
            auth::microsoft::ms_logout,
            // Доступ: launcher-ID, бан, выход из лаунчера
            core::ban::check_access,
            core::ban::exit_launcher,
            // Админ-кабинет: скрытый вход (пароль+2FA) и прокси panel-API
            core::panel::panel_login,
            core::panel::panel_request,
            // Серверная экономика игрока: баланс, ежедневка, промокоды, кейсы, магазин
            core::economy::economy_me,
            core::economy::economy_daily,
            core::economy::economy_redeem,
            core::economy::economy_cases,
            core::economy::economy_open_case,
            core::economy::economy_cosmetics,
            core::economy::economy_buy,
            // Скины в игре (authlib-injector)
            core::gameskins::check_authlib_server,
            // Modrinth
            core::modrinth::search_modrinth,
            core::modrinth::get_modrinth_project,
            core::modrinth::get_modrinth_versions,
            core::modrinth::install_modrinth,
            core::modrinth::list_installed_modrinth,
            core::modrinth::remove_installed_file,
            core::modrinth::add_local_content,
            core::modrinth::open_instance_dir,
            // .mrpack
            core::mrpack::search_mrpack,
            core::mrpack::inspect_mrpack,
            core::mrpack::install_mrpack,
            core::mrpack::install_modrinth_modpack,
            // Сборки сообщества
            core::community::list_community_packs,
            core::community::get_community_pack,
            core::community::install_community_pack,
            core::community::publish_community_pack,
            core::community::rate_community_pack,
            // Соцсеть: друзья, блокировка, кланы, чат
            core::social::social_friends,
            core::social::social_friend_request,
            core::social::social_friend_accept,
            core::social::social_friend_decline,
            core::social::social_friend_remove,
            core::social::social_block_add,
            core::social::social_block_remove,
            core::social::social_clans,
            core::social::social_my_clan,
            core::social::social_clan_create,
            core::social::social_clan_invite,
            core::social::social_clan_accept,
            core::social::social_clan_decline,
            core::social::social_clan_leave,
            core::social::social_clan_kick,
            core::social::social_clan_rank,
            core::social::social_chat_get,
            core::social::social_chat_post,
            // Ивенты
            core::events::events_list,
            core::events::event_join,
            core::events::event_leave,
            core::events::event_wins,
            // Админка
            core::admin::admin_online,
            core::admin::admin_notices,
            core::admin::notice_save,
            core::admin::notice_remove,
            core::admin::admin_roles,
            core::admin::admin_role_set,
            core::admin::admin_join,
            core::admin::admin_news_save,
            core::admin::admin_news_delete,
            // Обращения в поддержку (тикеты + ответы администрации)
            core::feedback::collect_feedback_log,
            core::feedback::save_feedback_log,
            core::feedback::feedback_send,
            core::feedback::feedback_mine,
            // Уведомления Windows
            core::notify::notify,
            // Обновления лаунчера
            updater::updater::check_update,
            updater::updater::check_update_prefer_server,
            updater::updater::download_update,
            updater::updater::download_update_verified,
            updater::updater::install_update,
            updater::updater::cleanup_updates,
            updater::updater::relaunch_app,
            updater::updater::open_updates_dir
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
