# CaDA BLE Advertising Protocol Reference

Zephyr implements both CaDA / Double Eagle BLE advertising revisions (`Rev1` and `Rev2`) directly in `crates/zephyr-protocol/src/cada.rs` without GATT connections.

## Transport Overview

| Parameter | Rev1 (PanChip) | Rev2 (HuiSheng `HSZ_HS`) |
| :--- | :--- | :--- |
| App TX Company ID | `0xC200` | `0xC200` |
| Car Beacon Company ID | `0xFFF0` | `0x11AA` |
| App Payload Length | 24 bytes (XN297L over BLE ch. 38) | 16 bytes (plain manufacturer data) |
| Pairing Model | App broadcasts scan frame (`0x75 0x10`) with 3 byte `AppId`; car echoes `AppId` and 3 byte `device_address` | Car advertises unpaired (`flag = 0x85`) with 2 byte `device_id` and `default_sequence`; app sends connect burst (`0xAA`) then commands (`0xBB`) |
| Channel Mapping | Throttle `clamp(128 - v * 128)`, Steering `clamp(128 + v * 128)`, Lights `bit 0 = front`, `bit 1 = rear` | Same axis scaling; throttle and steering bytes XORed with checksum byte 10 |

## Rev1 RF Encoding Pipeline

1. Construct 16 byte telegram: `[0x75, 0x13, dev[0..3], app[0..3], block[0..8]]`.
2. Encrypt the 8 byte channel block (`rnd_lo, rnd_hi, throttle, steering, lights, 0, 0, 0`) using bit selected nibble swaps from `block[0]`, XOR with `block[1] ^ 0x69`, and 64 entry `SWITCH_SHEET` substitution.
3. Frame with XN297L preamble `71 0F 55`, reversed 3 byte RF address `43 41 52` (`"CAR"`), and CRC16 CCITT (init `0xFFFF`).
4. Scramble address, payload, and CRC with 7 bit LFSR seed `0x3F`.
5. Precompensate BLE advertising channel 38 whitening (`0x26`, Android `headerOffset = 15`) over the PDU so the air transmission matches a native XN297L frame at 2426 MHz.

## Rev2 Packet Layout

```text
[0]     Header: 0xAA (connect) or 0xBB (command)
[1]     0x11
[2]     Product ID (echoed from car beacon byte 0, e.g. 0x11)
[3..4]  Device ID (from car beacon)
[5..6]  App ID (2 bytes)
[7]     Throttle byte XOR checksum
[8]     Steering byte XOR checksum
[9]     Lights bitmask (0x01 front, 0x02 rear)
[10]    Checksum: sum(bytes[0..16] with byte 10 = 0) & 0xFF
[11]    Sequence counter (default_sequence when neutral, incremented while moving)
[12..14] Footer: CC B8 92
[15]    Header high nibble: 0xA0 (connect) or 0xB0 (command)
```

## Verification

All Rev1 encryption vectors, Rev1 XN297L channel 38 frames, Rev2 connect and command frames, and beacon parsers are verified by unit tests in `crates/zephyr-protocol/src/lib.rs`.
