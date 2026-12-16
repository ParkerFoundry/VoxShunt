import {
  Power,
  RefreshCw,
  RotateCcw,
  Settings,
  AlertTriangle,
  LogOut,
} from "lucide-react";
import type { AudioDevice, EngineStatus } from "../types/audio";
import { VoxEmblem } from "./VoxEmblem";

interface HeaderBarProps {
  devices: AudioDevice[];
  virtualSinkId: string | null;
  status: EngineStatus;
  refreshing: boolean;
  onSelectVirtualSink: (deviceId: string | null) => void;
  onToggleEngine: () => void;
  onRefresh: () => void;
  onEmergencyReset: () => void;
  onOpenSettings: () => void;
  onQuitApp: () => void;
}

export function HeaderBar({
  devices,
  virtualSinkId,
  status,
  refreshing,
  onSelectVirtualSink,
  onToggleEngine,
  onRefresh,
  onEmergencyReset,
  onOpenSettings,
  onQuitApp,
}: HeaderBarProps) {
  const virtualCandidates = devices.filter((d) => d.is_virtual_candidate);
  const otherDevices = devices.filter((d) => !d.is_virtual_candidate);

  return (
    <header className="panel-industrial flex items-center justify-between gap-4 px-4 py-2.5 border-x-0 border-t-0 shrink-0">
      {/* Brand */}
      <div className="flex items-center gap-3 min-w-0">
        <VoxEmblem size={32} active={status.running} />
        <div className="leading-tight">
          <div className="flex items-center gap-2">
            <h1 className="text-sm font-bold tracking-[0.18em] uppercase text-[#f0ece3]">
              VoxShunt
            </h1>
            <span className="font-mono-tech text-[10px] px-1.5 py-0.5 rounded-xs bg-[#1b1f27] border border-[#2d333f] text-[#d89b3c]">
              v0.1
            </span>
          </div>
          <p className="font-mono-tech text-[10px] tracking-[0.12em] text-[#7c8290] uppercase">
            Audio Conduit // {(status.sample_rate / 1000).toFixed(0)} kHz Float32
          </p>
        </div>
      </div>

      {/* Virtual Parking Sink + Telemetry */}
      <div className="flex items-center gap-3">
        <div className="flex items-center gap-2 bg-[#0d0f13] border border-[#252a34] rounded-sm px-2.5 py-1.5">
          <span className="font-mono-tech text-[10px] uppercase tracking-wider text-[#8c929f] shrink-0">
            Virtual Sink
          </span>
          <select
            value={virtualSinkId ?? ""}
            onChange={(e) =>
              onSelectVirtualSink(e.target.value ? e.target.value : null)
            }
            className="bg-[#161920] text-xs text-[#e6e2d8] border border-[#2d333f] rounded-xs px-2 py-1 max-w-[240px] focus:outline-none focus:border-[#d89b3c]"
          >
            <option value="">-- Select Virtual Sink --</option>
            {virtualCandidates.length > 0 && (
              <optgroup label="Detected Virtual Devices">
                {virtualCandidates.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.name}
                  </option>
                ))}
              </optgroup>
            )}
            {otherDevices.length > 0 && (
              <optgroup label="Other Playback Endpoints">
                {otherDevices.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.name}
                  </option>
                ))}
              </optgroup>
            )}
          </select>
          {!virtualSinkId && (
            <button
              onClick={onOpenSettings}
              title="Configure a virtual audio sink"
              className="text-[#f2b84b] hover:text-[#ffd580]"
            >
              <AlertTriangle size={14} />
            </button>
          )}
        </div>

        {/* Live engine counters */}
        <div className="hidden lg:flex items-center gap-3 px-2.5 py-1.5 bg-[#0d0f13] border border-[#252a34] rounded-sm font-mono-tech text-[11px]">
          <div className="flex items-center gap-1.5">
            <span
              className={`w-1.5 h-1.5 rounded-full ${
                status.active_captures > 0
                  ? "bg-[#5ba87a] shadow-[0_0_6px_#5ba87a]"
                  : "bg-[#434956]"
              }`}
            />
            <span className="text-[#7f8594]">CAP</span>
            <span className="text-[#e6e2d8]">{status.active_captures}</span>
          </div>
          <span className="text-[#2a2f39]">|</span>
          <div className="flex items-center gap-1.5">
            <span
              className={`w-1.5 h-1.5 rounded-full ${
                status.active_renders > 0
                  ? "bg-[#d89b3c] shadow-[0_0_6px_#d89b3c]"
                  : "bg-[#434956]"
              }`}
            />
            <span className="text-[#7f8594]">OUT</span>
            <span className="text-[#e6e2d8]">{status.active_renders}</span>
          </div>
        </div>
      </div>

      {/* Controls */}
      <div className="flex items-center gap-2 shrink-0">
        <button
          onClick={onToggleEngine}
          disabled={!virtualSinkId && !status.running}
          title={
            !virtualSinkId && !status.running
              ? "Select a Virtual Sink first"
              : status.running
              ? "Stop routing engine and restore all apps to Windows default"
              : "Start routing engine"
          }
          className={`flex items-center gap-2 px-3 py-1.5 rounded-sm text-xs font-semibold tracking-wider uppercase border transition cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed ${
            status.running
              ? "bg-[#1a2920] border-[#5ba87a]/70 text-[#8fe0ad] shadow-[0_0_12px_rgba(91,168,122,0.2)] hover:bg-[#203328]"
              : "bg-[#1a1d23] border-[#333946] text-[#a5aab5] hover:border-[#d89b3c] hover:text-[#f2b84b]"
          }`}
        >
          <Power size={13} />
          <span>{status.running ? "Active" : "Standby"}</span>
        </button>

        <button
          onClick={onRefresh}
          title="Scan devices and running audio apps"
          className="p-1.5 rounded-sm bg-[#161920] border border-[#2a2f39] text-[#a5aab5] hover:text-[#f2b84b] hover:border-[#6b5228] transition cursor-pointer"
        >
          <RefreshCw size={14} className={refreshing ? "animate-spin" : ""} />
        </button>

        <button
          onClick={onEmergencyReset}
          title="Stop engine and restore all Windows per-app audio routing"
          className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-sm bg-[#1e1416] border border-[#5e2420] text-[#e07b72] hover:bg-[#2c191b] hover:border-[#c0392b] text-[11px] font-medium tracking-wide uppercase transition cursor-pointer"
        >
          <RotateCcw size={12} />
          <span className="hidden xl:inline">Reset Audio</span>
        </button>

        <button
          onClick={onOpenSettings}
          title="Settings & Virtual Sink Guide"
          className="p-1.5 rounded-sm bg-[#161920] border border-[#2a2f39] text-[#a5aab5] hover:text-[#f2b84b] hover:border-[#6b5228] transition cursor-pointer"
        >
          <Settings size={14} />
        </button>

        <button
          onClick={onQuitApp}
          title="Quit VoxShunt and restore all Windows audio"
          className="p-1.5 rounded-sm bg-[#161920] border border-[#2a2f39] text-[#a5aab5] hover:text-[#ff9f96] hover:border-[#c0392b] transition cursor-pointer"
        >
          <LogOut size={14} />
        </button>
      </div>
    </header>
  );
}
