pub mod commands;
pub mod compiler;
pub mod diagnostics;
pub mod horsie;
pub mod source;
pub mod steam;
pub mod vpk_fs;

use commands::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if let Ok(res_dir) = app.path().resource_dir() {
                crate::compiler::tools::set_resource_dir(res_dir);
            }
            Ok(())
        })
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::detect_tf2,
            commands::mount_tf2,
            commands::get_catalog,
            commands::load_viewmodel_rig_cmd,
            commands::load_sequence_keyframes_cmd,
            commands::load_viewmodel_mesh,
            commands::list_vpk_weapons,
            commands::detect_tf2_graphics_cmd,
            commands::list_installed_huds_cmd,
            commands::load_hud_preview_cmd,
            commands::load_class_emblems_cmd,
            commands::load_map_environment_cmd,
            commands::parse_horsie_file,
            commands::export_horsie_file,
            commands::read_text_file,
            commands::write_text_file,
            commands::inspect_compiler_env,
            commands::inspect_anim_vpk,
            commands::update_autoexec_preload,
            commands::remove_autoexec_preload,
            commands::start_vpk_build,
            commands::get_vpk_build_status,
            commands::cancel_vpk_build,
            commands::clear_decompile_cache_cmd,
            commands::export_compatibility_report_cmd,
            commands::load_workspace_state,
            commands::save_workspace_state,
            commands::reveal_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TF2 Viewmodel Studio");
}
