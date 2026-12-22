import { Bluetooth, Check, Compass, Gamepad2, Loader2, SlidersHorizontal, WifiOff } from "lucide-react";
import type { DiagnosticsSnapshot } from "../types/zephyr";

export type DriveMode = "dual" | "gyro";

interface TopDockProps {
  driveMode: DriveMode;
  diagnostics: DiagnosticsSnapshot | null;
  radioLive: boolean;
  onChangeDriveMode: (mode: DriveMode) => void;
  onOpenSettings: () => void;
  onActionStatus: () => void;
}

export function TopDock({
  driveMode,
  diagnostics,
  radioLive,
  onChangeDriveMode,
  onOpenSettings,
  onActionStatus,
}: TopDockProps) {
  const active = diagnostics?.tx_active ?? false;
  const paired = diagnostics?.paired ?? false;
  const btOn = diagnostics?.hardware.bluetooth_enabled ?? true;
  const permsOk = diagnostics?.hardware.permissions_granted ?? true;

  const isTrulyConnected = btOn && permsOk && paired && radioLive;
  const isRadioLost = btOn && permsOk && paired && !radioLive;

  const statusLabel = !btOn
    ? "Activa Bluetooth"
    : !permsOk
      ? "Permitir"
      : isTrulyConnected
        ? "Conectado"
        : isRadioLost
          ? "Reconectando"
          : active
            ? "Buscando auto"
            : "Conectar";

  const statusClass = !btOn || !permsOk
    ? "bg-[#991b1b] text-[#f5efe6]"
    : isTrulyConnected
      ? "bg-[#f5efe6] text-[#050507]"
      : "glass-pill text-[#f5efe6]";

  return (
    <header
      className="h-14 flex items-center justify-between gap-3 shrink-0 relative z-20"
      style={{
        paddingLeft: "max(18px, env(safe-area-inset-left))",
        paddingRight: "max(18px, env(safe-area-inset-right))",
      }}
    >
      <div className="flex items-center gap-2.5 shrink-0">
        <img src="/zephyr.svg" alt="Zephyr" className="w-[20px] h-[20px]" />
        <span className="text-[12px] font-semibold tracking-[0.24em] text-[#f5efe6]/90 uppercase">
          Zephyr
        </span>
      </div>

      <nav className="h-9 p-1 rounded-full glass-pill flex items-center gap-0.5">
        <button
          type="button"
          onClick={() => onChangeDriveMode("dual")}
          className={`h-7 px-3.5 rounded-full flex items-center gap-1.5 text-[11.5px] font-medium transition-all ${
            driveMode === "dual"
              ? "bg-white/[0.14] text-[#f5efe6] shadow-[inset_0_1px_0_rgba(255,255,255,0.18)]"
              : "text-[#8a8380] hover:text-[#f5efe6]"
          }`}
        >
          <Gamepad2 className="w-3.5 h-3.5" />
          <span>Dual</span>
        </button>

        <button
          type="button"
          onClick={() => onChangeDriveMode("gyro")}
          className={`h-7 px-3.5 rounded-full flex items-center gap-1.5 text-[11.5px] font-medium transition-all ${
            driveMode === "gyro"
              ? "bg-white/[0.14] text-[#f5efe6] shadow-[inset_0_1px_0_rgba(255,255,255,0.18)]"
              : "text-[#8a8380] hover:text-[#f5efe6]"
          }`}
        >
          <Compass className="w-3.5 h-3.5" />
          <span>Inclinacion</span>
        </button>
      </nav>

      <div className="flex items-center gap-2 shrink-0">
        <button
          type="button"
          onClick={onActionStatus}
          className={`h-9 px-4 rounded-full text-[11.5px] font-semibold flex items-center gap-1.5 transition-all active:scale-95 ${statusClass}`}
        >
          {!btOn || !permsOk ? (
            <Bluetooth className="w-3.5 h-3.5" />
          ) : isTrulyConnected ? (
            <Check className="w-3.5 h-3.5 stroke-[2.5]" />
          ) : isRadioLost ? (
            <WifiOff className="w-3.5 h-3.5 text-[#dc2626]" />
          ) : active ? (
            <Loader2 className="w-3.5 h-3.5 animate-spin text-[#dc2626]" />
          ) : (
            <Bluetooth className="w-3.5 h-3.5" />
          )}
          <span>{statusLabel}</span>
        </button>

        <button
          type="button"
          onClick={onOpenSettings}
          aria-label="Ajustes"
          className="h-9 w-9 rounded-full glass-pill flex items-center justify-center text-[#b5ada9] hover:text-[#f5efe6] transition-colors active:scale-95"
        >
          <SlidersHorizontal className="w-3.5 h-3.5" />
        </button>
      </div>
    </header>
  );
}
