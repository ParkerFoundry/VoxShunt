import { useState } from "react";
import { X } from "lucide-react";

interface NewProfileModalProps {
  open: boolean;
  onClose: () => void;
  onCreate: (name: string, color: string) => void;
}

const INDUSTRIAL_SWATCHES = [
  "#D89B3C", // Tarnished Brass
  "#5BA87A", // Phosphor Sage
  "#4E8CC2", // Vox Steel Blue
  "#C46A42", // Copper Oxide
  "#B9382C", // Mechanicus Crimson
  "#9B72CF", // Warp Violet
  "#3FA7A3", // Auspex Teal
  "#C9A86A", // Gold Leaf
];

export function NewProfileModal({
  open,
  onClose,
  onCreate,
}: NewProfileModalProps) {
  const [name, setName] = useState("");
  const [color, setColor] = useState(INDUSTRIAL_SWATCHES[0]);

  if (!open) return null;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    onCreate(name.trim(), color);
    setName("");
    onClose();
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-[2px] flex items-center justify-center p-4">
      <form
        onSubmit={handleSubmit}
        className="panel-industrial w-full max-w-sm rounded-sm overflow-hidden"
      >
        <div className="px-4 py-3 border-b border-[#262b35] flex items-center justify-between">
          <h2 className="text-xs font-bold uppercase tracking-[0.16em] text-[#f0ece3]">
            New Audio Profile
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="p-1 text-[#858c9b] hover:text-[#e6e2d8] cursor-pointer"
          >
            <X size={16} />
          </button>
        </div>

        <div className="p-4 flex flex-col gap-4">
          <div>
            <label className="block font-mono-tech text-[10px] uppercase tracking-wider text-[#848b99] mb-1.5">
              Profile Name
            </label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Browser, Podcast, Sim Rig..."
              autoFocus
              maxLength={24}
              className="w-full bg-[#0d0f13] text-sm text-[#e6e2d8] border border-[#2d333f] rounded-xs px-3 py-2 focus:outline-none focus:border-[#d89b3c]"
            />
          </div>

          <div>
            <label className="block font-mono-tech text-[10px] uppercase tracking-wider text-[#848b99] mb-1.5">
              Channel Accent
            </label>
            <div className="flex items-center gap-2 flex-wrap">
              {INDUSTRIAL_SWATCHES.map((swatch) => (
                <button
                  key={swatch}
                  type="button"
                  onClick={() => setColor(swatch)}
                  className={`w-7 h-7 rounded-xs border-2 transition cursor-pointer ${
                    color === swatch
                      ? "border-white scale-110"
                      : "border-transparent opacity-80 hover:opacity-100"
                  }`}
                  style={{ backgroundColor: swatch }}
                />
              ))}
            </div>
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="px-3 py-1.5 rounded-xs text-xs bg-[#171a20] border border-[#2a2f39] text-[#a5aab5] hover:text-[#e6e2d8] cursor-pointer"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={!name.trim()}
              className="px-4 py-1.5 rounded-xs text-xs font-semibold uppercase tracking-wider bg-[#2b2214] border border-[#d89b3c] text-[#f2b84b] hover:bg-[#3a2d19] disabled:opacity-40 cursor-pointer"
            >
              Create Profile
            </button>
          </div>
        </div>
      </form>
    </div>
  );
}
