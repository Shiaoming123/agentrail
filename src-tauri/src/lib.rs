mod domain;
mod local_api;
mod storage;
mod system_shell;

use local_api::{get_local_api_status, setup_local_api};
use storage::{
    create_manual_followup, get_ingestion_health, import_ingestion_drops, list_followups,
    open_followup_artifact, open_followup_url, set_followup_status, setup_storage,
    toggle_checklist_item,
};
use system_shell::{
    get_shell_status, hide_card_window, set_shell_privacy_mode, setup_system_shell,
    show_card_window, toggle_card_window, toggle_ingestion_paused,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(system_shell::window_state_plugin())
        .plugin(system_shell::global_shortcut_plugin())
        .setup(|app| {
            setup_storage(app)?;
            setup_system_shell(app)?;
            setup_local_api(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_followups,
            create_manual_followup,
            get_ingestion_health,
            import_ingestion_drops,
            open_followup_artifact,
            open_followup_url,
            toggle_checklist_item,
            set_followup_status,
            show_card_window,
            hide_card_window,
            toggle_card_window,
            set_shell_privacy_mode,
            toggle_ingestion_paused,
            get_shell_status,
            get_local_api_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
