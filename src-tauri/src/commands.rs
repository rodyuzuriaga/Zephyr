use std::sync::Arc;

use tauri::State;
use zephyr_engine::{DiagnosticsSnapshot, LoopbackTransport, TransportMode, ZephyrEngine};
use zephyr_protocol::{CADA_MODELS, CadaModel, ControlState, ProtocolConfig};

pub struct AppState {
    pub engine: Arc<ZephyrEngine>,
}

#[tauri::command]
pub fn list_models() -> Vec<CadaModel> {
    CADA_MODELS.to_vec()
}

#[tauri::command]
pub fn get_protocol_config(state: State<'_, AppState>) -> ProtocolConfig {
    state.engine.get_protocol()
}

#[tauri::command]
pub fn update_protocol_config(
    state: State<'_, AppState>,
    config: ProtocolConfig,
) -> Result<ProtocolConfig, String> {
    state.engine.update_protocol(config)
}

#[tauri::command]
pub fn select_model(
    state: State<'_, AppState>,
    model_code: String,
) -> Result<ProtocolConfig, String> {
    state.engine.set_model(&model_code)
}

#[tauri::command]
pub fn set_transport_mode(
    state: State<'_, AppState>,
    mode: TransportMode,
) -> Result<DiagnosticsSnapshot, String> {
    state
        .engine
        .set_transport(Arc::new(LoopbackTransport::new(mode)));
    Ok(state.engine.diagnostics())
}

#[tauri::command]
pub fn start_tx(state: State<'_, AppState>) -> Result<DiagnosticsSnapshot, String> {
    state.engine.start_tx()?;
    Ok(state.engine.diagnostics())
}

#[tauri::command]
pub fn stop_tx(state: State<'_, AppState>) -> DiagnosticsSnapshot {
    state.engine.stop_tx();
    state.engine.diagnostics()
}

#[tauri::command]
pub fn set_control_state(
    state: State<'_, AppState>,
    control: ControlState,
) -> DiagnosticsSnapshot {
    state.engine.set_control(control);
    state.engine.diagnostics()
}

#[tauri::command]
pub fn push_control_fast(
    state: State<'_, AppState>,
    control: ControlState,
) -> Option<(u16, String)> {
    state.engine.set_control_fast(control)
}

#[tauri::command]
pub fn trigger_neutral_burst(state: State<'_, AppState>) -> DiagnosticsSnapshot {
    state.engine.trigger_neutral_burst();
    state.engine.diagnostics()
}

#[tauri::command]
pub fn set_estop(state: State<'_, AppState>, active: bool) -> DiagnosticsSnapshot {
    state.engine.engage_estop(active);
    state.engine.diagnostics()
}

#[tauri::command]
pub fn start_scan(state: State<'_, AppState>) -> DiagnosticsSnapshot {
    state.engine.set_scanning(true);
    state.engine.diagnostics()
}

#[tauri::command]
pub fn stop_scan(state: State<'_, AppState>) -> DiagnosticsSnapshot {
    state.engine.set_scanning(false);
    state.engine.diagnostics()
}

#[tauri::command]
pub fn ingest_beacon(
    state: State<'_, AppState>,
    company_id: u16,
    raw_hex: String,
    name: String,
    address: String,
    rssi: i16,
) -> DiagnosticsSnapshot {
    state
        .engine
        .ingest_beacon(company_id, &raw_hex, name, address, rssi);
    state.engine.diagnostics()
}

#[tauri::command]
pub fn unpair_vehicle(state: State<'_, AppState>) -> DiagnosticsSnapshot {
    state.engine.unpair_vehicle();
    state.engine.diagnostics()
}

#[tauri::command]
pub fn connect_device(state: State<'_, AppState>, address: String) -> DiagnosticsSnapshot {
    state.engine.set_connected_device(Some(address));
    state.engine.diagnostics()
}

#[tauri::command]
pub fn clear_radio_errors(state: State<'_, AppState>) -> DiagnosticsSnapshot {
    state.engine.clear_errors();
    state.engine.diagnostics()
}

#[tauri::command]
pub fn get_diagnostics(state: State<'_, AppState>) -> DiagnosticsSnapshot {
    state.engine.diagnostics()
}
