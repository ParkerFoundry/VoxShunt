import { X, RotateCcw, ShieldCheck, Info } from "lucide-react";
import type { AppConfig, AudioDevice, EngineStatus } from "../types/audio";

interface SettingsModalProps {
  open: boolean;
  config: AppConfig;
  devices: AudioDevice[];
  status: EngineStatus;
  onClose: () => void;
  onSelectVirtualSink: (deviceId: string | null) => void;
  onUpdateSettings: (minimizeToTray: boolean, autoStartEngine: boolean) => void;
  onEmergencyReset: () => void;
}

export function SettingsModal({
  open,
  config,
  devices,
  status,
  onClose,
  onSelectVirtualSink,
  onUpdateSettings,
  onEmergencyReset,
}: SettingsModalProps) {
  if (!open) return null;

  const virtualCandidates = devices.filter((d) => d.is_virtual_candidate);

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-[2px] flex items-center justify-center p-4">
      <div className="panel-industrial w-full max-w-lg rounded-sm overflow-hidden">
        <div className="px-4 py-3 border-b border-[#262b35] flex items-center justify-between">
          <h2 className="text-xs font-bold uppercase tracking-[0.16em] text-[#f0ece3]">
            Conduit Configuration &amp; Diagnostics
          </h2>
          <button
            onClick={onClose}
            className="p-1 text-[#858c9b] hover:text-[#e6e2d8] cursor-pointer"
          >
            <X size={16} />
          </button>
        </div>

        <div className="p-4 flex flex-col gap-4 text-xs">
          {/* Virtual Sink explanation */}
          <div className="panel-well rounded-xs p-3 flex flex-col gap-2">
            <div className="flex items-center gap-2 text-[#f2b84b] font-semibold uppercase tracking-wider text-[11px]">
              <Info size={14} />
              <span>Single Virtual Parking Sink</span>
            </div>
            <p className="text-[#a8aeb9] leading-relaxed">
              VoxShunt supports unlimited audio profiles using just{" "}
              <strong className="text-[#e6e2d8]">one</strong> silent virtual
              playback device. Routed apps are silently parked there while
              Windows Process Loopback captures each app individually, runs its
              profile EQ, and renders to your chosen headphones or speakers.
            </p>
            <p className="text-[#858c9b] leading-relaxed">
              Compatible free, code-signed virtual sinks:{" "}
              <span className="text-[#d8d4ca]">
                VB-Audio Virtual Cable (free), VirtualDrivers/Virtual-Audio-Driver
                (MIT), or Steam Streaming Speakers
              </span>
              .
            </p>
            <div className="pt-1">
              <label className="block font-mono-tech text-[10px] uppercase tracking-wider text-[#7e8594] mb-1">
                Active Virtual Parking Sink ({virtualCandidates.length} detected)
              </label>
              <select
                value={config.virtual_sink_id ?? ""}
                onChange={(e) =>
                  onSelectVirtualSink(e.target.value ? e.target.value : null)
                }
                className="w-full bg-[#15181f] text-xs text-[#e6e2d8] border border-[#2d333f] rounded-xs px-2.5 py-1.5 focus:outline-none focus:border-[#d89b3c]"
              >
                <option value="">-- None Selected --</option>
                {devices.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.name}
                    {d.is_virtual_candidate ? " (Recommended Virtual Sink)" : ""}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {/* Behavior Toggles */}
          <div className="flex flex-col gap-2.5">
            <label className="flex items-center justify-between p-2.5 rounded-xs bg-[#101217] border border-[#232833] cursor-pointer">
              <div>
                <div className="text-[#e6e2d8] font-medium">
                  Minimize to System Tray on Close
                </div>
                <div className="text-[11px] text-[#7c8391]">
                  Keep audio routing active in the background when closing the
                  window.
                </div>
              </div>
              <input
                type="checkbox"
                checked={config.minimize_to_tray}
                onChange={(e) =>
                  onUpdateSettings(e.target.checked, config.auto_start_engine)
                }
                className="accent-[#d89b3c] w-4 h-4"
              />
            </label>

            <label className="flex items-center justify-between p-2.5 rounded-xs bg-[#101217] border border-[#232833] cursor-pointer">
              <div>
                <div className="text-[#e6e2d8] font-medium">
                  Auto-Start Engine on Launch
                </div>
                <div className="text-[11px] text-[#7c8391]">
                  Automatically activate routing rules whenever VoxShunt opens.
                </div>
              </div>
              <input
                type="checkbox"
                checked={config.auto_start_engine}
                onChange={(e) =>
                  onUpdateSettings(config.minimize_to_tray, e.target.checked)
                }
                className="accent-[#d89b3c] w-4 h-4"
              />
            </label>
          </div>

          {/* Safety & Telemetry */}
          <div className="panel-well rounded-xs p-3 flex items-center justify-between gap-3">
            <div>
              <div className="flex items-center gap-1.5 text-[#8fe0ad] font-medium mb-0.5">
                <ShieldCheck size={14} />
                <span>Crash-Safe Routing Restoration</span>
              </div>
              <p className="text-[11px] text-[#848b99]">
                Engine: {status.running ? "ACTIVE" : "STANDBY"} •{" "}
                {status.active_captures} capture(s) • {status.active_renders}{" "}
                output(s). Quitting VoxShunt always restores every app to
                Windows default.
              </p>
            </div>
            <button
              onClick={onEmergencyReset}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-xs bg-[#261416] border border-[#c0392b]/70 text-[#ff9f96] hover:bg-[#36191c] text-[11px] font-semibold uppercase tracking-wider shrink-0 cursor-pointer"
            >
              <RotateCcw size={12} />
              <span>Reset All</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
