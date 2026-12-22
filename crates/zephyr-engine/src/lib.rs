pub mod diagnostics;
pub mod loop_runner;
pub mod transport;

pub use diagnostics::{
    DiagnosticsSnapshot, RadioErrorEntry, RadioHardwareStatus, ScannedBeacon, TransportMode,
};
pub use loop_runner::ZephyrEngine;
pub use transport::{BleTransport, CallbackTransport, LoopbackTransport, TransportError};

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;
    use zephyr_protocol::{ControlState, ReceiverChipset, SpeedTier};

    #[test]
    fn start_tx_works_from_sync_non_tokio_thread_without_panic() {
        let engine = ZephyrEngine::new(Arc::new(LoopbackTransport::new(
            TransportMode::BleAdvertise,
        )));
        engine.start_tx().expect("start_tx must never require a Tokio runtime");
        std::thread::sleep(Duration::from_millis(90));
        assert!(engine.diagnostics().tx_frames_total >= 1);
        engine.stop_tx();
        assert!(!engine.diagnostics().tx_active);
    }

    #[test]
    fn auto_pairs_rev1_and_rev2_beacons_end_to_end() {
        let engine = ZephyrEngine::new(Arc::new(LoopbackTransport::new(
            TransportMode::BleAdvertise,
        )));
        engine.start_tx().unwrap();
        assert!(!engine.diagnostics().paired);

        // Simulate Rev1 beacon echoing our session AppId
        let app = engine.app_id();
        let rev1_hex = format!(
            "75 49 01 05 94 {:02X} {:02X} {:02X} 00 00 81 82",
            app[0], app[1], app[2]
        );
        let paired_rev1 = engine.ingest_beacon(
            0xFFF0,
            &rev1_hex,
            "CaDA Z-Wind".to_string(),
            "AA:BB:CC:01:02:03".to_string(),
            -42,
        );
        assert!(paired_rev1);
        let snap1 = engine.diagnostics();
        assert!(snap1.paired);
        assert_eq!(snap1.last_company_id, 0xC200);
        assert_eq!(snap1.last_frame_hex.split_whitespace().count(), 24);

        // Unpair and verify Rev2 auto-pairing + 0xAA connect telegram
        engine.unpair_vehicle();
        assert!(!engine.diagnostics().paired);

        let rev2_hex = "11 00 00 20 B9 85 00 00 00 A1 CC B8 92 A0";
        let paired_rev2 = engine.ingest_beacon(
            0x11AA,
            rev2_hex,
            "HSZ_HS".to_string(),
            "DD:EE:FF:04:05:06".to_string(),
            -48,
        );
        assert!(paired_rev2);
        let snap2 = engine.diagnostics();
        assert!(snap2.paired);
        assert_eq!(snap2.last_company_id, 0xC200);
        assert_eq!(snap2.last_frame_hex.split_whitespace().count(), 16);
        assert!(snap2.last_frame_hex.starts_with("AA 11 11 20 B9"));

        engine.stop_tx();
    }

    #[tokio::test]
    async fn deterministic_keepalive_and_neutral_burst() {
        let engine = ZephyrEngine::new(Arc::new(LoopbackTransport::new(
            TransportMode::BleAdvertise,
        )));
        engine.start_tx().unwrap();
        engine.set_control(ControlState {
            throttle: 0.8,
            steering: 0.2,
            speed_tier: SpeedTier::High,
            lights: true,
            estop: false,
        });
        tokio::time::sleep(Duration::from_millis(120)).await;
        engine.trigger_neutral_burst();
        tokio::time::sleep(Duration::from_millis(120)).await;

        let snap = engine.diagnostics();
        assert!(snap.tx_active);
        assert!(snap.tx_frames_total >= 4);
        assert!(snap.neutral_bursts_sent >= 3);
        assert_eq!(snap.last_company_id, 0xC200);
        engine.stop_tx();
        assert!(!engine.diagnostics().tx_active);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn stress_16_thread_contention_and_radio_fault_recovery() {
        let fail_count = Arc::new(AtomicU64::new(0));
        let fail_count_c = Arc::clone(&fail_count);

        let flaky_transport = Arc::new(CallbackTransport::new(
            TransportMode::BleAdvertise,
            "Flaky Fault-Injection Radio",
            Arc::new(|| Ok(())),
            Arc::new(|| Ok(())),
            Arc::new(move |_frame| {
                let n = fail_count_c.fetch_add(1, Ordering::Relaxed);
                if n < 25 {
                    Err(TransportError::RadioFailure {
                        code: 3,
                        message: "ADVERTISE_FAILED_TOO_MANY_ADVERTISERS".to_string(),
                    })
                } else {
                    Ok(())
                }
            }),
        ));

        let engine = Arc::new(ZephyrEngine::new(flaky_transport));
        let mut cfg = engine.get_protocol();
        cfg.keepalive_interval_ms = 15;
        engine.update_protocol(cfg).unwrap();
        engine.start_tx().unwrap();

        let mut handles = Vec::new();
        for tid in 0..16u32 {
            let eng = Arc::clone(&engine);
            handles.push(std::thread::spawn(move || {
                for step in 0..500u32 {
                    match (tid + step) % 6 {
                        0 => eng.set_control(ControlState {
                            throttle: ((step % 20) as f32 / 10.0) - 1.0,
                            steering: ((tid % 10) as f32 / 5.0) - 1.0,
                            speed_tier: SpeedTier::High,
                            lights: step.is_multiple_of(2),
                            estop: false,
                        }),
                        1 => eng.trigger_neutral_burst(),
                        2 => eng.engage_estop(step.is_multiple_of(3)),
                        3 => {
                            let _ = eng.diagnostics();
                        }
                        4 => eng.record_beacon(ScannedBeacon {
                            address: format!("AA:BB:CC:DD:{tid:02X}:{:02X}", step % 8),
                            name: "HSZ_HS-STRESS".to_string(),
                            rssi: -40 - ((step % 35) as i16),
                            chipset: ReceiverChipset::Hs16,
                            company_id: 0x11AA,
                            raw_hex: "55 AA 01 00".to_string(),
                            last_seen_ms: 1000,
                        }),
                        _ => eng.record_error("stress", 99, "injected".to_string()),
                    }
                }
            }));
        }

        for h in handles {
            h.join().expect("worker thread must never panic or deadlock");
        }

        tokio::time::sleep(Duration::from_millis(120)).await;
        let snap = engine.diagnostics();
        assert!(snap.tx_active);
        assert!(snap.errors.len() <= 32, "error ring buffer must stay bounded");
        assert!(snap.tx_frames_total > 0);
        engine.stop_tx();
        assert!(!engine.diagnostics().tx_active);
    }
}
