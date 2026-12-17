//! FurrVI launcher backend.

pub mod advanced;
pub mod astra;
pub mod autostart;
pub mod chatbridge;
pub mod commands;
pub mod config;
pub mod custom;
pub mod darner;
pub mod dlss_unlock;
pub mod hardware;
pub mod kelvarok;
pub mod keybinds;
pub mod launcher;
pub mod launches;
pub mod lossless;
pub mod market;
pub mod monitoring;
pub mod multiplayer;
pub mod nip;
pub mod nvidia_drs;
pub mod optiscaler;
pub mod paths;
pub mod platform;
pub mod presence;
pub mod processes;
pub mod report;
pub mod saves;
pub mod selfupdate;
pub mod session;
pub mod email_check;
pub mod fps_overlay;
pub mod news;
pub mod shaders;
pub mod tierbuild;
pub mod trainer;
pub mod vodka;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // A preview/dev run keeps its settings to itself (FURRVI_CONFIG_DIR); a normal start uses the app's own
            // folder, which is what every update keeps - so the account session beside it survives updates.
            let dir = match std::env::var_os("FURRVI_CONFIG_DIR") {
                Some(custom) => std::path::PathBuf::from(custom),
                None => app.path().app_config_dir()?,
            };
            if let Ok(res) = app.path().resource_dir() {
                tierbuild::set_resource_dir(res);
            }
            market::set_config_dir(dir.clone());
            app.manage(commands::AppState::new(dir));
            // MID/HIGH keyboard binds: the translator runs for the launcher's whole life and only acts
            // while a MID or HIGH window is in front
            keybinds::update(&app.state::<commands::AppState>().cfg.lock().unwrap().keybinds);
            keybinds::spawn();
            // Discord Rich Presence for as long as the launcher is open (Settings → General switches it off)
            let presence_handle = app.handle().clone();
            presence::spawn(move || {
                let state = presence_handle.state::<commands::AppState>();
                let off = state.cfg.lock().unwrap().app.discord_presence_off;
                (off, if off { vec![] } else { processes::list_game_processes() })
            });
            // Kick / Rumble chat for the chaos mod, only while a game runs.
            let handle = app.handle().clone();
            let bridge = app.state::<commands::AppState>().chat.clone();
            chatbridge::spawn_supervisor(bridge, move || {
                let state = handle.state::<commands::AppState>();
                let mut prefs = state.cfg.lock().unwrap().chat_bridge.clone();
                // Kick refuses the anonymous chat key now, so a Kick channel saved earlier isn't read
                prefs.kick_channel.clear();
                // Rumble switched off in the launcher: not read
                if !prefs.rumble_on {
                    prefs.rumble.clear();
                }
                prefs.enabled = true;
                let package_dir = state.layout().package_dir;
                chatbridge::Tick { prefs, game_running: !processes::list_game_processes().is_empty(), package_dir }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            session::session_get,
            session::session_set,
            session::session_clear,
            email_check::email_domain_check,
            news::news_feed,
            market::market_install,
            market::market_job,
            market::market_installed,
            market::market_detect,
            market::market_remove,
            market::market_set_enabled,
            market::market_mods,
            market::market_mod_set,
            market::market_import,
            market::market_local_enable,
            market::market_local_remove,
            commands::restart_launcher,
            commands::custom_theme_save,
            commands::custom_theme_read,
            commands::custom_theme_delete,
            commands::read_image_bytes,
            astra::astra_get,
            astra::astra_save,
            astra::astra_untested_get,
            astra::astra_untested_set,
            astra::astra_launch,
            astra::astra_install,
            astra::astra_install_fsr,
            astra::astra_install_fg_files,
            astra::astra_install_optiscaler,
            astra::astra_install_dlss5,
            astra::astra_download_dlss5,
            astra::astra_latest,
            darner::darner_get,
            darner::darner_save,
            darner::darner_launch,
            darner::darner_install,
            darner::darner_max_latest,
            vodka::vodka_get,
            vodka::vodka_save,
            vodka::vodka_launch,
            vodka::vodka_install,
            vodka::vodka_latest,
            vodka::vodka_untested_get,
            vodka::vodka_untested_set,
            kelvarok::kelvarok_get,
            kelvarok::kelvarok_save,
            kelvarok::kelvarok_launch,
            kelvarok::kelvarok_install,
            kelvarok::kelvarok_latest,
            multiplayer::mp_status,
            multiplayer::mp_start,
            multiplayer::mp_stop,
            multiplayer::mp_open_logs,
            multiplayer::mp_autoconnect,
            multiplayer::mp_install,
            multiplayer::mp_reach,
            multiplayer::mp_tailscale,
            multiplayer::mp_tailscale_connect,
            multiplayer::mp_tailscale_open,
            multiplayer::mp_firewall,
            multiplayer::mp_set_server,
            multiplayer::mp_ping,
            multiplayer::mp_browse,
            multiplayer::mp_query,
            multiplayer::mp_profile_get,
            multiplayer::mp_profile_set,
            multiplayer::mp_characters,
            multiplayer::mp_portrait,
            multiplayer::mp_host_get,
            multiplayer::mp_host_set,
            commands::bootstrap,
            commands::chat_bridge_status,
            commands::runs_list,
            commands::run_report,
            commands::save_report_html,
            commands::get_layout,
            commands::detect_hardware,
            commands::validate_install,
            commands::auto_detect_install,
            commands::check_dependencies,
            commands::save_config,
            commands::launch_plan,
            commands::launch_game,
            commands::tier_builds,
            commands::tier_build_check,
            commands::tier_build_install,
            commands::tier_builds_auto,
            commands::tier_build_delete,
            commands::tier_build_locate,
            commands::preset_read,
            commands::launcher_update_check,
            commands::launcher_update_install,
            commands::preset_write,
            commands::launch_status,
            commands::close_game,
            commands::restart_game,
            commands::trainer_status,
            commands::trainer_set_key,
            commands::trainer_sync,
            commands::monitor_poll,
            commands::current_log_path,
            commands::open_path,
            commands::open_external_url,
            commands::nvidia_profile_inspector_path,
            commands::set_nvidia_profile_inspector_path,
            commands::open_nvidia_profile_inspector,
            commands::nvidia_smooth_motion_status,
            commands::nvpi_apply_preset,
            commands::nvpi_preview_import,
            commands::nvpi_import_profile,
            commands::is_elevated,
            commands::twitch_channel_get,
            commands::twitch_channel_set,
            commands::vote_delay_get,
            commands::vote_delay_set,
            commands::logs_folder,
            commands::get_autostart,
            commands::saves_list,
            commands::saves_import,
            commands::saves_backups,
            commands::saves_backup,
            commands::saves_copy_slot,
            commands::saves_remove_slot,
            commands::saves_restore,
            commands::saves_inspect,
            commands::saves_editor_open,
            commands::saves_editor_section,
            commands::saves_editor_apply,
            commands::saves_editor_stats,
            commands::saves_editor_places,
            commands::saves_garage_catalog,
            commands::custom_list,
            commands::custom_add,
            commands::custom_settings,
            commands::custom_save_settings,
            commands::custom_rebuild,
            commands::custom_tools,
            commands::custom_ready,
            commands::shader_targets,
            commands::shader_jobs,
            commands::smooth_motion_set_up_direct,
            commands::config_get,
            commands::shader_start,
            commands::shader_stop,
            commands::custom_remove,
            commands::custom_rename,
            commands::custom_launch,
            commands::custom_stall_status,
            commands::lossless_status,
            commands::lossless_validate,
            commands::lossless_write_profiles,
            commands::lossless_start,
            commands::dlss_unlock_status,
            commands::dlss_unlock_install,
            commands::dlss_unlock_remove,
            commands::set_autostart,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FurrVI");
}
