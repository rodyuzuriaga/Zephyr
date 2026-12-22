import type {
  RadioErrorEntry,
  RadioHardwareStatus,
  ScannedBeacon,
} from "../types/zephyr";

interface ZephyrNativeBridge {
  isAndroid(): boolean;
  isAdvertisingActive(): boolean;
  getHardwareStatusJson(): string;
  requestPermissions(): void;
  sendAdvertise(companyId: number, hexPayload: string): boolean;
  sendAdvertiseUrgent(companyId: number, hexPayload: string): boolean;
  stopAdvertise(): void;
  connectGatt(address: string, serviceUuid: string, writeCharUuid: string): boolean;
  writeGatt(hexPayload: string): boolean;
  disconnectGatt(): void;
  startScan(): boolean;
  startScanLowPower(): boolean;
  stopScan(): void;
  drainBeaconsJson(): string;
  drainErrorsJson(): string;
}

declare global {
  interface Window {
    ZephyrNative?: ZephyrNativeBridge;
  }
}

export const androidBle = {
  isAvailable(): boolean {
    return typeof window !== "undefined" && Boolean(window.ZephyrNative?.isAndroid());
  },

  isAdvertisingActive(): boolean {
    return window.ZephyrNative?.isAdvertisingActive() ?? false;
  },

  getHardwareStatus(): RadioHardwareStatus | null {
    const bridge = window.ZephyrNative;
    if (!bridge) return null;
    try {
      return JSON.parse(bridge.getHardwareStatusJson()) as RadioHardwareStatus;
    } catch {
      return null;
    }
  },

  requestPermissions(): void {
    window.ZephyrNative?.requestPermissions();
  },

  sendAdvertise(companyId: number, hexPayload: string): boolean {
    return window.ZephyrNative?.sendAdvertise(companyId, hexPayload) ?? false;
  },

  sendAdvertiseUrgent(companyId: number, hexPayload: string): boolean {
    return (
      window.ZephyrNative?.sendAdvertiseUrgent(companyId, hexPayload) ??
      window.ZephyrNative?.sendAdvertise(companyId, hexPayload) ??
      false
    );
  },

  stopAdvertise(): void {
    window.ZephyrNative?.stopAdvertise();
  },

  connectGatt(address: string, serviceUuid: string, writeCharUuid: string): boolean {
    return window.ZephyrNative?.connectGatt(address, serviceUuid, writeCharUuid) ?? false;
  },

  writeGatt(hexPayload: string): boolean {
    return window.ZephyrNative?.writeGatt(hexPayload) ?? false;
  },

  disconnectGatt(): void {
    window.ZephyrNative?.disconnectGatt();
  },

  startScan(): boolean {
    return window.ZephyrNative?.startScan() ?? false;
  },

  startScanLowPower(): boolean {
    return (
      window.ZephyrNative?.startScanLowPower() ??
      window.ZephyrNative?.startScan() ??
      false
    );
  },

  stopScan(): void {
    window.ZephyrNative?.stopScan();
  },

  drainBeacons(): ScannedBeacon[] {
    const bridge = window.ZephyrNative;
    if (!bridge) return [];
    try {
      return JSON.parse(bridge.drainBeaconsJson()) as ScannedBeacon[];
    } catch {
      return [];
    }
  },

  drainErrors(): RadioErrorEntry[] {
    const bridge = window.ZephyrNative;
    if (!bridge) return [];
    try {
      return JSON.parse(bridge.drainErrorsJson()) as RadioErrorEntry[];
    } catch {
      return [];
    }
  },
};
