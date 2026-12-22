mod commands;

use std::sync::Arc;
use zephyr_engine::ZephyrEngine;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let engine = Arc::new(ZephyrEngine::default());
    let state = commands::AppState { engine };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::list_models,
            commands::get_protocol_config,
            commands::update_protocol_config,
            commands::select_model,
            commands::set_transport_mode,
            commands::start_tx,
            commands::stop_tx,
            commands::set_control_state,
            commands::push_control_fast,
            commands::trigger_neutral_burst,
            commands::set_estop,
            commands::start_scan,
            commands::stop_scan,
            commands::ingest_beacon,
            commands::unpair_vehicle,
            commands::connect_device,
            commands::clear_radio_errors,
            commands::get_diagnostics,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Zephyr");
}
