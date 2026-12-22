import { Bluetooth, Check, RefreshCw, ShieldCheck, X } from "lucide-react";
import { Dialog, DialogDescription, DialogTitle, SheetContent } from "./ui/dialog";
import { Switch } from "./ui/switch";
import type { DiagnosticsSnapshot } from "../types/zephyr";

interface SettingsSheetProps {
  open: boolean;
  diagnostics: DiagnosticsSnapshot | null;
  radioLive: boolean;
  invertSteering: boolean;
  onClose: () => void;
  onToggleInvertSteering: (next: boolean) => void;
  onRequestPermissions: () => void;
  onRepairVehicle: () => void;
}

export function SettingsSheet({
  open,
  diagnostics,
  radioLive,
  invertSteering,
  onClose,
  onToggleInvertSteering,
  onRequestPermissions,
  onRepairVehicle,
}: SettingsSheetProps) {
  const hw = diagnostics?.hardware;
  const paired = diagnostics?.paired ?? false;
  const btOn = hw?.bluetooth_enabled ?? true;
  const permsOk = hw?.permissions_granted ?? true;

  return (
    <Dialog open={open} onOpenChange={(v) => !v && onClose()}>
      <SheetContent className="glass-sheet border-l border-white/[0.09]">
        <div className="px-5 py-4 border-b border-white/[0.07] flex items-center justify-between">
          <div>
            <DialogTitle className="text-[13px] font-semibold tracking-[0.16em] text-[#f5efe6] uppercase">
              Ajustes
            </DialogTitle>
            <DialogDescription className="text-[11px] text-[#8a8380] mt-0.5">
              Enlace automatico universal
            </DialogDescription>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Cerrar"
            className="h-8 w-8 rounded-full glass-pill flex items-center justify-center text-[#b5ada9] hover:text-[#f5efe6]"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto px-5 py-5 space-y-4">
          <div className="rounded-2xl glass-pill p-4 space-y-3">
            <div className="flex items-center justify-between">
              <span className="text-[12px] font-medium text-[#f5efe6]">
                {paired && radioLive
                  ? "Auto conectado"
                  : paired
                    ? "Reconectando señal"
                    : "Buscando tu auto"}
              </span>
              <span
                className={`h-2 w-2 rounded-full ${
                  paired && radioLive ? "bg-[#f5efe6]" : "bg-[#dc2626] animate-pulse"
                }`}
              />
            </div>

            {paired ? (
              <>
                <p className="text-[11.5px] text-[#8a8380] leading-relaxed">
                  Vinculado a {diagnostics?.connected_device ?? "tu auto"}. Si quieres usar otro auto, pulsa abajo.
                </p>
                <button
                  type="button"
                  onClick={onRepairVehicle}
                  className="w-full h-10 rounded-xl bg-white/[0.10] hover:bg-white/[0.16] text-[#f5efe6] text-[12px] font-medium flex items-center justify-center gap-2 transition-colors active:scale-[0.99]"
                >
                  <RefreshCw className="w-3.5 h-3.5" />
                  <span>Cambiar de auto</span>
                </button>
              </>
            ) : (
              <div className="space-y-1.5 text-[11.5px] text-[#8a8380] leading-relaxed">
                <p>1. Apaga el mando fisico.</p>
                <p>2. Enciende el interruptor rojo del auto.</p>
                <p>3. Se conectara automaticamente.</p>
              </div>
            )}
          </div>

          <div className="rounded-2xl glass-pill divide-y divide-white/[0.06]">
            <div className="px-4 py-3 flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <Bluetooth className="w-4 h-4 text-[#8a8380]" />
                <span className="text-[12px] text-[#f5efe6]">Bluetooth</span>
              </div>
              <span className="text-[11.5px] font-medium text-[#f5efe6] flex items-center gap-1">
                {btOn ? (
                  <>
                    <Check className="w-3.5 h-3.5" /> Activo
                  </>
                ) : (
                  "Apagado"
                )}
              </span>
            </div>

            <div className="px-4 py-3 flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <ShieldCheck className="w-4 h-4 text-[#8a8380]" />
                <span className="text-[12px] text-[#f5efe6]">Permisos</span>
              </div>
              {permsOk ? (
                <span className="text-[11.5px] font-medium text-[#f5efe6] flex items-center gap-1">
                  <Check className="w-3.5 h-3.5" /> Listo
                </span>
              ) : (
                <button
                  type="button"
                  onClick={onRequestPermissions}
                  className="h-7 px-3 rounded-lg bg-[#f5efe6] text-[#050507] text-[11px] font-semibold"
                >
                  Permitir
                </button>
              )}
            </div>
          </div>

          <div className="rounded-2xl glass-pill px-4 py-3.5 flex items-center justify-between">
            <div>
              <div className="text-[12px] font-medium text-[#f5efe6]">Invertir direccion</div>
              <div className="text-[11px] text-[#8a8380]">Cambia izquierda y derecha</div>
            </div>
            <Switch checked={invertSteering} onCheckedChange={onToggleInvertSteering} />
          </div>
        </div>
      </SheetContent>
    </Dialog>
  );
}
