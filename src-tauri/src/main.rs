#![windows_subsystem = "windows"]

mod commands;

use commands::AppState;
use tauri::Manager;

fn main() {
    let state = match AppState::new() {
        Ok(state) => state,
        Err(error) => {
            eprintln!("KINDRED não iniciou: {error}");
            std::process::exit(1);
        }
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::vault_status,
            commands::create_vault,
            commands::unlock_vault,
            commands::lock_vault,
            commands::check_auto_lock,
            commands::touch_vault,
            commands::list_accounts,
            commands::account_detail,
            commands::add_account,
            commands::update_account,
            commands::remove_account,
            commands::set_account_password,
            commands::change_master_password_ui,
            commands::remove_master_password,
            commands::forget_remembered_password,
            commands::copy_password,
            commands::copy_username,
            commands::sync_account,
            commands::login_account,
            commands::logout_riot,
            commands::launch_riot,
            commands::launch_league,
            commands::get_settings,
            commands::save_settings,
            commands::export_accounts,
            commands::import_accounts,
            commands::pick_path,
            commands::probe_lcu,
            commands::live_overview,
            commands::live_champions,
            commands::live_matches,
            commands::live_accept_ready,
            commands::live_set_status,
            commands::live_set_icon,
            commands::live_profile_visual,
            commands::live_profile_icons,
            commands::live_champion_visuals,
            commands::live_champion_skins,
            commands::live_set_background,
            commands::live_asset_data,
            commands::live_profile_banners,
            commands::live_set_regalia_banner,
            commands::live_champ_select_state,
            commands::live_champ_select_action,
            commands::live_dodge_champ_select,
            commands::live_restart_client_ux,
            commands::live_set_presence,
            commands::live_friends,
            commands::live_remove_friend,
            commands::live_remove_friends,
            commands::live_remove_all_friends,
            commands::live_challenge_tokens,
            commands::live_challenge_titles,
            commands::live_set_challenge_tokens,
            commands::live_set_challenge_title,
            commands::live_set_challenge_level,
            commands::check_update,
            commands::open_external,
            commands::open_data_folder,
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                let state = window.state::<AppState>();
                if let Ok(mut inner) = state.inner.lock() {
                    inner.shutdown();
                };
            }
        })
        .run(tauri::generate_context!())
        .expect("falha ao iniciar KINDRED");
}
