use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use chrono::Utc;
use parking_lot::Mutex;
use zephyr_protocol::{
    ControlState, EncodedFrame, HS_SCAN_COMPANY_ID, PANCHIP_SCAN_COMPANY_ID, PairedVehicle,
    ProtocolConfig, ReceiverChipset, encode_control_frame, encode_rev1_control_frame,
    encode_rev1_scan_frame, encode_rev2_frame, find_model, parse_cada_beacon, parse_hex_bytes,
};

use crate::diagnostics::{
    DiagnosticsSnapshot, RadioErrorEntry, RadioHardwareStatus, ScannedBeacon, TransportMode,
};
use crate::transport::{BleTransport, LoopbackTransport};

const MAX_ERROR_LOG: usize = 32;
const REV2_CONNECT_BURST_FRAMES: u8 = 5;
const UNPAIR_IGNORE_SECS: u64 = 5;

struct EngineState {
    control: ControlState,
    protocol: ProtocolConfig,
    transport: Arc<dyn BleTransport>,
    tx_active: bool,
    scanning: bool,
    sequence: u8,
    app_id: [u8; 3],
    paired_vehicle: Option<PairedVehicle>,
    ignored_vehicle: Option<(Instant, String)>,
    rev2_seq: u8,
    rev2_connect_burst: u8,
    rng_state: u64,
    pending_neutral_burst: u8,
    was_active_motion: bool,
    dirty_frame: bool,
    tx_frames_total: u64,
    neutral_bursts_sent: u64,
    last_tx_instant: Option<Instant>,
    effective_interval_ms: f64,
    last_frame: Option<EncodedFrame>,
    connected_device: Option<String>,
    hardware: RadioHardwareStatus,
    beacons: Vec<ScannedBeacon>,
    errors: VecDeque<RadioErrorEntry>,
}

pub struct ZephyrEngine {
    inner: Arc<Mutex<EngineState>>,
    running: Arc<AtomicBool>,
    loop_handle: Mutex<Option<JoinHandle<()>>>,
}

impl Default for ZephyrEngine {
    fn default() -> Self {
        Self::new(Arc::new(LoopbackTransport::new(TransportMode::BleAdvertise)))
    }
}

impl ZephyrEngine {
    pub fn new(transport: Arc<dyn BleTransport>) -> Self {
        let mut rng = (Utc::now().timestamp_nanos_opt().unwrap_or(0x5A5A_1234) as u64)
            ^ 0x9E37_79B9_7F4A_7C15;
        let app_id = generate_app_id(&mut rng);
        let protocol = ProtocolConfig::default();
        let initial_frame = Some(encode_rev1_scan_frame(app_id, 0));
        let state = EngineState {
            control: ControlState::default(),
            protocol,
            transport,
            tx_active: false,
            scanning: false,
            sequence: 0,
            app_id,
            paired_vehicle: None,
            ignored_vehicle: None,
            rev2_seq: 0,
            rev2_connect_burst: 0,
            rng_state: rng,
            pending_neutral_burst: 0,
            was_active_motion: false,
            dirty_frame: true,
            tx_frames_total: 0,
            neutral_bursts_sent: 0,
            last_tx_instant: None,
            effective_interval_ms: 0.0,
            last_frame: initial_frame,
            connected_device: None,
            hardware: RadioHardwareStatus::default(),
            beacons: Vec::new(),
            errors: VecDeque::with_capacity(MAX_ERROR_LOG),
        };
        Self {
            inner: Arc::new(Mutex::new(state)),
            running: Arc::new(AtomicBool::new(false)),
            loop_handle: Mutex::new(None),
        }
    }

    pub fn app_id(&self) -> [u8; 3] {
        self.inner.lock().app_id
    }

    pub fn set_transport(&self, transport: Arc<dyn BleTransport>) {
        let mut guard = self.inner.lock();
        if guard.tx_active {
            let _ = guard.transport.stop();
        }
        guard.transport = transport;
        if guard.tx_active
            && let Err(err) = guard.transport.start()
        {
            push_error(&mut guard.errors, "transport", -1, err.to_string());
        }
    }

    pub fn start_tx(&self) -> Result<(), String> {
        {
            let mut guard = self.inner.lock();
            if guard.tx_active {
                return Ok(());
            }
            if let Err(err) = guard.transport.start() {
                push_error(&mut guard.errors, "start_tx", -2, err.to_string());
                return Err(err.to_string());
            }
            guard.tx_active = true;
            guard.dirty_frame = true;
            guard.last_tx_instant = None;
            guard.pending_neutral_burst = guard.protocol.neutral_burst_frames;
        }

        // Encode immediately so the native BLE layer gets a valid frame at 0ms.
        Self::tick_once(&self.inner, true);

        self.running.store(true, Ordering::SeqCst);
        let inner = Arc::clone(&self.inner);
        let running = Arc::clone(&self.running);

        let handle = thread::Builder::new()
            .name("zephyr-tx-loop".to_string())
            .spawn(move || {
                while running.load(Ordering::Relaxed) {
                    let (interval_ms, burst_active) = {
                        let g = inner.lock();
                        let burst = g.pending_neutral_burst > 0
                            || g.rev2_connect_burst > 0
                            || g.dirty_frame;
                        let base = g.protocol.keepalive_interval_ms.clamp(25, 250);
                        (if burst { base } else { base.max(120) }, burst)
                    };
                    Self::tick_once(&inner, burst_active);
                    thread::sleep(Duration::from_millis(interval_ms));
                }
            })
            .map_err(|e| format!("Failed spawning TX thread: {e}"))?;

        let mut slot = self.loop_handle.lock();
        *slot = Some(handle);
        Ok(())
    }

    pub fn stop_tx(&self) {
        self.trigger_neutral_burst();
        for _ in 0..2 {
            Self::tick_once(&self.inner, true);
        }
        self.running.store(false, Ordering::SeqCst);
        let _ = self.loop_handle.lock().take();
        let mut guard = self.inner.lock();
        if guard.tx_active {
            if let Err(err) = guard.transport.stop() {
                push_error(&mut guard.errors, "stop_tx", -3, err.to_string());
            }
            guard.tx_active = false;
        }
    }

    /// Ingest a raw BLE beacon from Android scanner and automatically pair Rev1 (`0xFFF0`) or Rev2 (`0x11AA`).
    pub fn ingest_beacon(
        &self,
        company_id: u16,
        raw_hex: &str,
        name: String,
        address: String,
        rssi: i16,
    ) -> bool {
        let chipset = match company_id {
            HS_SCAN_COMPANY_ID => ReceiverChipset::Hs16,
            PANCHIP_SCAN_COMPANY_ID => ReceiverChipset::PanChip,
            _ => ReceiverChipset::AutoUniversal,
        };

        let bytes = parse_hex_bytes(raw_hex).unwrap_or_default();

        let should_tick = {
            let mut guard = self.inner.lock();
            let beacon = ScannedBeacon {
                address: address.clone(),
                name: name.clone(),
                rssi,
                chipset,
                company_id,
                raw_hex: raw_hex.to_string(),
                last_seen_ms: Utc::now().timestamp_millis(),
            };
            if let Some(existing) = guard.beacons.iter_mut().find(|b| b.address == address) {
                *existing = beacon;
            } else {
                guard.beacons.push(beacon);
            }
            guard.beacons.sort_by_key(|a| std::cmp::Reverse(a.rssi));

            // Expire unpair cooldown window
            if let Some((until, _)) = &guard.ignored_vehicle
                && Instant::now() >= *until
            {
                guard.ignored_vehicle = None;
            }

            if let Some(vehicle) = parse_cada_beacon(company_id, &bytes, guard.app_id) {
                let vkey = vehicle_key(vehicle);
                let is_ignored = guard
                    .ignored_vehicle
                    .as_ref()
                    .is_some_and(|(_, k)| k == &vkey);

                if !is_ignored {
                    match (guard.paired_vehicle, vehicle) {
                        (None, PairedVehicle::Rev1 { device_address, .. }) => {
                            guard.paired_vehicle = Some(vehicle);
                            guard.dirty_frame = true;
                            guard.connected_device = Some(format!(
                                "CaDA {:02X}{:02X}{:02X}",
                                device_address[0], device_address[1], device_address[2]
                            ));
                            true
                        }
                        (
                            None,
                            PairedVehicle::Rev2 {
                                device_id,
                                default_sequence,
                                ..
                            },
                        ) => {
                            guard.paired_vehicle = Some(vehicle);
                            guard.rev2_seq = default_sequence;
                            guard.rev2_connect_burst = REV2_CONNECT_BURST_FRAMES;
                            guard.dirty_frame = true;
                            guard.connected_device = Some(format!(
                                "CaDA {:02X}{:02X}",
                                device_id[0], device_id[1]
                            ));
                            true
                        }
                        // Self-heal if the same Rev2 car was power-cycled and is broadcasting unpaired again
                        (
                            Some(PairedVehicle::Rev2 {
                                device_id: cur_id, ..
                            }),
                            PairedVehicle::Rev2 {
                                device_id: new_id,
                                default_sequence,
                                ..
                            },
                        ) if cur_id == new_id => {
                            guard.rev2_seq = default_sequence;
                            guard.rev2_connect_burst = REV2_CONNECT_BURST_FRAMES;
                            guard.dirty_frame = true;
                            true
                        }
                        _ => false,
                    }
                } else {
                    false
                }
            } else {
                false
            }
        };

        if should_tick {
            Self::tick_once(&self.inner, true);
        }
        should_tick
    }

    /// Clear current pairing, rotate AppId, and ignore the previous car briefly so a different car can pair cleanly.
    pub fn unpair_vehicle(&self) {
        {
            let mut guard = self.inner.lock();
            if let Some(prev) = guard.paired_vehicle.take() {
                guard.ignored_vehicle = Some((
                    Instant::now() + Duration::from_secs(UNPAIR_IGNORE_SECS),
                    vehicle_key(prev),
                ));
            }
            guard.connected_device = None;
            guard.rev2_connect_burst = 0;
            guard.beacons.clear();
            let mut rng = guard.rng_state;
            guard.app_id = generate_app_id(&mut rng);
            guard.rng_state = rng;
            guard.dirty_frame = true;
        }
        Self::tick_once(&self.inner, true);
    }

    pub fn set_control(&self, next: ControlState) {
        let should_encode = {
            let mut guard = self.inner.lock();
            let clean = next.sanitized();
            let prev = guard.control;

            let cur_t = zephyr_protocol::cada::cada_throttle_byte(
                clean.throttle * clean.speed_tier.scale(),
            );
            let prev_t = zephyr_protocol::cada::cada_throttle_byte(
                prev.throttle * prev.speed_tier.scale(),
            );
            let cur_s = zephyr_protocol::cada::cada_steering_byte(clean.steering);
            let prev_s = zephyr_protocol::cada::cada_steering_byte(prev.steering);

            let changed = cur_t != prev_t
                || cur_s != prev_s
                || clean.lights != prev.lights
                || clean.estop != prev.estop;

            let now_neutral = clean.is_neutral();
            if guard.was_active_motion && now_neutral {
                guard.pending_neutral_burst = guard.protocol.neutral_burst_frames.min(2);
            }
            guard.was_active_motion = !now_neutral;
            guard.control = clean;
            if changed {
                guard.dirty_frame = true;
            }
            changed && guard.tx_active
        };

        if should_encode {
            Self::tick_once(&self.inner, true);
        }
    }

    pub fn set_control_fast(&self, next: ControlState) -> Option<(u16, String)> {
        self.set_control(next);
        let guard = self.inner.lock();
        if !guard.tx_active {
            return None;
        }
        guard
            .last_frame
            .as_ref()
            .map(|f| (f.company_id, f.hex.clone()))
    }

    pub fn trigger_neutral_burst(&self) {
        let active = {
            let mut guard = self.inner.lock();
            guard.control = ControlState::neutral(guard.control.speed_tier, guard.control.lights);
            guard.was_active_motion = false;
            guard.pending_neutral_burst = guard.protocol.neutral_burst_frames.min(3);
            guard.dirty_frame = true;
            guard.tx_active
        };
        if active {
            Self::tick_once(&self.inner, true);
        }
    }

    pub fn engage_estop(&self, active: bool) {
        let tx = {
            let mut guard = self.inner.lock();
            guard.control.estop = active;
            if active {
                guard.control.throttle = 0.0;
                guard.control.steering = 0.0;
                guard.was_active_motion = false;
                guard.pending_neutral_burst = 3;
            }
            guard.dirty_frame = true;
            guard.tx_active
        };
        if tx {
            Self::tick_once(&self.inner, true);
        }
    }

    pub fn set_model(&self, model_code: &str) -> Result<ProtocolConfig, String> {
        let model = find_model(model_code)
            .ok_or_else(|| format!("Unknown CaDA model code: {model_code}"))?;
        let mut guard = self.inner.lock();
        guard.protocol.model_code = model.code.to_string();
        guard.protocol.chipset = model.default_chipset;
        guard.pending_neutral_burst = guard.protocol.neutral_burst_frames;
        guard.dirty_frame = true;
        Ok(guard.protocol.clone())
    }

    pub fn update_protocol(&self, next: ProtocolConfig) -> Result<ProtocolConfig, String> {
        encode_control_frame(ControlState::default(), &next, 0).map_err(|e| e.to_string())?;
        let mut guard = self.inner.lock();
        guard.protocol = next.clone();
        guard.dirty_frame = true;
        Ok(next)
    }

    pub fn get_protocol(&self) -> ProtocolConfig {
        self.inner.lock().protocol.clone()
    }

    pub fn get_control(&self) -> ControlState {
        self.inner.lock().control
    }

    pub fn set_hardware_status(&self, status: RadioHardwareStatus) {
        self.inner.lock().hardware = status;
    }

    pub fn set_scanning(&self, scanning: bool) {
        self.inner.lock().scanning = scanning;
    }

    pub fn set_connected_device(&self, device: Option<String>) {
        self.inner.lock().connected_device = device;
    }

    pub fn record_beacon(&self, beacon: ScannedBeacon) {
        let mut guard = self.inner.lock();
        if let Some(existing) = guard
            .beacons
            .iter_mut()
            .find(|b| b.address == beacon.address)
        {
            *existing = beacon;
        } else {
            guard.beacons.push(beacon);
        }
        guard.beacons.sort_by_key(|a| std::cmp::Reverse(a.rssi));
    }

    pub fn record_error(&self, source: &str, code: i32, message: String) {
        let mut guard = self.inner.lock();
        push_error(&mut guard.errors, source, code, message);
    }

    pub fn clear_errors(&self) {
        self.inner.lock().errors.clear();
    }

    pub fn diagnostics(&self) -> DiagnosticsSnapshot {
        let guard = self.inner.lock();
        let (hex, company_id, seq) = match &guard.last_frame {
            Some(f) => (f.hex.clone(), f.company_id, f.sequence),
            None => (String::new(), guard.protocol.company_id, guard.sequence),
        };
        DiagnosticsSnapshot {
            tx_active: guard.tx_active,
            scanning: guard.scanning,
            transport_mode: guard.transport.mode(),
            transport_label: guard.transport.label().to_string(),
            target_interval_ms: guard.protocol.keepalive_interval_ms,
            effective_interval_ms: (guard.effective_interval_ms * 10.0).round() / 10.0,
            tx_frames_total: guard.tx_frames_total,
            neutral_bursts_sent: guard.neutral_bursts_sent,
            last_frame_hex: hex,
            last_company_id: company_id,
            last_sequence: seq,
            estop_active: guard.control.estop,
            paired: guard.paired_vehicle.is_some(),
            connected_device: guard.connected_device.clone(),
            hardware: guard.hardware.clone(),
            beacons: guard.beacons.clone(),
            errors: guard.errors.iter().cloned().collect(),
        }
    }

    fn tick_once(inner: &Arc<Mutex<EngineState>>, regenerate_if_changed: bool) {
        let (frame, transport) = {
            let mut guard = inner.lock();
            if !guard.tx_active {
                return;
            }

            let needs_new_frame = regenerate_if_changed
                || guard.dirty_frame
                || guard.pending_neutral_burst > 0
                || guard.rev2_connect_burst > 0
                || guard.last_frame.is_none();

            if !needs_new_frame {
                // Steady state: reuse exact last_frame so Android BLE skips redundant Binder updates (0% heat).
                let Some(existing) = guard.last_frame.clone() else {
                    return;
                };
                (existing, Arc::clone(&guard.transport))
            } else {
                guard.dirty_frame = false;
                let effective_state = if guard.pending_neutral_burst > 0 {
                    guard.pending_neutral_burst -= 1;
                    guard.neutral_bursts_sent += 1;
                    ControlState {
                        throttle: 0.0,
                        steering: 0.0,
                        speed_tier: guard.control.speed_tier,
                        lights: guard.control.lights,
                        estop: guard.control.estop,
                    }
                } else {
                    guard.control
                };
                guard.sequence = guard.sequence.wrapping_add(1);
                let seq = guard.sequence;

                let encoded = match guard.paired_vehicle {
                    Some(PairedVehicle::Rev1 {
                        device_address,
                        app_id,
                    }) => {
                        let rnd = next_u16(&mut guard.rng_state);
                        encode_rev1_control_frame(device_address, app_id, effective_state, rnd, seq)
                    }
                    Some(PairedVehicle::Rev2 {
                        product_id,
                        device_id,
                        app_id,
                        default_sequence,
                    }) => {
                        let is_connect = guard.rev2_connect_burst > 0;
                        if is_connect {
                            guard.rev2_connect_burst -= 1;
                        }
                        let mut r2seq = guard.rev2_seq;
                        let f = encode_rev2_frame(
                            product_id,
                            device_id,
                            app_id,
                            default_sequence,
                            &mut r2seq,
                            effective_state,
                            is_connect,
                        );
                        guard.rev2_seq = r2seq;
                        f
                    }
                    None => encode_rev1_scan_frame(guard.app_id, seq),
                };
                (encoded, Arc::clone(&guard.transport))
            }
        };

        let send_res = transport.send_frame(&frame);
        let now = Instant::now();
        let mut guard = inner.lock();
        if let Some(prev) = guard.last_tx_instant {
            let dt_ms = now.duration_since(prev).as_secs_f64() * 1000.0;
            if guard.effective_interval_ms == 0.0 {
                guard.effective_interval_ms = dt_ms;
            } else {
                guard.effective_interval_ms = guard.effective_interval_ms * 0.8 + dt_ms * 0.2;
            }
        }
        guard.last_tx_instant = Some(now);
        guard.tx_frames_total += 1;
        guard.last_frame = Some(frame);

        if let Err(err) = send_res {
            push_error(&mut guard.errors, "radio_tx", -20, err.to_string());
        }
    }
}

fn vehicle_key(v: PairedVehicle) -> String {
    match v {
        PairedVehicle::Rev1 { device_address, .. } => format!(
            "rev1:{:02X}{:02X}{:02X}",
            device_address[0], device_address[1], device_address[2]
        ),
        PairedVehicle::Rev2 { device_id, .. } => {
            format!("rev2:{:02X}{:02X}", device_id[0], device_id[1])
        }
    }
}

fn next_u64(state: &mut u64) -> u64 {
    let mut x = if *state == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        *state
    };
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

fn next_u16(state: &mut u64) -> u16 {
    (next_u64(state) & 0xFFFF) as u16
}

fn generate_app_id(state: &mut u64) -> [u8; 3] {
    let v = next_u64(state);
    let b0 = ((v & 0xFF) as u8).max(1);
    let b1 = (((v >> 8) & 0xFF) as u8).max(1);
    let b2 = (((v >> 16) & 0xFF) as u8).max(1);
    [b0, b1, b2]
}

fn push_error(log: &mut VecDeque<RadioErrorEntry>, source: &str, code: i32, message: String) {
    if log.len() >= MAX_ERROR_LOG {
        log.pop_front();
    }
    log.push_back(RadioErrorEntry {
        timestamp_ms: Utc::now().timestamp_millis(),
        source: source.to_string(),
        code,
        message,
    });
}
