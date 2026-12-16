use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// Supported parametric EQ filter topologies (RBJ Audio EQ Cookbook).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterType {
    LowShelf,
    Peaking,
    HighShelf,
    HighPass,
    LowPass,
}

/// Configuration for a single parametric EQ band.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqBandConfig {
    pub id: u8,
    pub enabled: bool,
    pub filter_type: FilterType,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

impl EqBandConfig {
    pub fn new(id: u8, filter_type: FilterType, freq_hz: f32, gain_db: f32, q: f32) -> Self {
        Self {
            id,
            enabled: true,
            filter_type,
            freq_hz,
            gain_db,
            q,
        }
    }
}

/// Normalized biquad coefficients (a0 = 1.0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl BiquadCoeffs {
    pub const BYPASS: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    /// Compute normalized RBJ biquad coefficients for the given band and sample rate.
    pub fn from_band(band: &EqBandConfig, sample_rate: f32) -> Self {
        if !band.enabled || sample_rate <= 0.0 {
            return Self::BYPASS;
        }

        let nyquist_safe = (sample_rate * 0.48).max(40.0);
        let freq = band.freq_hz.clamp(16.0, nyquist_safe);
        let q = band.q.clamp(0.1, 18.0);
        let gain_db = band.gain_db.clamp(-18.0, 18.0);

        // Unity gain on shelving/peaking filters is exact bypass.
        if matches!(
            band.filter_type,
            FilterType::Peaking | FilterType::LowShelf | FilterType::HighShelf
        ) && gain_db.abs() < 1e-4
        {
            return Self::BYPASS;
        }

        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let a = 10.0_f32.powf(gain_db / 40.0);

        let (b0, b1, b2, a0, a1, a2) = match band.filter_type {
            FilterType::Peaking => {
                let alpha = sin_w0 / (2.0 * q);
                (
                    1.0 + alpha * a,
                    -2.0 * cos_w0,
                    1.0 - alpha * a,
                    1.0 + alpha / a,
                    -2.0 * cos_w0,
                    1.0 - alpha / a,
                )
            }
            FilterType::LowShelf => {
                // Shelf slope derived from Q for intuitive parametric control.
                let alpha = sin_w0 / (2.0 * q);
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                    (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                )
            }
            FilterType::HighShelf => {
                let alpha = sin_w0 / (2.0 * q);
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                    (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                )
            }
            FilterType::HighPass => {
                let alpha = sin_w0 / (2.0 * q);
                (
                    (1.0 + cos_w0) * 0.5,
                    -(1.0 + cos_w0),
                    (1.0 + cos_w0) * 0.5,
                    1.0 + alpha,
                    -2.0 * cos_w0,
                    1.0 - alpha,
                )
            }
            FilterType::LowPass => {
                let alpha = sin_w0 / (2.0 * q);
                (
                    (1.0 - cos_w0) * 0.5,
                    1.0 - cos_w0,
                    (1.0 - cos_w0) * 0.5,
                    1.0 + alpha,
                    -2.0 * cos_w0,
                    1.0 - alpha,
                )
            }
        };

        if a0.abs() < 1e-12 || !a0.is_finite() {
            return Self::BYPASS;
        }

        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    /// Exact analytical frequency magnitude response in dB at `freq_hz`.
    pub fn magnitude_db(&self, freq_hz: f32, sample_rate: f32) -> f32 {
        if sample_rate <= 0.0 || freq_hz <= 0.0 {
            return 0.0;
        }
        let w = 2.0 * std::f64::consts::PI * (freq_hz as f64) / (sample_rate as f64);
        let cos_w = w.cos();
        let sin_w = w.sin();
        let cos_2w = (2.0 * w).cos();
        let sin_2w = (2.0 * w).sin();

        let num_re = self.b0 as f64 + self.b1 as f64 * cos_w + self.b2 as f64 * cos_2w;
        let num_im = -(self.b1 as f64 * sin_w + self.b2 as f64 * sin_2w);
        let den_re = 1.0 + self.a1 as f64 * cos_w + self.a2 as f64 * cos_2w;
        let den_im = -(self.a1 as f64 * sin_w + self.a2 as f64 * sin_2w);

        let num_mag_sq = num_re * num_re + num_im * num_im;
        let den_mag_sq = (den_re * den_re + den_im * den_im).max(1e-24);

        let mag = (num_mag_sq / den_mag_sq).sqrt().max(1e-12);
        (20.0 * mag.log10()) as f32
    }
}

/// Stereo Transposed Direct Form II biquad filter with denormal protection.
#[derive(Debug, Clone)]
pub struct StereoBiquad {
    coeffs: BiquadCoeffs,
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl StereoBiquad {
    pub fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }

    pub fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    pub fn reset(&mut self) {
        self.z1_l = 0.0;
        self.z2_l = 0.0;
        self.z1_r = 0.0;
        self.z2_r = 0.0;
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let c = &self.coeffs;

        let out_l = c.b0 * left + self.z1_l;
        let z1_l = c.b1 * left - c.a1 * out_l + self.z2_l;
        let z2_l = c.b2 * left - c.a2 * out_l;
        self.z1_l = flush_denormal(z1_l);
        self.z2_l = flush_denormal(z2_l);

        let out_r = c.b0 * right + self.z1_r;
        let z1_r = c.b1 * right - c.a1 * out_r + self.z2_r;
        let z2_r = c.b2 * right - c.a2 * out_r;
        self.z1_r = flush_denormal(z1_r);
        self.z2_r = flush_denormal(z2_r);

        (out_l, out_r)
    }
}

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if x.abs() < 1e-24 {
        0.0
    } else {
        x
    }
}
