import { invoke } from "@tauri-apps/api/core";
import type {
  CadaModel,
  ControlState,
  DiagnosticsSnapshot,
  ProtocolConfig,
  TransportMode,
} from "../types/zephyr";

export const zephyrApi = {
  listModels: () => invoke<CadaModel[]>("list_models"),
  getProtocolConfig: () => invoke<ProtocolConfig>("get_protocol_config"),
  updateProtocolConfig: (config: ProtocolConfig) =>
    invoke<ProtocolConfig>("update_protocol_config", { config }),
  selectModel: (modelCode: string) =>
    invoke<ProtocolConfig>("select_model", { modelCode }),
  setTransportMode: (mode: TransportMode) =>
    invoke<DiagnosticsSnapshot>("set_transport_mode", { mode }),
  startTx: () => invoke<DiagnosticsSnapshot>("start_tx"),
  stopTx: () => invoke<DiagnosticsSnapshot>("stop_tx"),
  setControlState: (control: ControlState) =>
    invoke<DiagnosticsSnapshot>("set_control_state", { control }),
  pushControlFast: (control: ControlState) =>
    invoke<[number, string] | null>("push_control_fast", { control }),
  triggerNeutralBurst: () => invoke<DiagnosticsSnapshot>("trigger_neutral_burst"),
  setEstop: (active: boolean) => invoke<DiagnosticsSnapshot>("set_estop", { active }),
  startScan: () => invoke<DiagnosticsSnapshot>("start_scan"),
  stopScan: () => invoke<DiagnosticsSnapshot>("stop_scan"),
  ingestBeacon: (
    companyId: number,
    rawHex: string,
    name: string,
    address: string,
    rssi: number
  ) =>
    invoke<DiagnosticsSnapshot>("ingest_beacon", {
      companyId,
      rawHex,
      name,
      address,
      rssi,
    }),
  unpairVehicle: () => invoke<DiagnosticsSnapshot>("unpair_vehicle"),
  connectDevice: (address: string) =>
    invoke<DiagnosticsSnapshot>("connect_device", { address }),
  clearRadioErrors: () => invoke<DiagnosticsSnapshot>("clear_radio_errors"),
  getDiagnostics: () => invoke<DiagnosticsSnapshot>("get_diagnostics"),
};
