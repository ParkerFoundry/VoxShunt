import type { EqBandConfig, EqConfig } from "../types/audio";

export const SAMPLE_RATE = 48000;

interface BiquadCoeffs {
  b0: number;
  b1: number;
  b2: number;
  a1: number;
  a2: number;
}

const BYPASS: BiquadCoeffs = { b0: 1, b1: 0, b2: 0, a1: 0, a2: 0 };

function computeBandCoeffs(band: EqBandConfig, sr = SAMPLE_RATE): BiquadCoeffs {
  if (!band.enabled || sr <= 0) return BYPASS;

  const freq = Math.min(Math.max(band.freq_hz, 16), sr * 0.48);
  const q = Math.min(Math.max(band.q, 0.1), 18);
  const gainDb = Math.min(Math.max(band.gain_db, -18), 18);

  if (
    (band.filter_type === "peaking" ||
      band.filter_type === "low_shelf" ||
      band.filter_type === "high_shelf") &&
    Math.abs(gainDb) < 1e-4
  ) {
    return BYPASS;
  }

  const w0 = (2 * Math.PI * freq) / sr;
  const cosW0 = Math.cos(w0);
  const sinW0 = Math.sin(w0);
  const A = Math.pow(10, gainDb / 40);
  const alpha = sinW0 / (2 * q);

  let b0 = 1,
    b1 = 0,
    b2 = 0,
    a0 = 1,
    a1 = 0,
    a2 = 0;

  switch (band.filter_type) {
    case "peaking":
      b0 = 1 + alpha * A;
      b1 = -2 * cosW0;
      b2 = 1 - alpha * A;
      a0 = 1 + alpha / A;
      a1 = -2 * cosW0;
      a2 = 1 - alpha / A;
      break;
    case "low_shelf": {
      const k = 2 * Math.sqrt(A) * alpha;
      b0 = A * (A + 1 - (A - 1) * cosW0 + k);
      b1 = 2 * A * (A - 1 - (A + 1) * cosW0);
      b2 = A * (A + 1 - (A - 1) * cosW0 - k);
      a0 = A + 1 + (A - 1) * cosW0 + k;
      a1 = -2 * (A - 1 + (A + 1) * cosW0);
      a2 = A + 1 + (A - 1) * cosW0 - k;
      break;
    }
    case "high_shelf": {
      const k = 2 * Math.sqrt(A) * alpha;
      b0 = A * (A + 1 + (A - 1) * cosW0 + k);
      b1 = -2 * A * (A - 1 + (A + 1) * cosW0);
      b2 = A * (A + 1 + (A - 1) * cosW0 - k);
      a0 = A + 1 - (A - 1) * cosW0 + k;
      a1 = 2 * (A - 1 - (A + 1) * cosW0);
      a2 = A + 1 - (A - 1) * cosW0 - k;
      break;
    }
    case "high_pass":
      b0 = (1 + cosW0) * 0.5;
      b1 = -(1 + cosW0);
      b2 = (1 + cosW0) * 0.5;
      a0 = 1 + alpha;
      a1 = -2 * cosW0;
      a2 = 1 - alpha;
      break;
    case "low_pass":
      b0 = (1 - cosW0) * 0.5;
      b1 = 1 - cosW0;
      b2 = (1 - cosW0) * 0.5;
      a0 = 1 + alpha;
      a1 = -2 * cosW0;
      a2 = 1 - alpha;
      break;
  }

  if (Math.abs(a0) < 1e-12) return BYPASS;
  return {
    b0: b0 / a0,
    b1: b1 / a0,
    b2: b2 / a0,
    a1: a1 / a0,
    a2: a2 / a0,
  };
}

function magnitudeDb(c: BiquadCoeffs, freqHz: number, sr = SAMPLE_RATE): number {
  const w = (2 * Math.PI * freqHz) / sr;
  const cosW = Math.cos(w);
  const sinW = Math.sin(w);
  const cos2W = Math.cos(2 * w);
  const sin2W = Math.sin(2 * w);

  const numRe = c.b0 + c.b1 * cosW + c.b2 * cos2W;
  const numIm = -(c.b1 * sinW + c.b2 * sin2W);
  const denRe = 1 + c.a1 * cosW + c.a2 * cos2W;
  const denIm = -(c.a1 * sinW + c.a2 * sin2W);

  const numSq = numRe * numRe + numIm * numIm;
  const denSq = Math.max(denRe * denRe + denIm * denIm, 1e-24);
  return 20 * Math.log10(Math.max(Math.sqrt(numSq / denSq), 1e-12));
}

export function evaluateEqResponse(
  eq: EqConfig,
  freqsHz: number[],
  sr = SAMPLE_RATE
): number[] {
  if (!eq.enabled) return freqsHz.map(() => 0);
  const coeffs = eq.bands.map((b) => computeBandCoeffs(b, sr));
  const preamp = Math.min(Math.max(eq.preamp_db, -18), 18);
  return freqsHz.map((f) => {
    let total = preamp;
    for (const c of coeffs) {
      total += magnitudeDb(c, f, sr);
    }
    return total;
  });
}

export function evaluateSingleBandResponse(
  band: EqBandConfig,
  freqsHz: number[],
  sr = SAMPLE_RATE
): number[] {
  const c = computeBandCoeffs(band, sr);
  return freqsHz.map((f) => magnitudeDb(c, f, sr));
}

export function freqToNormX(freqHz: number, minF = 20, maxF = 20000): number {
  const clamped = Math.min(Math.max(freqHz, minF), maxF);
  return Math.log10(clamped / minF) / Math.log10(maxF / minF);
}

export function normXToFreq(normX: number, minF = 20, maxF = 20000): number {
  const t = Math.min(Math.max(normX, 0), 1);
  return minF * Math.pow(maxF / minF, t);
}

export function formatFreq(hz: number): string {
  if (hz >= 1000) {
    const khz = hz / 1000;
    return khz >= 10 ? `${khz.toFixed(1)}k` : `${khz.toFixed(2)}k`;
  }
  return `${Math.round(hz)}`;
}

export function volumeToDb(vol: number): string {
  if (vol <= 0.001) return "-∞ dB";
  const db = 20 * Math.log10(vol);
  return `${db >= 0 ? "+" : ""}${db.toFixed(1)} dB`;
}
