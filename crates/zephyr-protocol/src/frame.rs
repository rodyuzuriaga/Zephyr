use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeedTier {
    Low,
    Medium,
    High,
}

impl SpeedTier {
    pub fn scale(self) -> f32 {
        match self {
            SpeedTier::Low => 0.45,
            SpeedTier::Medium => 0.72,
            SpeedTier::High => 1.0,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            SpeedTier::Low => 0x01,
            SpeedTier::Medium => 0x02,
            SpeedTier::High => 0x03,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ControlState {
    pub throttle: f32,
    pub steering: f32,
    pub speed_tier: SpeedTier,
    pub lights: bool,
    pub estop: bool,
}

impl Default for ControlState {
    fn default() -> Self {
        Self {
            throttle: 0.0,
            steering: 0.0,
            speed_tier: SpeedTier::Medium,
            lights: false,
            estop: false,
        }
    }
}

impl ControlState {
    pub fn neutral(speed_tier: SpeedTier, lights: bool) -> Self {
        Self {
            throttle: 0.0,
            steering: 0.0,
            speed_tier,
            lights,
            estop: false,
        }
    }

    pub fn sanitized(self) -> Self {
        if self.estop {
            return Self {
                throttle: 0.0,
                steering: 0.0,
                speed_tier: self.speed_tier,
                lights: self.lights,
                estop: true,
            };
        }
        Self {
            throttle: clamp_deadzone(self.throttle, 0.04),
            steering: clamp_deadzone(self.steering, 0.04),
            speed_tier: self.speed_tier,
            lights: self.lights,
            estop: false,
        }
    }

    pub fn is_neutral(self) -> bool {
        let s = self.sanitized();
        s.throttle == 0.0 && s.steering == 0.0
    }
}

fn clamp_deadzone(val: f32, deadzone: f32) -> f32 {
    if !val.is_finite() {
        return 0.0;
    }
    let clamped = val.clamp(-1.0, 1.0);
    if clamped.abs() < deadzone {
        0.0
    } else {
        clamped
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncodedFrame {
    pub company_id: u16,
    pub bytes: Vec<u8>,
    pub hex: String,
    pub sequence: u8,
    pub is_neutral: bool,
}

pub fn format_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for (idx, b) in bytes.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02X}");
    }
    out
}

pub fn parse_hex_bytes(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ':' && *c != '-' && *c != ',')
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if !cleaned.len().is_multiple_of(2) {
        return Err("Hex payload must contain an even number of hex digits".to_string());
    }
    let mut out = Vec::with_capacity(cleaned.len() / 2);
    for pair in cleaned.as_bytes().as_chunks::<2>().0 {
        let s = std::str::from_utf8(pair).map_err(|_| "Invalid UTF-8 in hex string".to_string())?;
        let val = u8::from_str_radix(s, 16)
            .map_err(|_| format!("Invalid hex byte '{s}'"))?;
        out.push(val);
    }
    Ok(out)
}
