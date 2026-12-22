use std::sync::Arc;
use thiserror::Error;
use zephyr_protocol::EncodedFrame;

use crate::diagnostics::TransportMode;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("Radio adapter is unavailable: {0}")]
    AdapterUnavailable(String),
    #[error("BLE transmission failed (code {code}): {message}")]
    RadioFailure { code: i32, message: String },
    #[error("GATT target is not connected")]
    NotConnected,
}

pub trait BleTransport: Send + Sync {
    fn mode(&self) -> TransportMode;
    fn label(&self) -> &'static str;
    fn start(&self) -> Result<(), TransportError>;
    fn stop(&self) -> Result<(), TransportError>;
    fn send_frame(&self, frame: &EncodedFrame) -> Result<(), TransportError>;
}

pub struct LoopbackTransport {
    mode: TransportMode,
    label: &'static str,
}

impl LoopbackTransport {
    pub fn new(mode: TransportMode) -> Self {
        let label = match mode {
            TransportMode::BleAdvertise => "BLE Advertising 0xC200 (Desktop Sim)",
            TransportMode::BleGatt => "BLE GATT Direct (Desktop Sim)",
            TransportMode::LoopbackSim => "Loopback Telemetry Engine",
        };
        Self { mode, label }
    }
}

impl BleTransport for LoopbackTransport {
    fn mode(&self) -> TransportMode {
        self.mode
    }

    fn label(&self) -> &'static str {
        self.label
    }

    fn start(&self) -> Result<(), TransportError> {
        Ok(())
    }

    fn stop(&self) -> Result<(), TransportError> {
        Ok(())
    }

    fn send_frame(&self, _frame: &EncodedFrame) -> Result<(), TransportError> {
        Ok(())
    }
}

pub type FrameDispatchFn = Arc<dyn Fn(&EncodedFrame) -> Result<(), TransportError> + Send + Sync>;
pub type LifecycleFn = Arc<dyn Fn() -> Result<(), TransportError> + Send + Sync>;

pub struct CallbackTransport {
    mode: TransportMode,
    label: &'static str,
    on_start: LifecycleFn,
    on_stop: LifecycleFn,
    on_send: FrameDispatchFn,
}

impl CallbackTransport {
    pub fn new(
        mode: TransportMode,
        label: &'static str,
        on_start: LifecycleFn,
        on_stop: LifecycleFn,
        on_send: FrameDispatchFn,
    ) -> Self {
        Self {
            mode,
            label,
            on_start,
            on_stop,
            on_send,
        }
    }
}

impl BleTransport for CallbackTransport {
    fn mode(&self) -> TransportMode {
        self.mode
    }

    fn label(&self) -> &'static str {
        self.label
    }

    fn start(&self) -> Result<(), TransportError> {
        (self.on_start)()
    }

    fn stop(&self) -> Result<(), TransportError> {
        (self.on_stop)()
    }

    fn send_frame(&self, frame: &EncodedFrame) -> Result<(), TransportError> {
        (self.on_send)(frame)
    }
}
