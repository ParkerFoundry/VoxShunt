import { useCallback, useEffect, useRef, useState } from "react";
import type { EqBandConfig, EqConfig } from "../types/audio";
import {
  evaluateEqResponse,
  evaluateSingleBandResponse,
  formatFreq,
  freqToNormX,
  normXToFreq,
} from "../utils/eqMath";

interface EqCanvasProps {
  eq: EqConfig;
  accentColor: string;
  selectedBandId: number;
  onSelectBand: (bandId: number) => void;
  onUpdateBand: (bandId: number, patch: Partial<EqBandConfig>) => void;
}

const MIN_DB = -18;
const MAX_DB = 18;
const FREQ_TICKS = [30, 60, 100, 250, 500, 1000, 2000, 4000, 8000, 16000];
const DB_TICKS = [-12, -6, 0, 6, 12];
const PAD_LEFT = 36;
const PAD_RIGHT = 14;
const PAD_TOP = 14;
const PAD_BOTTOM = 24;

export function EqCanvas({
  eq,
  accentColor,
  selectedBandId,
  onSelectBand,
  onUpdateBand,
}: EqCanvasProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState({ width: 640, height: 196 });
  const draggingBandRef = useRef<number | null>(null);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const obs = new ResizeObserver((entries) => {
      const rect = entries[0]?.contentRect;
      if (rect && rect.width > 0 && rect.height > 0) {
        setSize({
          width: Math.floor(rect.width),
          height: Math.floor(rect.height),
        });
      }
    });
    obs.observe(el);
    return () => obs.disconnect();
  }, []);

  const plotW = Math.max(10, size.width - PAD_LEFT - PAD_RIGHT);
  const plotH = Math.max(10, size.height - PAD_TOP - PAD_BOTTOM);

  const freqToX = useCallback(
    (f: number) => PAD_LEFT + freqToNormX(f) * plotW,
    [plotW]
  );

  const dbToY = useCallback(
    (db: number) => {
      const clamped = Math.min(Math.max(db, MIN_DB), MAX_DB);
      const norm = (MAX_DB - clamped) / (MAX_DB - MIN_DB);
      return PAD_TOP + norm * plotH;
    },
    [plotH]
  );

  const yToDb = useCallback(
    (y: number) => {
      const norm = (y - PAD_TOP) / plotH;
      const db = MAX_DB - norm * (MAX_DB - MIN_DB);
      return Math.round(Math.min(Math.max(db, MIN_DB), MAX_DB) * 10) / 10;
    },
    [plotH]
  );

  // Draw EQ grid, selected band silhouette, combined curve, and nodes.
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.floor(size.width * dpr);
    canvas.height = Math.floor(size.height * dpr);
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, size.width, size.height);

    // Subtle oscilloscope background well
    const bgGrad = ctx.createLinearGradient(0, 0, 0, size.height);
    bgGrad.addColorStop(0, "#0b0d11");
    bgGrad.addColorStop(1, "#0f1217");
    ctx.fillStyle = bgGrad;
    ctx.fillRect(0, 0, size.width, size.height);

    // Frequency vertical grid
    ctx.font = '10px "JetBrains Mono", Consolas, monospace';
    ctx.textAlign = "center";
    ctx.textBaseline = "top";
    for (const f of FREQ_TICKS) {
      const x = Math.round(freqToX(f)) + 0.5;
      ctx.strokeStyle = "#1c2028";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(x, PAD_TOP);
      ctx.lineTo(x, PAD_TOP + plotH);
      ctx.stroke();

      ctx.fillStyle = "#5f6674";
      ctx.fillText(formatFreq(f), x, PAD_TOP + plotH + 6);
    }

    // dB horizontal grid
    ctx.textAlign = "right";
    ctx.textBaseline = "middle";
    for (const db of DB_TICKS) {
      const y = Math.round(dbToY(db)) + 0.5;
      ctx.strokeStyle = db === 0 ? "#383226" : "#1a1e26";
      ctx.lineWidth = db === 0 ? 1.25 : 1;
      ctx.beginPath();
      ctx.moveTo(PAD_LEFT, y);
      ctx.lineTo(PAD_LEFT + plotW, y);
      ctx.stroke();

      ctx.fillStyle = db === 0 ? "#9c7c44" : "#5a616e";
      ctx.fillText(`${db > 0 ? "+" : ""}${db}`, PAD_LEFT - 6, y);
    }

    // Build log-spaced sample frequencies across canvas width
    const samples = Math.min(260, Math.max(96, Math.floor(plotW / 2)));
    const freqs: number[] = [];
    for (let i = 0; i <= samples; i++) {
      freqs.push(normXToFreq(i / samples));
    }

    const zeroY = dbToY(0);

    // Draw selected band individual highlight fill
    const activeBand = eq.bands.find((b) => b.id === selectedBandId);
    if (eq.enabled && activeBand && activeBand.enabled) {
      const bandDb = evaluateSingleBandResponse(activeBand, freqs);
      ctx.beginPath();
      ctx.moveTo(freqToX(freqs[0]), zeroY);
      for (let i = 0; i < freqs.length; i++) {
        ctx.lineTo(freqToX(freqs[i]), dbToY(bandDb[i]));
      }
      ctx.lineTo(freqToX(freqs[freqs.length - 1]), zeroY);
      ctx.closePath();
      ctx.fillStyle = "rgba(216, 155, 60, 0.10)";
      ctx.fill();
    }

    // Draw combined EQ transfer curve
    const combinedDb = evaluateEqResponse(eq, freqs);

    // Area fill under/over 0 dB
    ctx.beginPath();
    ctx.moveTo(freqToX(freqs[0]), zeroY);
    for (let i = 0; i < freqs.length; i++) {
      ctx.lineTo(freqToX(freqs[i]), dbToY(combinedDb[i]));
    }
    ctx.lineTo(freqToX(freqs[freqs.length - 1]), zeroY);
    ctx.closePath();
    const fillGrad = ctx.createLinearGradient(0, PAD_TOP, 0, PAD_TOP + plotH);
    if (eq.enabled) {
      fillGrad.addColorStop(0, "rgba(242, 184, 75, 0.24)");
      fillGrad.addColorStop(0.5, "rgba(216, 155, 60, 0.08)");
      fillGrad.addColorStop(1, "rgba(192, 57, 43, 0.18)");
    } else {
      fillGrad.addColorStop(0, "rgba(120, 128, 144, 0.08)");
      fillGrad.addColorStop(1, "rgba(120, 128, 144, 0.04)");
    }
    ctx.fillStyle = fillGrad;
    ctx.fill();

    // Curve stroke
    ctx.beginPath();
    for (let i = 0; i < freqs.length; i++) {
      const x = freqToX(freqs[i]);
      const y = dbToY(combinedDb[i]);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = eq.enabled ? "#f2b84b" : "#5c6270";
    ctx.lineWidth = 2.2;
    ctx.shadowColor = eq.enabled ? "rgba(242, 184, 75, 0.4)" : "transparent";
    ctx.shadowBlur = eq.enabled ? 8 : 0;
    ctx.stroke();
    ctx.shadowBlur = 0;

    // Band control nodes
    for (const band of eq.bands) {
      const x = freqToX(band.freq_hz);
      const y =
        band.filter_type === "high_pass" || band.filter_type === "low_pass"
          ? dbToY(0)
          : dbToY(band.gain_db);
      const isSelected = band.id === selectedBandId;
      const isActive = eq.enabled && band.enabled;

      // Outer ring on selected band
      if (isSelected) {
        ctx.beginPath();
        ctx.arc(x, y, 11, 0, Math.PI * 2);
        ctx.strokeStyle = isActive ? accentColor : "#666d7c";
        ctx.lineWidth = 1.5;
        ctx.stroke();
      }

      ctx.beginPath();
      ctx.arc(x, y, isSelected ? 7.5 : 6, 0, Math.PI * 2);
      ctx.fillStyle = !isActive
        ? "#1d2129"
        : isSelected
        ? "#f2b84b"
        : "#1e232c";
      ctx.fill();
      ctx.lineWidth = 1.8;
      ctx.strokeStyle = isActive
        ? isSelected
          ? "#fff4db"
          : "#d89b3c"
        : "#4c5360";
      ctx.stroke();

      // Band number inside node
      ctx.font = 'bold 9px "JetBrains Mono", Consolas, monospace';
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillStyle = isSelected && isActive ? "#101216" : "#d8d4ca";
      ctx.fillText(String(band.id + 1), x, y + 0.5);
    }
  }, [eq, size, plotW, plotH, selectedBandId, accentColor, freqToX, dbToY]);

  const getPointerCoords = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const rect = canvasRef.current!.getBoundingClientRect();
    return { x: e.clientX - rect.left, y: e.clientY - rect.top };
  };

  const findNearestBand = (x: number, y: number): EqBandConfig | null => {
    let best: EqBandConfig | null = null;
    let bestDist = 18;
    for (const band of eq.bands) {
      const bx = freqToX(band.freq_hz);
      const by =
        band.filter_type === "high_pass" || band.filter_type === "low_pass"
          ? dbToY(0)
          : dbToY(band.gain_db);
      const d = Math.hypot(bx - x, by - y);
      if (d < bestDist) {
        bestDist = d;
        best = band;
      }
    }
    return best;
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const { x, y } = getPointerCoords(e);
    const hit = findNearestBand(x, y);
    if (!hit) return;
    onSelectBand(hit.id);
    draggingBandRef.current = hit.id;
    e.currentTarget.setPointerCapture(e.pointerId);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const bandId = draggingBandRef.current;
    if (bandId === null) return;
    const { x, y } = getPointerCoords(e);
    const band = eq.bands.find((b) => b.id === bandId);
    if (!band) return;

    const normX = (x - PAD_LEFT) / plotW;
    const freq_hz = Math.round(normXToFreq(normX));
    const patch: Partial<EqBandConfig> = { freq_hz };
    if (band.filter_type !== "high_pass" && band.filter_type !== "low_pass") {
      patch.gain_db = yToDb(y);
    }
    onUpdateBand(bandId, patch);
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (draggingBandRef.current !== null) {
      draggingBandRef.current = null;
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  const handleDoubleClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const rect = canvasRef.current!.getBoundingClientRect();
    const hit = findNearestBand(e.clientX - rect.left, e.clientY - rect.top);
    if (hit) {
      onUpdateBand(hit.id, { gain_db: 0 });
    }
  };

  const handleWheel = (e: React.WheelEvent<HTMLCanvasElement>) => {
    const rect = canvasRef.current!.getBoundingClientRect();
    const hit = findNearestBand(e.clientX - rect.left, e.clientY - rect.top);
    const target = hit ?? eq.bands.find((b) => b.id === selectedBandId);
    if (!target) return;
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.12 : 0.89;
    const nextQ = Math.round(Math.min(Math.max(target.q * factor, 0.25), 12) * 100) / 100;
    onUpdateBand(target.id, { q: nextQ });
  };

  return (
    <div
      ref={containerRef}
      className="panel-well relative w-full h-[186px] rounded-xs overflow-hidden"
    >
      <canvas
        ref={canvasRef}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onDoubleClick={handleDoubleClick}
        onWheel={handleWheel}
        className="block w-full h-full cursor-crosshair"
      />
      <div className="pointer-events-none absolute top-2 right-3 font-mono-tech text-[9px] uppercase tracking-wider text-[#555c6a]">
        Drag nodes • Scroll for Q • Double-click to flatten
      </div>
    </div>
  );
}
