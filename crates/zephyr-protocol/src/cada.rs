use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::frame::{ControlState, EncodedFrame, format_hex, parse_hex_bytes};
use crate::models::ReceiverChipset;

/// Manufacturer ID used by CaDA SMART / RaceCar app -> car advertising (`i1.a.b`, `i1.f.e`).
pub const CADA_ADV_COMPANY_ID: u16 = 0xC200;

/// Scan signature for CaDA Rev2 (HuiSheng `HSZ_HS`) receivers (`MainActivity$e.c`).
pub const HS_SCAN_COMPANY_ID: u16 = 0x11AA;
pub const HS_DEVICE_NAME_TOKEN: &str = "HSZ_HS";

/// Scan signature for CaDA Rev1 (PanChip) receivers (`MainActivity$e.c`).
pub const PANCHIP_SCAN_COMPANY_ID: u16 = 0xFFF0;

/// XN297L radio constants for CaDA RaceCar Rev1 (BLE channel 38, 2426 MHz).
pub const CADA_RF_SEED: [u8; 3] = [0x43, 0x41, 0x52]; // "CAR"
pub const XN297_PREAMBLE: [u8; 3] = [0x71, 0x0F, 0x55];
pub const XN297_SCRAMBLER_CTX: u8 = 0x3F;
pub const BLE_CHANNEL_38_CTX: u8 = 0x26;
pub const ANDROID_BLE_HEADER_OFFSET: usize = 15;

/// CaDA Rev2 constant footer bytes [12..15].
pub const REV2_FOOTER: [u8; 3] = [0xCC, 0xB8, 0x92];

/// 64-entry substitution table (`CaDAProtocol.SwitchSheet`) for Rev1 channel block encryption.
const SWITCH_SHEET: [u8; 64] = [
    0xF4, 0xA8, 0xA0, 0x8C, 0x28, 0xEC, 0x44, 0x00, 0x6C, 0x48, 0x24, 0x98, 0xD4, 0x9C, 0x0C, 0xAC,
    0xA4, 0xBC, 0xCC, 0x80, 0x38, 0xE8, 0x5C, 0x1C, 0x94, 0xB0, 0xC8, 0x54, 0x34, 0x08, 0x74, 0xF0,
    0xDC, 0x14, 0xC4, 0xC0, 0x50, 0x18, 0x64, 0x7C, 0x70, 0x78, 0x88, 0x90, 0x58, 0x2C, 0xF8, 0x84,
    0x30, 0x68, 0x60, 0x04, 0x40, 0x4C, 0xE0, 0xB8, 0xD8, 0xFC, 0x20, 0x10, 0xE4, 0x3C, 0xD0, 0xB4,
];

/// Default GATT fallback profile (unused by CaDA RaceCar Rev1/Rev2 advertising).
pub const DEFAULT_GATT_SERVICE_UUID: &str = "0000ffe0-0000-1000-8000-00805f9b34fb";
pub const DEFAULT_GATT_WRITE_UUID: &str = "0000ffe1-0000-1000-8000-00805f9b34fb";
pub const DEFAULT_GATT_NOTIFY_UUID: &str = "0000ffe2-0000-1000-8000-00805f9b34fb";

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("Invalid hex override: {0}")]
    InvalidHex(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChecksumMode {
    Xor,
    Sum8,
    Crc16Ccitt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GattProfile {
    pub service_uuid: String,
    pub write_char_uuid: String,
    pub notify_char_uuid: String,
    pub write_without_response: bool,
}

impl Default for GattProfile {
    fn default() -> Self {
        Self {
            service_uuid: DEFAULT_GATT_SERVICE_UUID.to_string(),
            write_char_uuid: DEFAULT_GATT_WRITE_UUID.to_string(),
            notify_char_uuid: DEFAULT_GATT_NOTIFY_UUID.to_string(),
            write_without_response: true,
        }
    }
}

/// Paired vehicle identity extracted automatically from a CaDA Rev1 (`0xFFF0`) or Rev2 (`0x11AA`) beacon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "revision", rename_all = "snake_case")]
pub enum PairedVehicle {
    Rev1 {
        device_address: [u8; 3],
        app_id: [u8; 3],
    },
    Rev2 {
        product_id: u8,
        device_id: [u8; 2],
        app_id: [u8; 2],
        default_sequence: u8,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtocolConfig {
    pub model_code: String,
    pub chipset: ReceiverChipset,
    pub company_id: u16,
    pub frame_header: [u8; 4],
    pub payload_length: usize,
    pub checksum_mode: ChecksumMode,
    pub enable_rf_whitening: bool,
    pub keepalive_interval_ms: u64,
    pub neutral_burst_frames: u8,
    pub gatt: GattProfile,
    pub custom_hex_override: Option<String>,
}

impl Default for ProtocolConfig {
    fn default() -> Self {
        Self {
            model_code: "UNIVERSAL".to_string(),
            chipset: ReceiverChipset::AutoUniversal,
            company_id: CADA_ADV_COMPANY_ID,
            frame_header: [0x75, 0x13, 0x00, 0x00],
            payload_length: 24,
            checksum_mode: ChecksumMode::Crc16Ccitt,
            enable_rf_whitening: true,
            keepalive_interval_ms: 40,
            neutral_burst_frames: 5,
            gatt: GattProfile::default(),
            custom_hex_override: None,
        }
    }
}

/// Convert normalized `-1.0..=1.0` axis to CaDA byte (`0x00..=0xFF`, center `0x80`).
#[inline]
pub fn cada_throttle_byte(throttle: f32) -> u8 {
    let t = throttle.clamp(-1.0, 1.0);
    (128.0 - t * 128.0).clamp(0.0, 255.0) as u8
}

#[inline]
pub fn cada_steering_byte(steering: f32) -> u8 {
    let s = steering.clamp(-1.0, 1.0);
    (128.0 + s * 128.0).clamp(0.0, 255.0) as u8
}

/// Parse a scanned BLE manufacturer advertisement into a paired CaDA Rev1 or Rev2 vehicle.
/// Accepts payloads both with and without the leading 2-byte little-endian company ID.
pub fn parse_cada_beacon(
    company_id: u16,
    raw_data: &[u8],
    app_id: [u8; 3],
) -> Option<PairedVehicle> {
    match company_id {
        PANCHIP_SCAN_COMPANY_ID => {
            // Strip optional leading little-endian company ID `F0 FF`
            let p = if raw_data.len() >= 10 && raw_data[0] == 0xF0 && raw_data[1] == 0xFF {
                &raw_data[2..]
            } else {
                raw_data
            };
            if p.len() < 8 {
                return None;
            }
            if p[0] != 0x75 || (p[1] & 0x40) == 0 {
                return None;
            }
            let device_address = [p[2], p[3], p[4]];
            let echoed_app = [p[5], p[6], p[7]];
            if echoed_app != app_id {
                return None;
            }
            Some(PairedVehicle::Rev1 {
                device_address,
                app_id,
            })
        }
        HS_SCAN_COMPANY_ID => {
            // Strip optional leading little-endian company ID `AA 11`
            let p = if raw_data.len() >= 16 && raw_data[0] == 0xAA && raw_data[1] == 0x11 {
                &raw_data[2..]
            } else {
                raw_data
            };
            if p.len() < 10 {
                return None;
            }
            let product_id = p[0];
            let beacon_app = [p[1], p[2]];
            let device_id = [p[3], p[4]];
            let flag = p[5];
            let default_sequence = p[9];
            let our_app2 = [app_id[0], app_id[1]];

            let is_unpaired = beacon_app == [0x00, 0x00] || flag == 0x85;
            let is_ours = beacon_app == our_app2;
            if !is_unpaired && !is_ours {
                return None;
            }
            Some(PairedVehicle::Rev2 {
                product_id,
                device_id,
                app_id: our_app2,
                default_sequence,
            })
        }
        _ => None,
    }
}

/// Build the 16-byte raw CaDA Rev1 scan/pairing request telegram (before XN297L encoding).
pub fn build_rev1_scan_telegram(app_id: [u8; 3]) -> [u8; 16] {
    [
        0x75, 0x10, 0x00, 0x00, 0x00, app_id[0], app_id[1], app_id[2], 0x00, 0x00, 0x80, 0x80,
        0x00, 0x00, 0x00, 0x00,
    ]
}

/// Encode the Rev1 scan/pairing request into a 24-byte Android BLE manufacturer payload (`0xC200`).
pub fn encode_rev1_scan_frame(app_id: [u8; 3], sequence: u8) -> EncodedFrame {
    let raw = build_rev1_scan_telegram(app_id);
    let rf = get_rf_payload_android(&raw);
    let bytes = rf.to_vec();
    let hex = format_hex(&bytes);
    EncodedFrame {
        company_id: CADA_ADV_COMPANY_ID,
        bytes,
        hex,
        sequence,
        is_neutral: true,
    }
}

/// Smart ESC anti-brownout power budgeting: when steering is at full lock (>0.85)
/// AND throttle is near max (>0.85), gently cap combined throttle to 0.85 so 3xAA
/// batteries do not sag below the car MCU's brown-out reset threshold.
#[inline]
fn budget_combined_throttle(eff_throttle: f32, eff_steering: f32) -> f32 {
    if eff_steering.abs() > 0.85 && eff_throttle.abs() > 0.85 {
        eff_throttle.signum() * 0.85
    } else {
        eff_throttle
    }
}

/// Build the 16-byte CaDA Rev1 control telegram (encrypted channel block, before XN297L encoding).
pub fn build_rev1_control_telegram(
    device_address: [u8; 3],
    app_id: [u8; 3],
    state: ControlState,
    rnd: u16,
) -> [u8; 16] {
    let clean = state.sanitized();
    let eff_steering = clean.steering;
    let eff_throttle = budget_combined_throttle(clean.throttle * clean.speed_tier.scale(), eff_steering);
    let lights_byte = if clean.lights { 0x03 } else { 0x00 };

    let mut block = [
        (rnd & 0xFF) as u8,
        (rnd >> 8) as u8,
        cada_throttle_byte(eff_throttle),
        cada_steering_byte(eff_steering),
        lights_byte,
        0x00,
        0x00,
        0x00,
    ];
    cada_encrypt(&mut block);

    [
        0x75,
        0x13,
        device_address[0],
        device_address[1],
        device_address[2],
        app_id[0],
        app_id[1],
        app_id[2],
        block[0],
        block[1],
        block[2],
        block[3],
        block[4],
        block[5],
        block[6],
        block[7],
    ]
}

/// Encode a Rev1 control command into a 24-byte Android BLE manufacturer payload (`0xC200`).
pub fn encode_rev1_control_frame(
    device_address: [u8; 3],
    app_id: [u8; 3],
    state: ControlState,
    rnd: u16,
    sequence: u8,
) -> EncodedFrame {
    let raw = build_rev1_control_telegram(device_address, app_id, state, rnd);
    let rf = get_rf_payload_android(&raw);
    let bytes = rf.to_vec();
    let hex = format_hex(&bytes);
    EncodedFrame {
        company_id: CADA_ADV_COMPANY_ID,
        bytes,
        hex,
        sequence,
        is_neutral: state.is_neutral(),
    }
}

/// Encode a Rev2 connect (`0xAA`) or command (`0xBB`) 16-byte plain BLE manufacturer payload (`0xC200`).
pub fn encode_rev2_frame(
    product_id: u8,
    device_id: [u8; 2],
    app_id: [u8; 2],
    default_sequence: u8,
    seq_counter: &mut u8,
    state: ControlState,
    connect: bool,
) -> EncodedFrame {
    let clean = state.sanitized();
    let eff_steering = clean.steering;
    let eff_throttle = budget_combined_throttle(clean.throttle * clean.speed_tier.scale(), eff_steering);
    let t = cada_throttle_byte(eff_throttle);
    let s = cada_steering_byte(eff_steering);
    let lights_byte = if clean.lights { 0x03 } else { 0x00 };

    let header: u8 = if connect { 0xAA } else { 0xBB };
    let used_seq = if connect || (t == 0x80 && s == 0x80) {
        default_sequence
    } else {
        *seq_counter = seq_counter.wrapping_add(1);
        *seq_counter
    };

    let mut d = [
        header,
        0x11,
        product_id,
        device_id[0],
        device_id[1],
        app_id[0],
        app_id[1],
        t,
        s,
        lights_byte,
        0x00,
        used_seq,
        REV2_FOOTER[0],
        REV2_FOOTER[1],
        REV2_FOOTER[2],
        header & 0xF0,
    ];
    let csum = d.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
    d[10] = csum;
    d[7] ^= csum;
    d[8] ^= csum;

    let bytes = d.to_vec();
    let hex = format_hex(&bytes);
    EncodedFrame {
        company_id: CADA_ADV_COMPANY_ID,
        bytes,
        hex,
        sequence: used_seq,
        is_neutral: connect || (t == 0x80 && s == 0x80),
    }
}

/// Encode a control frame when paired, or emit a Rev1 discovery/scan telegram while unpaired.
pub fn encode_control_frame(
    state: ControlState,
    cfg: &ProtocolConfig,
    sequence: u8,
) -> Result<EncodedFrame, ProtocolError> {
    let clean = state.sanitized();
    if let Some(ref raw_hex) = cfg.custom_hex_override {
        let trimmed = raw_hex.trim();
        if !trimmed.is_empty() {
            let bytes = parse_hex_bytes(trimmed).map_err(ProtocolError::InvalidHex)?;
            let hex = format_hex(&bytes);
            return Ok(EncodedFrame {
                company_id: cfg.company_id,
                bytes,
                hex,
                sequence,
                is_neutral: clean.is_neutral(),
            });
        }
    }

    // Default unpaired fallback: emit Rev1 scan telegram with deterministic session AppId
    Ok(encode_rev1_scan_frame([0x61, 0x62, 0x63], sequence))
}

#[inline]
fn swap_nibble(d: &mut [u8; 8], a: usize, a_hi: bool, b: usize, b_hi: bool) {
    let na = if a_hi { d[a] >> 4 } else { d[a] & 0x0F };
    let nb = if b_hi { d[b] >> 4 } else { d[b] & 0x0F };
    d[a] = if a_hi {
        (nb << 4) | (d[a] & 0x0F)
    } else {
        (d[a] & 0xF0) | nb
    };
    d[b] = if b_hi {
        (na << 4) | (d[b] & 0x0F)
    } else {
        (d[b] & 0xF0) | na
    };
}

/// Exact CaDA Rev1 channel block encryption (`CaDAProtocol.Encrypt`).
pub fn cada_encrypt(d: &mut [u8; 8]) {
    let k = d[0];
    if (k & 0x01) != 0 {
        swap_nibble(d, 2, false, 6, false);
    }
    if (k & 0x02) != 0 {
        swap_nibble(d, 2, true, 5, false);
    }
    if (k & 0x04) != 0 {
        swap_nibble(d, 3, false, 4, true);
    }
    if (k & 0x08) != 0 {
        swap_nibble(d, 3, true, 4, false);
    }
    if (k & 0x10) != 0 {
        swap_nibble(d, 5, true, 7, true);
    }
    if (k & 0x20) != 0 {
        swap_nibble(d, 6, true, 7, false);
    }
    if (k & 0x40) != 0 {
        swap_nibble(d, 2, false, 3, true);
    }
    if (k & 0x80) != 0 {
        swap_nibble(d, 2, true, 3, false);
    }
    let mask = d[1] ^ 0x69;
    for byte in &mut d[2..8] {
        *byte ^= mask;
    }
    for byte in d.iter_mut() {
        *byte = SWITCH_SHEET[(*byte >> 2) as usize].wrapping_add(*byte & 0x03);
    }
}

/// XN297L CRC16-CCITT as used by CaDA Rev1 (`CryptTools.Crc16`).
pub fn crc16_xn297(seed: &[u8; 3], data: &[u8; 16]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &b in seed.iter().rev() {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if (crc & 0x8000) != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    for &x in data {
        let b = x.reverse_bits();
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if (crc & 0x8000) != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc.reverse_bits() ^ 0xFFFF
}

/// Standard CRC16-CCITT helper.
pub fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &byte in data {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Exact 7-bit BLE / XN297L whitening LFSR (`CryptTools.WhiteningEncode`).
pub fn ble_whiten_in_place(buf: &mut [u8], value: u8) {
    let mut ctx = [
        1u8,
        (value >> 5) & 1,
        (value >> 4) & 1,
        (value >> 3) & 1,
        (value >> 2) & 1,
        (value >> 1) & 1,
        value & 1,
    ];
    for byte in buf.iter_mut() {
        let mut out = 0u8;
        for bit in 0..8 {
            let v3 = ctx[3];
            let v6 = ctx[6];
            ctx[3] = ctx[2];
            ctx[2] = ctx[1];
            ctx[1] = ctx[0];
            ctx[0] = v6;
            ctx[6] = ctx[5];
            ctx[5] = ctx[4];
            ctx[4] = v3 ^ v6;
            let kbit = ctx[0];
            out |= (kbit ^ ((*byte >> bit) & 1)) << bit;
        }
        *byte = out;
    }
}

/// Convert a 16-byte raw CaDA Rev1 telegram into the exact 24-byte Android BLE advertising payload.
pub fn get_rf_payload_android(data: &[u8; 16]) -> [u8; 24] {
    let mut buf = [0u8; ANDROID_BLE_HEADER_OFFSET + 24];
    // Preamble + reversed RF address ("CAR"), bit-reversed for LSB-first BLE air order
    buf[ANDROID_BLE_HEADER_OFFSET] = XN297_PREAMBLE[0].reverse_bits();
    buf[ANDROID_BLE_HEADER_OFFSET + 1] = XN297_PREAMBLE[1].reverse_bits();
    buf[ANDROID_BLE_HEADER_OFFSET + 2] = XN297_PREAMBLE[2].reverse_bits();
    buf[ANDROID_BLE_HEADER_OFFSET + 3] = CADA_RF_SEED[2].reverse_bits();
    buf[ANDROID_BLE_HEADER_OFFSET + 4] = CADA_RF_SEED[1].reverse_bits();
    buf[ANDROID_BLE_HEADER_OFFSET + 5] = CADA_RF_SEED[0].reverse_bits();
    buf[ANDROID_BLE_HEADER_OFFSET + 6..ANDROID_BLE_HEADER_OFFSET + 22].copy_from_slice(data);
    let crc = crc16_xn297(&CADA_RF_SEED, data);
    buf[ANDROID_BLE_HEADER_OFFSET + 22] = (crc & 0xFF) as u8;
    buf[ANDROID_BLE_HEADER_OFFSET + 23] = (crc >> 8) as u8;

    // Scrambling 1: XN297L scrambler (0x3F) over address + telegram + CRC (skips 3-byte preamble)
    ble_whiten_in_place(
        &mut buf[ANDROID_BLE_HEADER_OFFSET + 3..],
        XN297_SCRAMBLER_CTX,
    );
    // Scrambling 2: pre-compensate BLE channel 38 whitening (0x26) over full PDU
    ble_whiten_in_place(&mut buf, BLE_CHANNEL_38_CTX);

    let mut out = [0u8; 24];
    out.copy_from_slice(&buf[ANDROID_BLE_HEADER_OFFSET..]);
    out
}
