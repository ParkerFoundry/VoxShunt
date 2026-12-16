use crate::eq::EqConfig;
use crate::limiter::SoftLimiter;
use crate::meter::{MeterSnapshot, StereoMeter};
use arc_swap::ArcSwap;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Complete real-time DSP parameter snapshot for a single audio profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileDspParams {
    /// Linear gain [0.0, 2.0], where 1.0 = 0 dB and 2.0 ≈ +6 dB.
    pub volume: f32,
    pub muted: bool,
    pub eq: EqConfig,
}

impl Default for ProfileDspParams {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
            eq: EqConfig::flat(),
        }
    }
}

/// Lock-free handle shared between the UI/control thread and the real-time audio thread.
#[derive(Debug)]
pub struct SharedDspParams {
    inner: ArcSwap<ProfileDspParams>,
    generation: AtomicU64,
}

impl SharedDspParams {
    pub fn new(params: ProfileDspParams) -> Arc<Self> {
        Arc::new(Self {
            inner: ArcSwap::from_pointee(params),
            generation: AtomicU64::new(1),
        })
    }

    pub fn update(&self, params: ProfileDspParams) {
        self.inner.store(Arc::new(params));
        self.generation.fetch_add(1, Ordering::Release);
    }

    pub fn snapshot(&self) -> Arc<ProfileDspParams> {
        self.inner.load_full()
    }

    #[inline]
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }
}

/// Real-time stereo processor for one VoxShunt audio profile.
/// Performs cascaded parametric EQ, click-free smoothed volume/mute, soft limiting,
/// and peak/RMS metering.
#[derive(Debug)]
pub struct ProfileProcessor {
    shared: Arc<SharedDspParams>,
    last_gen: u64,
    sample_rate: f32,
    eq: crate::eq::StereoEq,
    limiter: SoftLimiter,
    meter: StereoMeter,
    current_gain: f32,
    target_gain: f32,
    gain_smooth_coeff: f32,
}

impl ProfileProcessor {
    pub fn new(shared: Arc<SharedDspParams>, sample_rate: f32) -> Self {
        let initial = shared.snapshot();
        let last_gen = shared.generation();
        let target_gain = effective_gain(&initial);
        Self {
            shared,
            last_gen,
            sample_rate,
            eq: crate::eq::StereoEq::new(&initial.eq, sample_rate),
            limiter: SoftLimiter::default(),
            meter: StereoMeter::default(),
            current_gain: target_gain,
            target_gain,
            gain_smooth_coeff: smoothing_coeff(sample_rate, 0.005),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        if (self.sample_rate - sample_rate).abs() > 1.0 && sample_rate > 0.0 {
            self.sample_rate = sample_rate;
            self.gain_smooth_coeff = smoothing_coeff(sample_rate, 0.005);
            let params = self.shared.snapshot();
            self.eq.update_config(&params.eq, sample_rate);
        }
    }

    #[inline]
    fn sync_params(&mut self) {
        let gen = self.shared.generation();
        if gen != self.last_gen {
            self.last_gen = gen;
            let params = self.shared.snapshot();
            self.target_gain = effective_gain(&params);
            self.eq.update_config(&params.eq, self.sample_rate);
        }
    }

    /// Process an interleaved stereo buffer `[L0, R0, L1, R1, ...]` in place.
    /// Returns the updated peak/RMS meter snapshot for this block.
    pub fn process_interleaved_stereo(&mut self, samples: &mut [f32]) -> MeterSnapshot {
        self.sync_params();

        let frames = samples.len() / 2;
        if frames == 0 {
            return self.meter.update_block(0.0, 0.0, 0.0, 0.0, false, 0.01);
        }

        let mut peak_l = 0.0_f32;
        let mut peak_r = 0.0_f32;
        let mut sum_sq_l = 0.0_f32;
        let mut sum_sq_r = 0.0_f32;
        let mut any_clipped = false;
        let coeff = self.gain_smooth_coeff;

        for frame in samples.as_chunks_mut::<2>().0 {
            let (eq_l, eq_r) = self.eq.process_frame(frame[0], frame[1]);

            // Click-free 1-pole exponential gain smoothing (~5 ms time constant).
            self.current_gain += (self.target_gain - self.current_gain) * coeff;
            let g = if self.current_gain < 1e-6 && self.target_gain == 0.0 {
                self.current_gain = 0.0;
                0.0
            } else {
                self.current_gain
            };

            let (out_l, out_r, clipped) = self.limiter.process_frame(eq_l * g, eq_r * g);

            frame[0] = out_l;
            frame[1] = out_r;

            let al = out_l.abs();
            let ar = out_r.abs();
            if al > peak_l {
                peak_l = al;
            }
            if ar > peak_r {
                peak_r = ar;
            }
            sum_sq_l += out_l * out_l;
            sum_sq_r += out_r * out_r;
            any_clipped |= clipped;
        }

        let inv_frames = 1.0 / (frames as f32);
        let rms_l = (sum_sq_l * inv_frames).sqrt();
        let rms_r = (sum_sq_r * inv_frames).sqrt();
        let duration_sec = frames as f32 / self.sample_rate.max(1.0);

        self.meter
            .update_block(peak_l, peak_r, rms_l, rms_r, any_clipped, duration_sec)
    }
}

#[inline]
fn effective_gain(params: &ProfileDspParams) -> f32 {
    if params.muted {
        0.0
    } else {
        params.volume.clamp(0.0, 2.0)
    }
}

#[inline]
fn smoothing_coeff(sample_rate: f32, time_constant_sec: f32) -> f32 {
    if sample_rate <= 0.0 || time_constant_sec <= 0.0 {
        return 1.0;
    }
    1.0 - (-1.0 / (sample_rate * time_constant_sec)).exp()
}
