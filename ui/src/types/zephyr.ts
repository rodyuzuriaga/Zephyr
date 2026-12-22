export type SpeedTier = "low" | "medium" | "high";
export type ReceiverChipset = "auto_universal" | "hs16" | "pan_chip" | "gatt_hub";
export type ChecksumMode = "xor" | "sum8" | "crc16_ccitt";
export type TransportMode = "ble_advertise" | "ble_gatt" | "loopback_sim";

export interface CadaModel {
  code: string;
  name: string;
  series: string;
  default_chipset: ReceiverChipset;
  supports_lights: boolean;
  channels: number;
}

export interface ControlState {
  throttle: number;
  steering: number;
  speed_tier: SpeedTier;
  lights: boolean;
  estop: boolean;
}

export interface GattProfile {
  service_uuid: string;
  write_char_uuid: string;
  notify_char_uuid: string;
  write_without_response: boolean;
}

export interface ProtocolConfig {
  model_code: string;
  chipset: ReceiverChipset;
  company_id: number;
  frame_header: [number, number, number, number];
  payload_length: number;
  checksum_mode: ChecksumMode;
  enable_rf_whitening: boolean;
  keepalive_interval_ms: number;
  neutral_burst_frames: number;
  gatt: GattProfile;
  custom_hex_override: string | null;
}

export interface RadioHardwareStatus {
  platform: string;
  bluetooth_enabled: boolean;
  location_enabled: boolean;
  permissions_granted: boolean;
  missing_permissions: string[];
  advertise_supported: boolean;
  gatt_supported: boolean;
}

export interface ScannedBeacon {
  address: string;
  name: string;
  rssi: number;
  chipset: ReceiverChipset;
  company_id: number;
  raw_hex: string;
  last_seen_ms: number;
}

export interface RadioErrorEntry {
  timestamp_ms: number;
  source: string;
  code: number;
  message: string;
}

export interface DiagnosticsSnapshot {
  tx_active: boolean;
  scanning: boolean;
  transport_mode: TransportMode;
  transport_label: string;
  target_interval_ms: number;
  effective_interval_ms: number;
  tx_frames_total: number;
  neutral_bursts_sent: number;
  last_frame_hex: string;
  last_company_id: number;
  last_sequence: number;
  estop_active: boolean;
  paired: boolean;
  connected_device: string | null;
  hardware: RadioHardwareStatus;
  beacons: ScannedBeacon[];
  errors: RadioErrorEntry[];
}
