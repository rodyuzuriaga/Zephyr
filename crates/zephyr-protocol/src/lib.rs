pub mod cada;
pub mod frame;
pub mod models;

pub use cada::{
    CADA_ADV_COMPANY_ID, ChecksumMode, DEFAULT_GATT_NOTIFY_UUID, DEFAULT_GATT_SERVICE_UUID,
    DEFAULT_GATT_WRITE_UUID, GattProfile, HS_DEVICE_NAME_TOKEN, HS_SCAN_COMPANY_ID,
    PANCHIP_SCAN_COMPANY_ID, PairedVehicle, ProtocolConfig, ProtocolError, ble_whiten_in_place,
    build_rev1_control_telegram, build_rev1_scan_telegram, cada_encrypt, crc16_ccitt, crc16_xn297,
    encode_control_frame, encode_rev1_control_frame, encode_rev1_scan_frame, encode_rev2_frame,
    get_rf_payload_android, parse_cada_beacon,
};
pub use frame::{ControlState, EncodedFrame, SpeedTier, format_hex, parse_hex_bytes};
pub use models::{CADA_MODELS, CadaModel, DEFAULT_MODEL_CODE, ReceiverChipset, find_model};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rev1_encryption_and_rf_test_vectors_match_spec() {
        // Vector 1: CaDAProtocolTests.cs Encrypt()
        let mut block = [0xAA, 0xBB, 0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC];
        cada_encrypt(&mut block);
        assert_eq!(block, [0x8A, 0xFB, 0x50, 0xFA, 0xDD, 0x73, 0x44, 0xCB]);

        // Vector 2: Rev1 Scan Telegram -> Android 24-byte 0xC200 RF payload
        let app_id = [0x61, 0x62, 0x63];
        let scan = encode_rev1_scan_frame(app_id, 0);
        assert_eq!(scan.company_id, 0xC200);
        assert_eq!(
            scan.hex,
            "EE 1B C8 AF 9F 3C CD 41 FA 2A B4 86 B6 6F B6 2E A6 82 C9 F2 0E 7F 3F E3"
        );

        // Vector 3: Rev1 Control Neutral (dev 01 05 94, app 61 62 63, rnd 0x4032)
        let neutral_raw = build_rev1_control_telegram(
            [0x01, 0x05, 0x94],
            app_id,
            ControlState {
                throttle: 0.0,
                steering: 0.0,
                speed_tier: SpeedTier::High,
                lights: false,
                estop: false,
            },
            0x4032,
        );
        assert_eq!(
            format_hex(&neutral_raw),
            "75 13 01 05 94 61 62 63 D6 A4 25 89 25 6D 25 25"
        );
        let neutral_rf = encode_rev1_control_frame(
            [0x01, 0x05, 0x94],
            app_id,
            ControlState {
                throttle: 0.0,
                steering: 0.0,
                speed_tier: SpeedTier::High,
                lights: false,
                estop: false,
            },
            0x4032,
            1,
        );
        assert_eq!(
            neutral_rf.hex,
            "EE 1B C8 AF 9F 3C CD 42 FB 2F 20 86 B6 6F 60 8A 03 8B EC 9F 2B 5A DD 7F"
        );

        // Vector 4: Rev1 Control Full Forward + Lights (front + rear = 0x03)
        let fwd_rf = encode_rev1_control_frame(
            [0x01, 0x05, 0x94],
            app_id,
            ControlState {
                throttle: 1.0,
                steering: 0.0,
                speed_tier: SpeedTier::High,
                lights: true,
                estop: false,
            },
            0x4032,
            2,
        );
        assert_eq!(
            fwd_rf.hex,
            "EE 1B C8 AF 9F 3C CD 42 FB 2F 20 86 B6 6F 60 8A 03 8B EF D7 2B 5A A4 9A"
        );
    }

    #[test]
    fn rev2_connect_and_command_test_vectors_match_spec() {
        let mut seq = 0xA1u8;
        let connect = encode_rev2_frame(
            0x11,
            [0x20, 0xB9],
            [0x76, 0x40],
            0xA1,
            &mut seq,
            ControlState {
                throttle: 0.0,
                steering: 0.0,
                speed_tier: SpeedTier::High,
                lights: false,
                estop: false,
            },
            true,
        );
        assert_eq!(
            connect.hex,
            "AA 11 11 20 B9 76 40 32 32 00 B2 A1 CC B8 92 A0"
        );

        let neutral = encode_rev2_frame(
            0x11,
            [0x20, 0xB9],
            [0x76, 0x40],
            0xA1,
            &mut seq,
            ControlState {
                throttle: 0.0,
                steering: 0.0,
                speed_tier: SpeedTier::High,
                lights: false,
                estop: false,
            },
            false,
        );
        assert_eq!(
            neutral.hex,
            "BB 11 11 20 B9 76 40 53 53 00 D3 A1 CC B8 92 B0"
        );

        let fwd1 = encode_rev2_frame(
            0x11,
            [0x20, 0xB9],
            [0x76, 0x40],
            0xA1,
            &mut seq,
            ControlState {
                throttle: 1.0,
                steering: 0.0,
                speed_tier: SpeedTier::High,
                lights: false,
                estop: false,
            },
            false,
        );
        assert_eq!(
            fwd1.hex,
            "BB 11 11 20 B9 76 40 54 D4 00 54 A2 CC B8 92 B0"
        );

        let fwd2 = encode_rev2_frame(
            0x11,
            [0x20, 0xB9],
            [0x76, 0x40],
            0xA1,
            &mut seq,
            ControlState {
                throttle: 1.0,
                steering: 0.0,
                speed_tier: SpeedTier::High,
                lights: false,
                estop: false,
            },
            false,
        );
        assert_eq!(
            fwd2.hex,
            "BB 11 11 20 B9 76 40 55 D5 00 55 A3 CC B8 92 B0"
        );
    }

    #[test]
    fn parses_rev1_and_rev2_beacons_accurately() {
        let app_id = [0x61, 0x62, 0x63];
        // Rev1 beacon (without F0 FF prefix, as Android ScanRecord.getManufacturerSpecificData returns)
        let rev1_data = [
            0x75, 0x49, 0x01, 0x05, 0x94, 0x61, 0x62, 0x63, 0x00, 0x00, 0x81, 0x82,
        ];
        assert_eq!(
            parse_cada_beacon(0xFFF0, &rev1_data, app_id),
            Some(PairedVehicle::Rev1 {
                device_address: [0x01, 0x05, 0x94],
                app_id,
            })
        );

        // Rev2 unpaired beacon (without AA 11 prefix)
        let rev2_data = [
            0x11, 0x00, 0x00, 0x20, 0xB9, 0x85, 0x00, 0x00, 0x00, 0xA1, 0xCC, 0xB8, 0x92, 0xA0,
        ];
        assert_eq!(
            parse_cada_beacon(0x11AA, &rev2_data, app_id),
            Some(PairedVehicle::Rev2 {
                product_id: 0x11,
                device_id: [0x20, 0xB9],
                app_id: [0x61, 0x62],
                default_sequence: 0xA1,
            })
        );

        // Rev2 beacon already paired to another app (flag 0x86) must be rejected
        let rev2_other = [
            0x11, 0x99, 0x88, 0x20, 0xB9, 0x86, 0x00, 0x00, 0x00, 0xA1, 0xCC, 0xB8, 0x92, 0xA0,
        ];
        assert_eq!(parse_cada_beacon(0x11AA, &rev2_other, app_id), None);
    }

    #[test]
    fn stress_100k_frames_fuzz_and_whitening_involution() {
        let speeds = [SpeedTier::Low, SpeedTier::Medium, SpeedTier::High];
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut rev2_seq = 0xA1u8;

        for i in 0..100_000u32 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;

            let raw_t = match i % 17 {
                0 => f32::NAN,
                1 => f32::INFINITY,
                2 => f32::NEG_INFINITY,
                _ => ((seed & 0xFFFF) as f32 / 32767.5) - 1.0,
            };
            let raw_s = match i % 19 {
                0 => f32::NAN,
                1 => 999.0,
                2 => -999.0,
                _ => (((seed >> 16) & 0xFFFF) as f32 / 32767.5) - 1.0,
            };
            let estop = (seed & 0x100) != 0;
            let ctrl = ControlState {
                throttle: raw_t,
                steering: raw_s,
                speed_tier: speeds[(i as usize) % speeds.len()],
                lights: (seed & 0x400) != 0,
                estop,
            };

            if i % 2 == 0 {
                let f = encode_rev1_control_frame(
                    [0x01, 0x05, 0x94],
                    [0x61, 0x62, 0x63],
                    ctrl,
                    (seed & 0xFFFF) as u16,
                    (i & 0xFF) as u8,
                );
                assert_eq!(f.bytes.len(), 24);
                if estop {
                    assert!(f.is_neutral);
                }
            } else {
                let f = encode_rev2_frame(
                    0x11,
                    [0x20, 0xB9],
                    [0x76, 0x40],
                    0xA1,
                    &mut rev2_seq,
                    ctrl,
                    false,
                );
                assert_eq!(f.bytes.len(), 16);
                if estop {
                    assert!(f.is_neutral);
                }
            }
        }

        // Verify 7-bit LFSR whitening is its own inverse
        let original = vec![0x75, 0x13, 0x01, 0x05, 0x94, 0x61, 0x62, 0x63, 0xD6, 0xA4];
        let mut buf = original.clone();
        ble_whiten_in_place(&mut buf, 0x3F);
        assert_ne!(buf, original);
        ble_whiten_in_place(&mut buf, 0x3F);
        assert_eq!(buf, original);
    }
}
