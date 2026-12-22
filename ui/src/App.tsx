import { useCallback, useEffect, useRef, useState } from "react";
import { androidBle } from "./api/androidBle";
import { zephyrApi } from "./api/zephyr";
import { DualCockpit } from "./components/DualCockpit";
import { GyroCockpit } from "./components/GyroCockpit";
import { SettingsSheet } from "./components/SettingsSheet";
import { TopDock, type DriveMode } from "./components/TopDock";
import type { ControlState, DiagnosticsSnapshot } from "./types/zephyr";

const DEFAULT_CONTROL: ControlState = {
  throttle: 0,
  steering: 0,
  speed_tier: "high",
  lights: false,
  estop: false,
};

export default function App() {
  const [diagnostics, setDiagnostics] = useState<DiagnosticsSnapshot | null>(null);
  const [radioLive, setRadioLive] = useState<boolean>(true);
  const [control, setControl] = useState<ControlState>(DEFAULT_CONTROL);
  const [driveMode, setDriveMode] = useState<DriveMode>("dual");
  const [invertSteering, setInvertSteering] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const controlRef = useRef<ControlState>(DEFAULT_CONTROL);
  const startedRadioRef = useRef<boolean>(false);
  const lastFrameSentRef = useRef<string>("");
  const pairedRef = useRef<boolean>(false);

  const ipcInFlightRef = useRef<boolean>(false);
  const dirtyPendingRef = useRef<boolean>(false);

  const pushRawFrame = useCallback((companyId: number, hex: string, urgent: boolean) => {
    if (!androidBle.isAvailable() || !hex) return;
    const key = `${companyId}:${hex}`;
    if (!urgent && key === lastFrameSentRef.current && androidBle.isAdvertisingActive()) {
      return;
    }
    lastFrameSentRef.current = key;
    if (urgent) {
      androidBle.sendAdvertiseUrgent(companyId, hex);
    } else {
      androidBle.sendAdvertise(companyId, hex);
    }
  }, []);

  const applySnapshot = useCallback(
    (snap: DiagnosticsSnapshot, urgent = false) => {
      pairedRef.current = snap.paired;
      if (androidBle.isAvailable()) {
        const hw = androidBle.getHardwareStatus();
        androidBle.drainErrors();
        if (snap.tx_active && snap.last_frame_hex) {
          pushRawFrame(snap.last_company_id, snap.last_frame_hex, urgent);
        }
        setRadioLive(androidBle.isAdvertisingActive() && (hw?.bluetooth_enabled ?? false));
        setDiagnostics({
          ...snap,
          hardware: hw ?? snap.hardware,
        });
      } else {
        setRadioLive(snap.tx_active);
        setDiagnostics(snap);
      }
    },
    [pushRawFrame]
  );

  const ensureAutoLinkRunning = useCallback(async () => {
    if (androidBle.isAvailable()) {
      const hw = androidBle.getHardwareStatus();
      if (!hw || !hw.bluetooth_enabled || !hw.permissions_granted) {
        setRadioLive(false);
        return;
      }
      if (pairedRef.current) {
        androidBle.startScanLowPower();
      } else {
        androidBle.startScan();
      }
    }
    if (!startedRadioRef.current) {
      startedRadioRef.current = true;
      try {
        const started = await zephyrApi.startTx();
        applySnapshot(started);
      } catch {
        startedRadioRef.current = false;
      }
    }
  }, [applySnapshot]);

  // Single-slot latest-wins IPC pump for discrete button transitions (1 packet per click).
  const pumpDiscreteIpc = useCallback(() => {
    if (ipcInFlightRef.current || !dirtyPendingRef.current) return;
    dirtyPendingRef.current = false;
    ipcInFlightRef.current = true;

    const snapshot = { ...controlRef.current };
    const isNeutral = snapshot.throttle === 0 && snapshot.steering === 0;

    void zephyrApi
      .pushControlFast(snapshot)
      .then((res) => {
        if (res) {
          pushRawFrame(res[0], res[1], isNeutral || snapshot.estop);
        }
      })
      .catch(() => {})
      .finally(() => {
        ipcInFlightRef.current = false;
        if (dirtyPendingRef.current) {
          pumpDiscreteIpc();
        }
      });
  }, [pushRawFrame]);

  const handleSetAxis = useCallback(
    (axis: "throttle" | "steering", value: -1 | 0 | 1) => {
      if (controlRef.current[axis] === value) return;
      const next = { ...controlRef.current, [axis]: value };
      controlRef.current = next;
      setControl(next);
      dirtyPendingRef.current = true;
      pumpDiscreteIpc();
    },
    [pumpDiscreteIpc]
  );

  const handleSetDiscreteAxes = useCallback(
    (throttle: -1 | 0 | 1, steering: -1 | 0 | 1) => {
      if (
        controlRef.current.throttle === throttle &&
        controlRef.current.steering === steering
      ) {
        return;
      }
      const next = { ...controlRef.current, throttle, steering };
      controlRef.current = next;
      setControl(next);
      dirtyPendingRef.current = true;
      pumpDiscreteIpc();
    },
    [pumpDiscreteIpc]
  );

  const handleDiscreteControl = useCallback(
    (patch: Partial<ControlState>) => {
      const next = { ...controlRef.current, ...patch };
      controlRef.current = next;
      setControl(next);
      dirtyPendingRef.current = true;
      pumpDiscreteIpc();
    },
    [pumpDiscreteIpc]
  );

  const handleNeutralBurst = useCallback(() => {
    const next: ControlState = {
      ...controlRef.current,
      throttle: 0,
      steering: 0,
    };
    controlRef.current = next;
    setControl(next);
    dirtyPendingRef.current = true;
    pumpDiscreteIpc();
  }, [pumpDiscreteIpc]);

  const handleToggleEstop = useCallback(() => {
    const nextActive = !controlRef.current.estop;
    const next: ControlState = {
      ...controlRef.current,
      throttle: 0,
      steering: 0,
      estop: nextActive,
    };
    controlRef.current = next;
    setControl(next);
    void zephyrApi
      .setEstop(nextActive)
      .then((snap) => applySnapshot(snap, true))
      .catch(() => {});
  }, [applySnapshot]);

  // Adaptive low-heat polling: 500ms while searching, 2000ms once paired.
  useEffect(() => {
    let cancelled = false;
    let timerId: number | null = null;

    const poll = async () => {
      if (cancelled) return;
      try {
        await ensureAutoLinkRunning();

        if (androidBle.isAvailable()) {
          const beacons = androidBle.drainBeacons();
          for (const b of beacons) {
            if (b.company_id === 0xfff0 || b.company_id === 0x11aa) {
              const wasPaired = pairedRef.current;
              const updated = await zephyrApi.ingestBeacon(
                b.company_id,
                b.raw_hex,
                b.name,
                b.address,
                b.rssi
              );
              applySnapshot(updated, true);
              if (updated.paired && !wasPaired) {
                androidBle.startScanLowPower();
              }
              if (updated.paired) {
                break;
              }
            }
          }
        }

        const snap = await zephyrApi.getDiagnostics();
        if (!cancelled) {
          applySnapshot(snap, false);
        }
      } catch {
        // Keep UI responsive
      }
      if (!cancelled) {
        timerId = window.setTimeout(() => void poll(), pairedRef.current ? 2000 : 500);
      }
    };

    void poll();
    return () => {
      cancelled = true;
      if (timerId !== null) window.clearTimeout(timerId);
    };
  }, [ensureAutoLinkRunning, applySnapshot]);

  useEffect(() => {
    const onBlur = () => handleNeutralBurst();
    const onVisibility = () => {
      if (document.hidden) {
        handleNeutralBurst();
        if (androidBle.isAvailable()) {
          androidBle.stopAdvertise();
          androidBle.stopScan();
        }
        lastFrameSentRef.current = "";
        startedRadioRef.current = false;
        setRadioLive(false);
      } else {
        void ensureAutoLinkRunning();
      }
    };
    window.addEventListener("blur", onBlur);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("blur", onBlur);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [handleNeutralBurst, ensureAutoLinkRunning]);

  const handleActionStatus = async () => {
    try {
      if (androidBle.isAvailable()) {
        const hw = androidBle.getHardwareStatus();
        if (hw && !hw.permissions_granted) {
          androidBle.requestPermissions();
          return;
        }
        if (hw && !hw.bluetooth_enabled) {
          setSettingsOpen(true);
          return;
        }
      }
      if (diagnostics?.paired && radioLive) {
        setSettingsOpen(true);
        return;
      }
      lastFrameSentRef.current = "";
      startedRadioRef.current = false;
      await ensureAutoLinkRunning();
    } catch {
      // ignore
    }
  };

  const handleRepairVehicle = async () => {
    try {
      setSettingsOpen(false);
      lastFrameSentRef.current = "";
      pairedRef.current = false;
      if (androidBle.isAvailable()) {
        androidBle.stopAdvertise();
        androidBle.stopScan();
      }
      const snap = await zephyrApi.unpairVehicle();
      await new Promise((r) => window.setTimeout(r, 250));
      if (androidBle.isAvailable()) {
        androidBle.startScan();
      }
      applySnapshot(snap, true);
    } catch {
      // ignore
    }
  };

  return (
    <div className="w-[100dvw] h-[100dvh] zephyr-canvas flex flex-col overflow-hidden">
      <TopDock
        driveMode={driveMode}
        diagnostics={diagnostics}
        radioLive={radioLive}
        onChangeDriveMode={setDriveMode}
        onOpenSettings={() => setSettingsOpen(true)}
        onActionStatus={() => void handleActionStatus()}
      />

      <main className="flex-1 min-h-0 flex overflow-hidden relative">
        {driveMode === "dual" ? (
          <DualCockpit
            control={control}
            invertSteering={invertSteering}
            paired={diagnostics?.paired ?? false}
            radioLive={radioLive}
            onSetAxis={handleSetAxis}
            onDiscreteControl={handleDiscreteControl}
            onToggleEstop={handleToggleEstop}
            onToggleInvertSteering={() => setInvertSteering((v) => !v)}
          />
        ) : (
          <GyroCockpit
            control={control}
            invertSteering={invertSteering}
            onSetDiscreteAxes={handleSetDiscreteAxes}
            onToggleEstop={handleToggleEstop}
            onNeutralBurst={handleNeutralBurst}
          />
        )}
      </main>

      <SettingsSheet
        open={settingsOpen}
        diagnostics={diagnostics}
        radioLive={radioLive}
        invertSteering={invertSteering}
        onClose={() => setSettingsOpen(false)}
        onToggleInvertSteering={setInvertSteering}
        onRequestPermissions={() => androidBle.requestPermissions()}
        onRepairVehicle={() => void handleRepairVehicle()}
      />
    </div>
  );
}
