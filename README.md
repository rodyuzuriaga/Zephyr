<p align="center">
    <a href="https://github.com/rodyuzuriaga/Zephyr" target="_blank">
        <img width="84" src="./ui/public/zephyr.svg" alt="Zephyr Logo">
    </a>
</p>

<h1 align="center">Zephyr</h1>

<p align="center">
    Open source universal BLE controller for CaDA and Double Eagle RC vehicles built with Rust, Tauri v2, and native Android BLE.
</p>

<p align="center">
    <a href="https://github.com/rodyuzuriaga/Zephyr/releases"><img src="https://img.shields.io/github/v/release/rodyuzuriaga/Zephyr?color=991b1b&include_prereleases&label=release&style=flat-square" alt="Release"></a>
    &nbsp;
    <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/rust-2024%20edition-dca282?style=flat-square" alt="Rust"></a>
    &nbsp;
    <a href="https://v2.tauri.app"><img src="https://img.shields.io/badge/tauri-v2-47b3d9?style=flat-square" alt="Tauri v2"></a>
    &nbsp;
    <a href="https://github.com/rodyuzuriaga/Zephyr/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/rodyuzuriaga/Zephyr/ci.yml?branch=main&style=flat-square&label=ci" alt="CI Status"></a>
    &nbsp;
    <a href="./LICENSE"><img src="https://img.shields.io/badge/license-MIT-f5efe6?style=flat-square" alt="MIT License"></a>
</p>

<br>

## Overview

Zephyr replaces legacy manufacturer apps for CaDA and Double Eagle Bluetooth RC cars (such as the CaDA Z-Wind `C51082W` and compatible RaceCar chassis) with a lightweight native Android controller. Many official companion apps stall on modern Android releases due to deprecated scanner calls, missing runtime permissions, or GATT assumptions against hardware that communicates strictly over BLE advertising.

Zephyr implements both hardware protocol revisions in pure Rust, pairs automatically in the background without model pickers, and drives the Android BLE radio through a hardware paced, latest wins advertising slot that avoids HCI queue saturation and thermal throttling.

## Architecture

| Layer | Crate / Module | Responsibility |
| :--- | :--- | :--- |
| Protocol | `crates/zephyr-protocol` | Bit exact CaDA Rev1 (nibble swap cipher, `SWITCH_SHEET`, XN297L framing, CRC16, channel 38 whitening) and Rev2 (plain 16 byte manufacturer frames, checksum, sequence counter), plus beacon parsing and anti brownout power budgeting. |
| Engine | `crates/zephyr-engine` | Event driven state machine managing automatic Rev1 and Rev2 pairing, discrete state deduplication, neutral bursts, emergency stop, and clean vehicle switching. |
| Native BLE | `src-tauri/android-plugin` | Lock free Android `BluetoothLeAdvertiser` transport with 110 ms RF airtime pacing, single atomic overwrite slot, urgent stop preemption, and low power reboot watcher. |
| Interface | `ui` | Landscape mobile cockpit in React 19, TypeScript, and Tailwind CSS with discrete multitouch controls and hysteresis snapped tilt mode. |

See [docs/PROTOCOL.md](./docs/PROTOCOL.md) for byte layouts, whitening parameters, and packet structure.

## Key Engineering Details

1. **Zero GATT dependency**: CaDA RaceCar receivers communicate exclusively through BLE Manufacturer Specific Data (`AD Type 0xFF`) under Company ID `0xC200`. Zephyr never opens GATT connections against advertising receivers.
2. **Automatic dual revision pairing**: On launch, Zephyr broadcasts the Rev1 discovery frame while scanning for both `0xFFF0` (Rev1 PanChip) and `0x11AA` (Rev2 HuiSheng) beacons. Powering on the car locks the session automatically.
3. **Latest wins RF pacing**: BLE `INTERVAL_MIN` is 100 ms. Updating `AdvertisingData` faster than one air interval aborts broadcasts before channel 38 transmits. Zephyr enforces a 110 ms minimum airtime window with a single atomic slot so stale inputs are discarded instead of queued, while stop and neutral transitions preempt immediately.
4. **Brownout recovery**: When simultaneous full throttle and full lock steering trigger a battery voltage sag reboot on 3xAA chassis, the low power passive scanner detects the car's unpaired beacon and reestablishes the link automatically.

## Installation

Download the signed ARM64 APK from the [Releases](https://github.com/rodyuzuriaga/Zephyr/releases) page and install it on Android 7.0+ (API 24+, target SDK 34).

1. Turn off the physical 2.4 GHz handheld remote.
2. Enable Bluetooth and Location on your phone and grant Nearby Devices and Location permissions.
3. Open Zephyr and slide the red power switch on the car to ON.

## Building from Source

### Prerequisites

* Rust toolchain (Edition 2024) with `aarch64-linux-android` target
* Node.js 20+
* Android SDK (API 34 and 36), Build Tools 34.0.0, and NDK 27

### Verification

```bash
cd ui && npm ci && npm run build
cd ..
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### Android Release Build

```bash
cargo build --release --target aarch64-linux-android --manifest-path src-tauri/Cargo.toml
```

Copy `target/aarch64-linux-android/release/libzephyr_lib.so` into `src-tauri/gen/android/app/src/main/jniLibs/arm64-v8a/`, run `./gradlew assembleArm64Release -x rustBuildArm64Release`, then align with `zipalign -f -p 4` and sign with `apksigner`.

## License

MIT License. See [LICENSE](./LICENSE) for details.
