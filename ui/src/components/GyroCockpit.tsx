import { useEffect, useRef, useState, type PointerEvent } from "react";
import {
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  Crosshair,
  OctagonX,
} from "lucide-react";
import type { ControlState } from "../types/zephyr";

interface GyroCockpitProps {
  control: ControlState;
  invertSteering: boolean;
  onSetDiscreteAxes: (throttle: -1 | 0 | 1, steering: -1 | 0 | 1) => void;
  onToggleEstop: () => void;
  onNeutralBurst: () => void;
}

// Hysteresis thresholds to prevent jitter and radio spam when tilting.
const ACTIVATE_TH = 0.34;
const RELEASE_TH = 0.18;

function snapWithHysteresis(val: number, prev: -1 | 0 | 1): -1 | 0 | 1 {
  if (prev === 1) return val < RELEASE_TH ? (val < -ACTIVATE_TH ? -1 : 0) : 1;
  if (prev === -1) return val > -RELEASE_TH ? (val > ACTIVATE_TH ? 1 : 0) : -1;
  if (val > ACTIVATE_TH) return 1;
  if (val < -ACTIVATE_TH) return -1;
  return 0;
}

export function GyroCockpit({
  control,
  invertSteering,
  onSetDiscreteAxes,
  onToggleEstop,
  onNeutralBurst,
}: GyroCockpitProps) {
  const padRef = useRef<HTMLDivElement>(null);
  const pointerId = useRef<number | null>(null);
  const [sensorActive, setSensorActive] = useState(false);
  const zeroRef = useRef({ beta: 0, gamma: 0, initialized: false });
  const lastDiscreteRef = useRef<{ t: -1 | 0 | 1; s: -1 | 0 | 1 }>({ t: 0, s: 0 });

  const emitIfChanged = (t: -1 | 0 | 1, s: -1 | 0 | 1) => {
    if (t === lastDiscreteRef.current.t && s === lastDiscreteRef.current.s) return;
    lastDiscreteRef.current = { t, s };
    onSetDiscreteAxes(t, s);
  };

  useEffect(() => {
    if (!sensorActive) {
      if (lastDiscreteRef.current.t !== 0 || lastDiscreteRef.current.s !== 0) {
        lastDiscreteRef.current = { t: 0, s: 0 };
        onNeutralBurst();
      }
      return;
    }

    const onOrientation = (ev: DeviceOrientationEvent) => {
      if (control.estop) return;
      const beta = ev.beta ?? 0;
      const gamma = ev.gamma ?? 0;
      if (!zeroRef.current.initialized) {
        zeroRef.current = { beta, gamma, initialized: true };
        return;
      }

      // Landscape tilt: beta controls left/right steering, gamma controls forward/reverse pitch.
      const screenAngle =
        typeof window.screen?.orientation?.angle === "number"
          ? window.screen.orientation.angle
          : 90;
      const flip = screenAngle === 270 ? -1 : 1;

      const normSteer = ((beta - zeroRef.current.beta) / 26) * flip;
      const normThr = (-(gamma - zeroRef.current.gamma) / 24) * flip;

      const nextT = snapWithHysteresis(normThr, lastDiscreteRef.current.t);
      const rawS = snapWithHysteresis(normSteer, lastDiscreteRef.current.s);
      const nextS = (invertSteering ? -rawS : rawS) as -1 | 0 | 1;

      emitIfChanged(nextT, nextS);
    };

    window.addEventListener("deviceorientation", onOrientation);
    return () => window.removeEventListener("deviceorientation", onOrientation);
  }, [sensorActive, control.estop, invertSteering, onNeutralBurst]);

  const applyPadPointer = (clientX: number, clientY: number) => {
    const r = padRef.current?.getBoundingClientRect();
    if (!r || r.width === 0 || r.height === 0) return;
    const nx = ((clientX - r.left) / r.width) * 2 - 1;
    const ny = 1 - ((clientY - r.top) / r.height) * 2;

    const nextT = snapWithHysteresis(ny, lastDiscreteRef.current.t);
    const rawS = snapWithHysteresis(nx, lastDiscreteRef.current.s);
    const nextS = (invertSteering ? -rawS : rawS) as -1 | 0 | 1;
    emitIfChanged(nextT, nextS);
  };

  const onDown = (e: PointerEvent<HTMLDivElement>) => {
    if (control.estop) return;
    pointerId.current = e.pointerId;
    e.currentTarget.setPointerCapture(e.pointerId);
    applyPadPointer(e.clientX, e.clientY);
  };

  const onMove = (e: PointerEvent<HTMLDivElement>) => {
    if (pointerId.current !== e.pointerId || control.estop) return;
    applyPadPointer(e.clientX, e.clientY);
  };

  const onUp = (e: PointerEvent<HTMLDivElement>) => {
    if (pointerId.current !== e.pointerId) return;
    pointerId.current = null;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    lastDiscreteRef.current = { t: 0, s: 0 };
    onNeutralBurst();
  };

  const visualSteer = invertSteering ? -control.steering : control.steering;
  const dotX = visualSteer * 64;
  const dotY = -control.throttle * 64;

  const dirLabel = control.estop
    ? "FRENO"
    : control.throttle > 0.5
      ? visualSteer < -0.5
        ? "ADELANTE · IZQ"
        : visualSteer > 0.5
          ? "ADELANTE · DER"
          : "ADELANTE"
      : control.throttle < -0.5
        ? visualSteer < -0.5
          ? "REVERSA · IZQ"
          : visualSteer > 0.5
            ? "REVERSA · DER"
            : "REVERSA"
        : visualSteer < -0.5
          ? "IZQUIERDA"
          : visualSteer > 0.5
            ? "DERECHA"
            : sensorActive
              ? "INCLINA EL CELULAR"
              : "TOCA O ACTIVA SENSOR";

  return (
    <div className="flex-1 min-h-0 flex items-center justify-center gap-8 px-6 pb-3">
      {/* Left status label */}
      <div className="hidden sm:flex flex-col items-end w-36 text-right">
        <span className="text-[10px] tracking-[0.18em] text-[#7a7470] uppercase">
          Direccion
        </span>
        <span className="text-[16px] font-semibold text-[#f5efe6] mt-1">
          {dirLabel}
        </span>
      </div>

      {/* Center frosted-glass 4-way radar pad */}
      <div
        ref={padRef}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
        className="relative w-[228px] h-[228px] sm:w-[250px] sm:h-[250px] rounded-full glass-track flex items-center justify-center touch-none select-none"
      >
        <div className="absolute inset-x-8 top-1/2 h-px bg-white/[0.08]" />
        <div className="absolute inset-y-8 left-1/2 w-px bg-white/[0.08]" />

        <ChevronUp
          className={`absolute top-4 w-5 h-5 transition-colors ${
            control.throttle > 0.5 ? "text-[#dc2626]" : "text-white/20"
          }`}
        />
        <ChevronDown
          className={`absolute bottom-4 w-5 h-5 transition-colors ${
            control.throttle < -0.5 ? "text-[#dc2626]" : "text-white/20"
          }`}
        />
        <ChevronLeft
          className={`absolute left-4 w-5 h-5 transition-colors ${
            visualSteer < -0.5 ? "text-[#dc2626]" : "text-white/20"
          }`}
        />
        <ChevronRight
          className={`absolute right-4 w-5 h-5 transition-colors ${
            visualSteer > 0.5 ? "text-[#dc2626]" : "text-white/20"
          }`}
        />

        <div
          className="relative z-10 w-14 h-14 rounded-full glass-knob flex items-center justify-center transition-transform duration-100"
          style={{ transform: `translate3d(${dotX}px, ${dotY}px, 0)` }}
        >
          <div
            className={`w-3.5 h-3.5 rounded-full transition-colors ${
              control.throttle !== 0 || visualSteer !== 0
                ? "bg-[#dc2626]"
                : "bg-[#f5efe6]/70"
            }`}
          />
        </div>
      </div>

      {/* Right controls */}
      <div className="flex flex-col items-center gap-3.5 w-28">
        <button
          type="button"
          onClick={() => {
            zeroRef.current.initialized = false;
            setSensorActive((v) => !v);
          }}
          className={`w-14 h-14 rounded-full flex flex-col items-center justify-center transition-transform active:scale-90 ${
            sensorActive
              ? "bg-[#f5efe6] text-[#050507]"
              : "glass-pill text-[#f5efe6]"
          }`}
        >
          <Crosshair className="w-5 h-5" />
          <span className="text-[8px] font-semibold uppercase mt-0.5">
            {sensorActive ? "Activo" : "Sensor"}
          </span>
        </button>

        <button
          type="button"
          onClick={onToggleEstop}
          className={`w-14 h-14 rounded-full flex flex-col items-center justify-center transition-transform active:scale-90 ${
            control.estop
              ? "bg-[#f5efe6] text-[#050507]"
              : "bg-[#991b1b] text-[#f5efe6] shadow-[0_8px_24px_rgba(153,27,27,0.45)]"
          }`}
        >
          <OctagonX className="w-5 h-5" />
          <span className="text-[8px] font-bold uppercase mt-0.5">
            {control.estop ? "ON" : "FRENO"}
          </span>
        </button>
      </div>
    </div>
  );
}
