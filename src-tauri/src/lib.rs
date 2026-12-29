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
            // Sync, новости, промо, косметика, Telegram
            core::sync::sync_profile,
            core::news::get_news,
            core::promo::redeem_promo,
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
            // Соцсеть: профиль, presence, друзья, клан, чат, комнаты
            core::social::social_me,
            core::social::social_presence,
            core::social::profile_get,
            core::social::profile_save,
            core::social::avatar_upload,
            core::social::avatar_delete,
            core::social::avatar_url,
            core::social::pack_icon_url,
            core::social::friends_list,
            core::social::friend_request,
            core::social::friend_accept,
            core::social::friend_decline,
            core::social::friend_remove,
            core::social::friend_block,
            core::social::friend_unblock,
            core::social::clan_get,
            core::social::clan_action,
            core::social::clan_create,
            core::social::chat_get,
            core::social::chat_send,
            core::social::chat_delete,
            core::social::rooms_list,
            core::social::room_create,
            core::social::room_invite,
            core::social::room_alive,
            core::social::coins_get,
            core::social::coins_daily,
            core::social::shop_get,
            core::social::shop_buy,
            core::social::shop_shield,
            core::social::cases_list,
            core::social::cases_buy,
            core::social::cases_open,
            core::social::game_token,
            core::social::yggdrasil_meta,
            core::social::skin_mine,
            core::social::skin_library,
            core::social::skin_wear,
            core::social::skin_remove,
            core::social::backend_base_url,
            // Ивенты
            core::events::events_list,
            core::events::event_join,
            core::events::event_leave,
            core::events::event_works,
            core::events::event_work,
            core::events::event_photo,
            core::events::event_photo_delete,
            core::events::event_vote,
            core::events::event_seen,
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
            // Обратная связь
            core::feedback::collect_feedback_log,
            core::feedback::save_feedback_log,
            core::feedback::feedback_send,
            core::feedback::feedback_mine,
            core::feedback::feedback_seen,
            core::feedback::feedback_inbox,
            core::feedback::feedback_new,
            core::feedback::feedback_mark,
            core::feedback::feedback_reply,
            core::feedback::feedback_reply_ai,
            core::feedback::feedback_delete,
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
