import { useState } from "react";
import { RotateCcw, Save, Sliders, Trash2 } from "lucide-react";
import type {
  EqBandConfig,
  EqConfig,
  EqPreset,
  FilterType,
  ProfileConfig,
} from "../types/audio";
import { formatFreq } from "../utils/eqMath";
import { EqCanvas } from "./EqCanvas";

interface EqPanelProps {
  profile: ProfileConfig;
  builtinPresets: EqPreset[];
  customPresets: EqPreset[];
  onUpdateEq: (eq: EqConfig, presetId: string | null) => void;
  onSavePreset: (name: string, config: EqConfig) => void;
  onDeleteCustomPreset: (presetId: string) => void;
}

const FILTER_LABELS: Record<FilterType, string> = {
  low_shelf: "Low Shelf",
  peaking: "Peaking",
  high_shelf: "High Shelf",
  high_pass: "High Pass",
  low_pass: "Low Pass",
};

export function EqPanel({
  profile,
  builtinPresets,
  customPresets,
  onUpdateEq,
  onSavePreset,
  onDeleteCustomPreset,
}: EqPanelProps) {
  const [selectedBandId, setSelectedBandId] = useState<number>(0);
  const [savingPreset, setSavingPreset] = useState(false);
  const [newPresetName, setNewPresetName] = useState("");

  const eq = profile.dsp.eq;
  const activeBand =
    eq.bands.find((b) => b.id === selectedBandId) ?? eq.bands[0];
  const allPresets = [...builtinPresets, ...customPresets];
  const isCustomActive = customPresets.some(
    (p) => p.id === profile.active_preset_id
  );

  const handleBandPatch = (bandId: number, patch: Partial<EqBandConfig>) => {
    const nextBands = eq.bands.map((b) =>
      b.id === bandId ? { ...b, ...patch } : b
    );
    onUpdateEq({ ...eq, bands: nextBands }, null);
  };

  const handlePresetChange = (presetId: string) => {
    const preset = allPresets.find((p) => p.id === presetId);
    if (!preset) return;
    onUpdateEq(structuredClone(preset.config), preset.id);
  };

  const handleResetFlat = () => {
    const flat = builtinPresets.find((p) => p.id === "flat");
    if (flat) {
      onUpdateEq(structuredClone(flat.config), "flat");
    }
  };

  const handleConfirmSavePreset = () => {
    const trimmed = newPresetName.trim();
    if (!trimmed) return;
    onSavePreset(trimmed, structuredClone(eq));
    setNewPresetName("");
    setSavingPreset(false);
  };

  return (
    <section className="panel-industrial rounded-sm p-3.5 flex flex-col gap-3">
      {/* Top EQ Header Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2.5">
          <span
            className="w-2.5 h-2.5 rounded-full"
            style={{
              backgroundColor: profile.color,
              boxShadow: `0 0 8px ${profile.color}`,
            }}
          />
          <h2 className="text-xs font-bold uppercase tracking-[0.16em] text-[#f0ece3]">
            Parametric EQ // {profile.name}
          </h2>
          <button
            onClick={() =>
              onUpdateEq({ ...eq, enabled: !eq.enabled }, profile.active_preset_id)
            }
            className={`flex items-center gap-1 px-2 py-0.5 rounded-xs text-[10px] font-semibold uppercase tracking-wider border transition cursor-pointer ${
              eq.enabled
                ? "bg-[#2b2214] border-[#d89b3c]/70 text-[#f2b84b]"
                : "bg-[#171a20] border-[#2d323d] text-[#727987]"
            }`}
          >
            <Sliders size={10} />
            <span>{eq.enabled ? "Engaged" : "Bypassed"}</span>
          </button>
        </div>

        {/* Presets & Preamp */}
        <div className="flex items-center gap-2 flex-wrap">
          <div className="flex items-center gap-1.5 bg-[#0d0f13] border border-[#262b35] rounded-xs px-2 py-1">
            <span className="font-mono-tech text-[10px] uppercase text-[#7b818f]">
              Preamp
            </span>
            <input
              type="range"
              min={-12}
              max={12}
              step={0.5}
              value={eq.preamp_db}
              onChange={(e) =>
                onUpdateEq(
                  { ...eq, preamp_db: parseFloat(e.target.value) },
                  null
                )
              }
              className="slider-tech w-16"
            />
            <span className="font-mono-tech text-[10px] text-[#d89b3c] w-11 text-right">
              {eq.preamp_db >= 0 ? "+" : ""}
              {eq.preamp_db.toFixed(1)} dB
            </span>
          </div>

          <select
            value={profile.active_preset_id ?? ""}
            onChange={(e) => handlePresetChange(e.target.value)}
            className="bg-[#0d0f13] text-xs text-[#e6e2d8] border border-[#2a2f39] rounded-xs px-2 py-1 focus:outline-none focus:border-[#d89b3c]"
          >
            <option value="">Custom Curve</option>
            <optgroup label="Built-in Presets">
              {builtinPresets.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </optgroup>
            {customPresets.length > 0 && (
              <optgroup label="Saved Presets">
                {customPresets.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </optgroup>
            )}
          </select>

          {isCustomActive && profile.active_preset_id && (
            <button
              onClick={() => onDeleteCustomPreset(profile.active_preset_id!)}
              title="Delete selected custom preset"
              className="p-1.5 rounded-xs bg-[#1e1416] border border-[#5e2420] text-[#e07b72] hover:border-[#c0392b] cursor-pointer"
            >
              <Trash2 size={12} />
            </button>
          )}

          {savingPreset ? (
            <div className="flex items-center gap-1">
              <input
                type="text"
                value={newPresetName}
                onChange={(e) => setNewPresetName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleConfirmSavePreset();
                  if (e.key === "Escape") setSavingPreset(false);
                }}
                placeholder="Preset name..."
                autoFocus
                className="bg-[#0d0f13] text-xs text-[#e6e2d8] border border-[#d89b3c] rounded-xs px-2 py-1 w-32 focus:outline-none"
              />
              <button
                onClick={handleConfirmSavePreset}
                className="px-2 py-1 text-[10px] font-semibold uppercase rounded-xs bg-[#2b2214] border border-[#d89b3c] text-[#f2b84b] cursor-pointer"
              >
                Save
              </button>
            </div>
          ) : (
            <button
              onClick={() => setSavingPreset(true)}
              title="Save current EQ curve as custom preset"
              className="flex items-center gap-1 px-2 py-1 rounded-xs bg-[#171a20] border border-[#2a2f39] text-[10px] font-medium uppercase tracking-wider text-[#b5bac4] hover:border-[#d89b3c] hover:text-[#f2b84b] cursor-pointer"
            >
              <Save size={11} />
              <span>Save</span>
            </button>
          )}

          <button
            onClick={handleResetFlat}
            title="Reset all bands to 0 dB flat"
            className="flex items-center gap-1 px-2 py-1 rounded-xs bg-[#171a20] border border-[#2a2f39] text-[10px] font-medium uppercase tracking-wider text-[#9ea4b0] hover:border-[#555d6e] hover:text-[#e6e2d8] cursor-pointer"
          >
            <RotateCcw size={11} />
            <span>Flat</span>
          </button>
        </div>
      </div>

      {/* Interactive Frequency Response Graph */}
      <EqCanvas
        eq={eq}
        accentColor={profile.color}
        selectedBandId={selectedBandId}
        onSelectBand={setSelectedBandId}
        onUpdateBand={handleBandPatch}
      />

      {/* Selected Band Precision Controls */}
      {activeBand && (
        <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
          {/* Band selector pills */}
          <div className="flex items-center gap-1">
            {eq.bands.map((b) => {
              const sel = b.id === activeBand.id;
              return (
                <button
                  key={b.id}
                  onClick={() => setSelectedBandId(b.id)}
                  className={`font-mono-tech text-[10px] px-2 py-1 rounded-xs border transition cursor-pointer ${
                    sel
                      ? "bg-[#2b2214] border-[#d89b3c] text-[#f2b84b]"
                      : b.enabled
                      ? "bg-[#15181e] border-[#262b35] text-[#9ea4b0] hover:border-[#414857]"
                      : "bg-[#111318] border-[#1f232c] text-[#515764]"
                  }`}
                >
                  B{b.id + 1}
                </button>
              );
            })}
          </div>

          {/* Band parameters */}
          <div className="flex items-center gap-3 flex-wrap text-xs">
            <label className="flex items-center gap-1.5 text-[11px] text-[#a8aeb9] cursor-pointer">
              <input
                type="checkbox"
                checked={activeBand.enabled}
                onChange={(e) =>
                  handleBandPatch(activeBand.id, { enabled: e.target.checked })
                }
                className="accent-[#d89b3c]"
              />
              <span>On</span>
            </label>

            <select
              value={activeBand.filter_type}
              onChange={(e) =>
                handleBandPatch(activeBand.id, {
                  filter_type: e.target.value as FilterType,
                })
              }
              className="bg-[#0d0f13] text-[11px] text-[#e6e2d8] border border-[#2a2f39] rounded-xs px-2 py-1 focus:outline-none focus:border-[#d89b3c]"
            >
              {Object.entries(FILTER_LABELS).map(([k, label]) => (
                <option key={k} value={k}>
                  {label}
                </option>
              ))}
            </select>

            <div className="flex items-center gap-1.5">
              <span className="font-mono-tech text-[10px] text-[#787f8d] uppercase">
                Freq
              </span>
              <input
                type="range"
                min={Math.log10(20)}
                max={Math.log10(20000)}
                step={0.005}
                value={Math.log10(Math.max(20, activeBand.freq_hz))}
                onChange={(e) =>
                  handleBandPatch(activeBand.id, {
                    freq_hz: Math.round(Math.pow(10, parseFloat(e.target.value))),
                  })
                }
                className="slider-tech w-20"
              />
              <span className="font-mono-tech text-[11px] text-[#e6e2d8] w-12 text-right">
                {formatFreq(activeBand.freq_hz)} Hz
              </span>
            </div>

            {activeBand.filter_type !== "high_pass" &&
              activeBand.filter_type !== "low_pass" && (
                <div className="flex items-center gap-1.5">
                  <span className="font-mono-tech text-[10px] text-[#787f8d] uppercase">
                    Gain
                  </span>
                  <input
                    type="range"
                    min={-18}
                    max={18}
                    step={0.1}
                    value={activeBand.gain_db}
                    onChange={(e) =>
                      handleBandPatch(activeBand.id, {
                        gain_db: parseFloat(e.target.value),
                      })
                    }
                    className="slider-tech w-20"
                  />
                  <span className="font-mono-tech text-[11px] text-[#d89b3c] w-12 text-right">
                    {activeBand.gain_db >= 0 ? "+" : ""}
                    {activeBand.gain_db.toFixed(1)} dB
                  </span>
                </div>
              )}

            <div className="flex items-center gap-1.5">
              <span className="font-mono-tech text-[10px] text-[#787f8d] uppercase">
                Q
              </span>
              <input
                type="range"
                min={0.25}
                max={10}
                step={0.05}
                value={activeBand.q}
                onChange={(e) =>
                  handleBandPatch(activeBand.id, {
                    q: parseFloat(e.target.value),
                  })
                }
                className="slider-tech w-16"
              />
              <span className="font-mono-tech text-[11px] text-[#e6e2d8] w-8 text-right">
                {activeBand.q.toFixed(2)}
              </span>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
