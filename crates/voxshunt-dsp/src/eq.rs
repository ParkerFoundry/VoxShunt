use crate::biquad::{BiquadCoeffs, EqBandConfig, FilterType, StereoBiquad};
use serde::{Deserialize, Serialize};

/// Complete parametric EQ configuration for a profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqConfig {
    pub enabled: bool,
    pub preamp_db: f32,
    pub bands: Vec<EqBandConfig>,
}

impl Default for EqConfig {
    fn default() -> Self {
        Self::flat()
    }
}

impl EqConfig {
    /// Standard 8-band musical parametric EQ initialized flat (0 dB).
    pub fn flat() -> Self {
        Self {
            enabled: true,
            preamp_db: 0.0,
            bands: vec![
                EqBandConfig::new(0, FilterType::LowShelf, 60.0, 0.0, 0.71),
                EqBandConfig::new(1, FilterType::Peaking, 150.0, 0.0, 1.0),
                EqBandConfig::new(2, FilterType::Peaking, 400.0, 0.0, 1.0),
                EqBandConfig::new(3, FilterType::Peaking, 1000.0, 0.0, 1.0),
                EqBandConfig::new(4, FilterType::Peaking, 2500.0, 0.0, 1.0),
                EqBandConfig::new(5, FilterType::Peaking, 5000.0, 0.0, 1.0),
                EqBandConfig::new(6, FilterType::Peaking, 10000.0, 0.0, 1.0),
                EqBandConfig::new(7, FilterType::HighShelf, 14000.0, 0.0, 0.71),
            ],
        }
    }

    /// Evaluate the analytical frequency response (in dB) of the entire EQ chain
    /// at the requested frequencies.
    pub fn response_curve_db(&self, sample_rate: f32, freqs_hz: &[f32]) -> Vec<f32> {
        if !self.enabled {
            return vec![0.0; freqs_hz.len()];
        }

        let coeffs: Vec<BiquadCoeffs> = self
            .bands
            .iter()
            .map(|b| BiquadCoeffs::from_band(b, sample_rate))
            .collect();

        let preamp = self.preamp_db.clamp(-18.0, 18.0);

        freqs_hz
            .iter()
            .map(|&f| {
                let sum: f32 = coeffs.iter().map(|c| c.magnitude_db(f, sample_rate)).sum();
                sum + preamp
            })
            .collect()
    }
}

/// Real-time cascaded stereo parametric EQ processor.
#[derive(Debug, Clone)]
pub struct StereoEq {
    enabled: bool,
    preamp_linear: f32,
    filters: Vec<StereoBiquad>,
    sample_rate: f32,
}

impl StereoEq {
    pub fn new(cfg: &EqConfig, sample_rate: f32) -> Self {
        let mut eq = Self {
            enabled: cfg.enabled,
            preamp_linear: db_to_linear(cfg.preamp_db.clamp(-18.0, 18.0)),
            filters: Vec::with_capacity(cfg.bands.len()),
            sample_rate,
        };
        eq.update_config(cfg, sample_rate);
        eq
    }

    /// Update EQ coefficients in place without resetting state when band count is unchanged,
    /// avoiding audible clicks during live slider drags.
    pub fn update_config(&mut self, cfg: &EqConfig, sample_rate: f32) {
        let rate_changed = (self.sample_rate - sample_rate).abs() > 1.0;
        self.sample_rate = sample_rate;
        self.enabled = cfg.enabled;
        self.preamp_linear = db_to_linear(cfg.preamp_db.clamp(-18.0, 18.0));

        if self.filters.len() != cfg.bands.len() {
            self.filters = cfg
                .bands
                .iter()
                .map(|b| StereoBiquad::new(BiquadCoeffs::from_band(b, sample_rate)))
                .collect();
        } else {
            for (filter, band) in self.filters.iter_mut().zip(cfg.bands.iter()) {
                filter.set_coeffs(BiquadCoeffs::from_band(band, sample_rate));
                if rate_changed {
                    filter.reset();
                }
            }
        }
    }

    pub fn reset(&mut self) {
        for f in &mut self.filters {
            f.reset();
        }
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        if !self.enabled {
            return (left, right);
        }

        let mut l = left * self.preamp_linear;
        let mut r = right * self.preamp_linear;

        for filter in &mut self.filters {
            (l, r) = filter.process_frame(l, r);
        }

        (l, r)
    }
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    20.0 * linear.max(1e-6).log10()
}
