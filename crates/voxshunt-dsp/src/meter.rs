use serde::{Deserialize, Serialize};

/// Snapshot of stereo audio levels for UI metering.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct MeterSnapshot {
    /// Linear smoothed peak [0.0, 1.0]
    pub peak_l: f32,
    pub peak_r: f32,
    /// Linear smoothed RMS [0.0, 1.0]
    pub rms_l: f32,
    pub rms_r: f32,
    /// True if limiter engaged hard-clip range during the latest block
    pub clipped: bool,
}

/// Real-time stereo peak + RMS meter with smooth exponential decay ballistics.
#[derive(Debug, Clone)]
pub struct StereoMeter {
    peak_l: f32,
    peak_r: f32,
    rms_l: f32,
    rms_r: f32,
    decay_per_sec: f32,
}

impl Default for StereoMeter {
    fn default() -> Self {
        Self::new(0.06) // ~24 dB/sec decay feel
    }
}

impl StereoMeter {
    pub fn new(decay_per_sec: f32) -> Self {
        Self {
            peak_l: 0.0,
            peak_r: 0.0,
            rms_l: 0.0,
            rms_r: 0.0,
            decay_per_sec: decay_per_sec.clamp(0.001, 0.99),
        }
    }

    pub fn update_block(
        &mut self,
        block_peak_l: f32,
        block_peak_r: f32,
        block_rms_l: f32,
        block_rms_r: f32,
        clipped: bool,
        block_duration_sec: f32,
    ) -> MeterSnapshot {
        let decay = self.decay_per_sec.powf(block_duration_sec.max(0.001));

        self.peak_l = block_peak_l.max(self.peak_l * decay).min(1.0);
        self.peak_r = block_peak_r.max(self.peak_r * decay).min(1.0);
        self.rms_l = (block_rms_l * 0.45 + self.rms_l * 0.55)
            .max(self.rms_l * decay)
            .min(1.0);
        self.rms_r = (block_rms_r * 0.45 + self.rms_r * 0.55)
            .max(self.rms_r * decay)
            .min(1.0);

        if self.peak_l < 1e-5 {
            self.peak_l = 0.0;
        }
        if self.peak_r < 1e-5 {
            self.peak_r = 0.0;
        }
        if self.rms_l < 1e-5 {
            self.rms_l = 0.0;
        }
        if self.rms_r < 1e-5 {
            self.rms_r = 0.0;
        }

        MeterSnapshot {
            peak_l: self.peak_l,
            peak_r: self.peak_r,
            rms_l: self.rms_l,
            rms_r: self.rms_r,
            clipped,
        }
    }

    pub fn reset(&mut self) {
        self.peak_l = 0.0;
        self.peak_r = 0.0;
        self.rms_l = 0.0;
        self.rms_r = 0.0;
    }
}
