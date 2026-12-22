use serde::{Deserialize, Serialize};
use zephyr_protocol::ReceiverChipset;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportMode {
    BleAdvertise,
    BleGatt,
    LoopbackSim,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadioHardwareStatus {
    pub platform: String,
    pub bluetooth_enabled: bool,
    pub location_enabled: bool,
    pub permissions_granted: bool,
    pub missing_permissions: Vec<String>,
    pub advertise_supported: bool,
    pub gatt_supported: bool,
}

impl Default for RadioHardwareStatus {
    fn default() -> Self {
        #[cfg(target_os = "android")]
        let platform = "android".to_string();
        #[cfg(target_os = "windows")]
        let platform = "windows".to_string();
        #[cfg(target_os = "macos")]
        let platform = "macos".to_string();
        #[cfg(target_os = "linux")]
        let platform = "linux".to_string();

        Self {
            platform,
            bluetooth_enabled: true,
            location_enabled: true,
            permissions_granted: true,
            missing_permissions: Vec::new(),
            advertise_supported: true,
            gatt_supported: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannedBeacon {
    pub address: String,
    pub name: String,
    pub rssi: i16,
    pub chipset: ReceiverChipset,
    pub company_id: u16,
    pub raw_hex: String,
    pub last_seen_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadioErrorEntry {
    pub timestamp_ms: i64,
    pub source: String,
    pub code: i32,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsSnapshot {
    pub tx_active: bool,
    pub scanning: bool,
    pub transport_mode: TransportMode,
    pub transport_label: String,
    pub target_interval_ms: u64,
    pub effective_interval_ms: f64,
    pub tx_frames_total: u64,
    pub neutral_bursts_sent: u64,
    pub last_frame_hex: String,
    pub last_company_id: u16,
    pub last_sequence: u8,
    pub estop_active: bool,
    pub paired: bool,
    pub connected_device: Option<String>,
    pub hardware: RadioHardwareStatus,
    pub beacons: Vec<ScannedBeacon>,
    pub errors: Vec<RadioErrorEntry>,
}
