import { type PointerEvent } from "react";
import {
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  FlipHorizontal2,
  Lightbulb,
  OctagonX,
} from "lucide-react";
import type { ControlState, SpeedTier } from "../types/zephyr";

interface DualCockpitProps {
  control: ControlState;
  invertSteering: boolean;
  paired: boolean;
  radioLive: boolean;
  onSetAxis: (axis: "throttle" | "steering", value: -1 | 0 | 1) => void;
  onDiscreteControl: (patch: Partial<ControlState>) => void;
  onToggleEstop: () => void;
  onToggleInvertSteering: () => void;
}

const SPEED_TIERS: { id: SpeedTier; label: string }[] = [
  { id: "low", label: "Suave" },
  { id: "medium", label: "Normal" },
  { id: "high", label: "Turbo" },
];

export function DualCockpit({
  control,
  invertSteering,
  paired,
  radioLive,
  onSetAxis,
  onDiscreteControl,
  onToggleEstop,
  onToggleInvertSteering,
}: DualCockpitProps) {
  const visualSteer = invertSteering ? -control.steering : control.steering;
  const fwdActive = !control.estop && control.throttle > 0.5;
  const revActive = !control.estop && control.throttle < -0.5;
  const leftActive = !control.estop && visualSteer < -0.5;
  const rightActive = !control.estop && visualSteer > 0.5;

  const statusText = control.estop
    ? "FRENO"
    : fwdActive && leftActive
      ? "ADELANTE · IZQ"
      : fwdActive && rightActive
        ? "ADELANTE · DER"
        : revActive && leftActive
          ? "REVERSA · IZQ"
          : revActive && rightActive
            ? "REVERSA · DER"
            : fwdActive
              ? "ADELANTE"
              : revActive
                ? "REVERSA"
                : leftActive
                  ? "IZQUIERDA"
                  : rightActive
                    ? "DERECHA"
                    : !paired
                      ? "BUSCANDO AUTO"
                      : !radioLive
                        ? "RECONECTANDO"
                        : "LISTO";

  const subText = control.estop
    ? "Toca para continuar"
    : !paired
      ? "Enciende el interruptor rojo"
      : !radioLive
        ? "Verificando señal"
        : "Toca los botones para conducir";

  const pressThrottle = (val: -1 | 1) => (e: PointerEvent<HTMLButtonElement>) => {
    e.preventDefault();
    if (control.estop) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    onSetAxis("throttle", val);
  };

  const releaseThrottle = (e: PointerEvent<HTMLButtonElement>) => {
    e.preventDefault();
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    onSetAxis("throttle", 0);
  };

  const pressSteer = (visualVal: -1 | 1) => (e: PointerEvent<HTMLButtonElement>) => {
    e.preventDefault();
    if (control.estop) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    onSetAxis("steering", invertSteering ? (-visualVal as -1 | 1) : visualVal);
  };

  const releaseSteer = (e: PointerEvent<HTMLButtonElement>) => {
    e.preventDefault();
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    onSetAxis("steering", 0);
  };

  return (
    <div
      className="flex-1 min-h-0 grid grid-cols-[1fr_minmax(210px,1.05fr)_1fr] items-center gap-3 pb-4"
      style={{
        paddingLeft: "max(18px, env(safe-area-inset-left))",
        paddingRight: "max(18px, env(safe-area-inset-right))",
      }}
    >
      {/* LEFT: Simple 2-button Vertical Throttle (Adelante / Reversa) */}
      <div className="flex flex-col items-center justify-center gap-3.5 h-full">
        <button
          type="button"
          onPointerDown={pressThrottle(1)}
          onPointerUp={releaseThrottle}
          onPointerCancel={releaseThrottle}
          className={`w-28 h-24 sm:w-32 sm:h-26 rounded-3xl flex flex-col items-center justify-center gap-1 touch-none select-none transition-transform active:scale-95 ${
            fwdActive
              ? "bg-[#991b1b] text-[#f5efe6] shadow-[0_10px_30px_rgba(153,27,27,0.55)]"
              : "glass-track text-[#f5efe6]"
          }`}
          aria-label="Adelante"
        >
          <ChevronUp className="w-8 h-8 stroke-[2.2]" />
          <span className="text-[10.5px] font-semibold tracking-[0.16em] uppercase opacity-90">
            Adelante
          </span>
        </button>

        <button
          type="button"
          onPointerDown={pressThrottle(-1)}
          onPointerUp={releaseThrottle}
          onPointerCancel={releaseThrottle}
          className={`w-28 h-24 sm:w-32 sm:h-26 rounded-3xl flex flex-col items-center justify-center gap-1 touch-none select-none transition-transform active:scale-95 ${
            revActive
              ? "bg-[#991b1b] text-[#f5efe6] shadow-[0_10px_30px_rgba(153,27,27,0.55)]"
              : "glass-track text-[#f5efe6]"
          }`}
          aria-label="Reversa"
        >
          <span className="text-[10.5px] font-semibold tracking-[0.16em] uppercase opacity-90">
            Reversa
          </span>
          <ChevronDown className="w-8 h-8 stroke-[2.2]" />
        </button>
      </div>

      {/* CENTER: Clean state readout + Speed selector + 3 essential buttons */}
      <div className="flex flex-col items-center justify-between h-full py-3 min-w-0">
        <div className="flex flex-col items-center gap-3 mt-1">
          <div className="text-center">
            <div className="text-[22px] sm:text-[26px] font-semibold tracking-[0.08em] text-[#f5efe6] leading-tight">
              {statusText}
            </div>
            <div className="text-[11px] text-[#8a8380] mt-1.5">{subText}</div>
          </div>

          <div className="h-8 p-0.5 rounded-full glass-pill flex items-center gap-0.5">
            {SPEED_TIERS.map((tier) => (
              <button
                key={tier.id}
                type="button"
                onClick={() => onDiscreteControl({ speed_tier: tier.id })}
                className={`h-7 px-3 rounded-full text-[10.5px] font-medium transition-colors ${
                  control.speed_tier === tier.id
                    ? "bg-[#f5efe6] text-[#050507] font-semibold"
                    : "text-[#8a8380] hover:text-[#f5efe6]"
                }`}
              >
                {tier.label}
              </button>
            ))}
          </div>
        </div>

        <div className="flex items-center justify-center gap-3.5 pb-1">
          <GlassOrb
            active={control.lights}
            label="Luces"
            onClick={() => onDiscreteControl({ lights: !control.lights })}
          >
            <Lightbulb className="w-4 h-4" />
          </GlassOrb>

          <button
            type="button"
            onClick={onToggleEstop}
            className={`w-15 h-15 rounded-full flex flex-col items-center justify-center transition-transform active:scale-90 ${
              control.estop
                ? "bg-[#f5efe6] text-[#050507]"
                : "bg-[#991b1b] text-[#f5efe6] shadow-[0_8px_24px_rgba(153,27,27,0.45)]"
            }`}
            aria-label="Freno inmediato"
          >
            <OctagonX className="w-5 h-5" />
            <span className="text-[8px] font-bold tracking-wider uppercase mt-0.5">
              {control.estop ? "SEGUIR" : "FRENO"}
            </span>
          </button>

          <GlassOrb
            active={invertSteering}
            label="Giro"
            onClick={onToggleInvertSteering}
          >
            <FlipHorizontal2 className="w-4 h-4" />
          </GlassOrb>
        </div>
      </div>

      {/* RIGHT: Simple 2-button Horizontal Steering (Izquierda / Derecha) */}
      <div className="flex items-center justify-center gap-3.5 h-full">
        <button
          type="button"
          onPointerDown={pressSteer(-1)}
          onPointerUp={releaseSteer}
          onPointerCancel={releaseSteer}
          className={`w-24 h-28 sm:w-26 sm:h-32 rounded-3xl flex flex-col items-center justify-center gap-1 touch-none select-none transition-transform active:scale-95 ${
            leftActive
              ? "bg-[#991b1b] text-[#f5efe6] shadow-[0_10px_30px_rgba(153,27,27,0.55)]"
              : "glass-track text-[#f5efe6]"
          }`}
          aria-label="Izquierda"
        >
          <ChevronLeft className="w-8 h-8 stroke-[2.2]" />
          <span className="text-[10.5px] font-semibold tracking-[0.16em] uppercase opacity-90">
            Izq
          </span>
        </button>

        <button
          type="button"
          onPointerDown={pressSteer(1)}
          onPointerUp={releaseSteer}
          onPointerCancel={releaseSteer}
          className={`w-24 h-28 sm:w-26 sm:h-32 rounded-3xl flex flex-col items-center justify-center gap-1 touch-none select-none transition-transform active:scale-95 ${
            rightActive
              ? "bg-[#991b1b] text-[#f5efe6] shadow-[0_10px_30px_rgba(153,27,27,0.55)]"
              : "glass-track text-[#f5efe6]"
          }`}
          aria-label="Derecha"
        >
          <ChevronRight className="w-8 h-8 stroke-[2.2]" />
          <span className="text-[10.5px] font-semibold tracking-[0.16em] uppercase opacity-90">
            Der
          </span>
        </button>
      </div>
    </div>
  );
}

function GlassOrb({
  active,
  label,
  onClick,
  children,
}: {
  active: boolean;
  label: string;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={`w-12 h-12 rounded-full flex flex-col items-center justify-center transition-transform active:scale-90 ${
        active ? "bg-[#f5efe6] text-[#050507]" : "glass-pill text-[#e7dec8]"
      }`}
    >
      {children}
      <span className="text-[7.5px] font-semibold tracking-wide uppercase mt-0.5 leading-none">
        {label}
      </span>
    </button>
  );
}
