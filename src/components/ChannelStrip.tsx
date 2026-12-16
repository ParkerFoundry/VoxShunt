import { Sliders, Trash2, Volume2, VolumeX } from "lucide-react";
import type {
  AudioDevice,
  MeterSnapshot,
  ProfileConfig,
  RoutingRule,
} from "../types/audio";
import { volumeToDb } from "../utils/eqMath";

interface ChannelStripProps {
  profile: ProfileConfig;
  devices: AudioDevice[];
  virtualSinkId: string | null;
  rules: RoutingRule[];
  meter?: MeterSnapshot;
  selected: boolean;
  canDelete: boolean;
  onSelect: () => void;
  onVolumeChange: (volume: number) => void;
  onToggleMute: () => void;
  onToggleEq: () => void;
  onTargetDeviceChange: (deviceId: string | null) => void;
  onDelete: () => void;
}

const EMPTY_METER: MeterSnapshot = {
  peak_l: 0,
  peak_r: 0,
  rms_l: 0,
  rms_r: 0,
  clipped: false,
};

function levelToPercent(linear: number): number {
  if (linear <= 0.0005) return 0;
  // Map -54 dB .. 0 dB onto 0% .. 100% for smooth studio VU response
  const db = 20 * Math.log10(Math.min(linear, 1.0));
  return Math.max(0, Math.min(100, ((db + 54) / 54) * 100));
}

export function ChannelStrip({
  profile,
  devices,
  virtualSinkId,
  rules,
  meter = EMPTY_METER,
  selected,
  canDelete,
  onSelect,
  onVolumeChange,
  onToggleMute,
  onToggleEq,
  onTargetDeviceChange,
  onDelete,
}: ChannelStripProps) {
  const outputDevices = devices.filter((d) => d.id !== virtualSinkId);
  const assignedRules = rules.filter((r) => r.profile_id === profile.id);
  const peakL = levelToPercent(meter.peak_l);
  const peakR = levelToPercent(meter.peak_r);

  return (
    <div
      onClick={onSelect}
      className={`panel-industrial relative flex flex-col w-[184px] shrink-0 rounded-sm p-3 transition cursor-pointer select-none ${
        selected ? "strip-active" : "hover:border-[#3c4352]"
      }`}
    >
      {/* Top profile accent rail */}
      <div
        className="absolute top-0 left-0 right-0 h-[3px] rounded-t-sm"
        style={{ backgroundColor: profile.color }}
      />

      {/* Profile Header */}
      <div className="flex items-center justify-between gap-1.5 mt-0.5 mb-2">
        <div className="flex items-center gap-2 min-w-0">
          <span
            className="w-2 h-2 rounded-full shrink-0"
            style={{
              backgroundColor: profile.dsp.muted ? "#c0392b" : profile.color,
              boxShadow: profile.dsp.muted
                ? "0 0 6px #c0392b"
                : `0 0 6px ${profile.color}`,
            }}
          />
          <h3 className="text-xs font-bold tracking-[0.12em] uppercase truncate text-[#f0ece3]">
            {profile.name}
          </h3>
        </div>
        {canDelete && (
          <button
            onClick={(e) => {
              e.stopPropagation();
              onDelete();
            }}
            title={`Delete ${profile.name} profile`}
            className="p-1 text-[#5e6573] hover:text-[#e07b72] transition cursor-pointer"
          >
            <Trash2 size={12} />
          </button>
        )}
      </div>

      {/* Output Device Selector */}
      <div className="mb-3" onClick={(e) => e.stopPropagation()}>
        <label className="block font-mono-tech text-[9px] uppercase tracking-widest text-[#747b89] mb-1">
          Output Device
        </label>
        <select
          value={profile.target_device_id ?? ""}
          onChange={(e) =>
            onTargetDeviceChange(e.target.value ? e.target.value : null)
          }
          className="w-full bg-[#0d0f13] text-[11px] text-[#dedad0] border border-[#292e38] rounded-xs px-1.5 py-1 focus:outline-none focus:border-[#d89b3c]"
        >
          <option value="">Windows Default</option>
          {outputDevices.map((d) => (
            <option key={d.id} value={d.id}>
              {d.name}
            </option>
          ))}
        </select>
      </div>

      {/* Center Fader + Stereo VU Deck */}
      <div
        className="panel-well flex items-center justify-between gap-2 px-3 py-3 rounded-xs flex-1 min-h-[168px]"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Etched dB scale ticks */}
        <div className="flex flex-col justify-between h-[144px] font-mono-tech text-[9px] text-[#646b78] text-right pr-0.5 select-none">
          <span>+6</span>
          <span className="text-[#d89b3c]">0</span>
          <span>-6</span>
          <span>-18</span>
          <span>-∞</span>
        </div>

        {/* Vertical Fader */}
        <div className="relative flex items-center justify-center h-[144px] w-8">
          <input
            type="range"
            min={0}
            max={2}
            step={0.01}
            value={profile.dsp.volume}
            onChange={(e) => onVolumeChange(parseFloat(e.target.value))}
            onDoubleClick={() => onVolumeChange(1.0)}
            title="Drag to adjust gain (double-click to reset to 0 dB)"
            className="fader-vertical h-[140px] w-7"
          />
        </div>

        {/* Stereo VU Meter */}
        <div className="flex flex-col items-center gap-1 h-[144px]">
          <div
            className={`w-5 h-1.5 rounded-[1px] transition-colors ${
              meter.clipped
                ? "bg-[#e74c3c] shadow-[0_0_6px_#e74c3c]"
                : "bg-[#222630]"
            }`}
            title="Limiter / Clip Indicator"
          />
          <div className="flex gap-1 flex-1">
            {[peakL, peakR].map((pct, idx) => (
              <div
                key={idx}
                className="relative w-2 h-full bg-[#151820] border border-[#222732] rounded-[1px] overflow-hidden"
              >
                <div
                  className="absolute bottom-0 left-0 right-0 transition-[height] duration-75"
                  style={{
                    height: `${pct}%`,
                    background:
                      "linear-gradient(to top, #4d9a6c 0%, #5ba87a 58%, #d89b3c 82%, #c0392b 100%)",
                  }}
                />
              </div>
            ))}
          </div>
          <div className="flex justify-between w-5 font-mono-tech text-[8px] text-[#606673]">
            <span>L</span>
            <span>R</span>
          </div>
        </div>
      </div>

      {/* Monospace Level Readout */}
      <div className="text-center font-mono-tech text-[11px] my-2 text-[#d89b3c]">
        {profile.dsp.muted ? (
          <span className="text-[#e07b72]">MUTED</span>
        ) : (
          volumeToDb(profile.dsp.volume)
        )}
      </div>

      {/* Mute & EQ Bypass Buttons */}
      <div
        className="grid grid-cols-2 gap-1.5 mb-2.5"
        onClick={(e) => e.stopPropagation()}
      >
        <button
          onClick={onToggleMute}
          className={`flex items-center justify-center gap-1 py-1.5 rounded-xs text-[10px] font-semibold uppercase tracking-wider border transition cursor-pointer ${
            profile.dsp.muted
              ? "bg-[#3a1614] border-[#c0392b] text-[#ff9f96]"
              : "bg-[#171a20] border-[#2a2f39] text-[#9ea4b0] hover:border-[#4b5262]"
          }`}
        >
          {profile.dsp.muted ? <VolumeX size={11} /> : <Volume2 size={11} />}
          <span>Mute</span>
        </button>

        <button
          onClick={onToggleEq}
          className={`flex items-center justify-center gap-1 py-1.5 rounded-xs text-[10px] font-semibold uppercase tracking-wider border transition cursor-pointer ${
            profile.dsp.eq.enabled
              ? "bg-[#2b2214] border-[#d89b3c]/70 text-[#f2b84b]"
              : "bg-[#171a20] border-[#2a2f39] text-[#6d7380] hover:border-[#4b5262]"
          }`}
        >
          <Sliders size={11} />
          <span>EQ</span>
        </button>
      </div>

      {/* Assigned Apps Footer */}
      <div className="pt-2 border-t border-[#232731] flex items-center justify-between text-[10px]">
        <span className="font-mono-tech uppercase tracking-wider text-[#737a88]">
          Apps
        </span>
        <span
          className={`font-mono-tech px-1.5 py-0.5 rounded-xs ${
            assignedRules.length > 0
              ? "bg-[#1e232c] text-[#e6e2d8] border border-[#303746]"
              : "text-[#5b616e]"
          }`}
          title={assignedRules.map((r) => r.display_name).join(", ")}
        >
          {assignedRules.length === 0
            ? "NONE"
            : assignedRules.length === 1
            ? assignedRules[0].display_name.slice(0, 12)
            : `${assignedRules.length} ROUTED`}
        </span>
      </div>
    </div>
  );
}
