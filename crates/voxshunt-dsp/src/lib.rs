pub mod biquad;
pub mod eq;
pub mod limiter;
pub mod meter;
pub mod presets;
pub mod processor;

pub use biquad::{BiquadCoeffs, EqBandConfig, FilterType, StereoBiquad};
pub use eq::{db_to_linear, linear_to_db, EqConfig, StereoEq};
pub use limiter::SoftLimiter;
pub use meter::{MeterSnapshot, StereoMeter};
pub use presets::{builtin_presets, preset_by_id, EqPreset};
pub use processor::{ProfileDspParams, ProfileProcessor, SharedDspParams};

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const SR: f32 = 48_000.0;

    fn generate_stereo_sine(freq_hz: f32, amplitude: f32, frames: usize) -> Vec<f32> {
        let mut buf = Vec::with_capacity(frames * 2);
        for n in 0..frames {
            let s = amplitude * (2.0 * PI * freq_hz * (n as f32) / SR).sin();
            buf.push(s);
            buf.push(s);
        }
        buf
    }

    fn rms_left(samples: &[f32], skip_frames: usize) -> f32 {
        let slice = &samples[skip_frames * 2..];
        let mut sum = 0.0_f64;
        let mut count = 0usize;
        for frame in slice.as_chunks::<2>().0 {
            sum += (frame[0] as f64) * (frame[0] as f64);
            count += 1;
        }
        (sum / count.max(1) as f64).sqrt() as f32
    }

    #[test]
    fn flat_eq_is_unity_passthrough() {
        let shared = SharedDspParams::new(ProfileDspParams::default());
        let mut proc = ProfileProcessor::new(shared, SR);

        let input = generate_stereo_sine(1000.0, 0.25, 4800);
        let mut output = input.clone();
        proc.process_interleaved_stereo(&mut output);

        let in_rms = rms_left(&input, 480);
        let out_rms = rms_left(&output, 480);
        let diff_db = linear_to_db(out_rms / in_rms).abs();
        assert!(
            diff_db < 0.01,
            "Expected unity pass-through, got {diff_db} dB diff"
        );
    }

    #[test]
    fn peaking_filter_matches_analytical_gain() {
        let mut eq = EqConfig::flat();
        // Band 3 is 1000 Hz peaking.
        eq.bands[3].gain_db = 6.0;
        eq.bands[3].q = 1.4;

        let shared = SharedDspParams::new(ProfileDspParams {
            volume: 1.0,
            muted: false,
            eq: eq.clone(),
        });
        let mut proc = ProfileProcessor::new(shared, SR);

        // 1 kHz sine should be boosted ~+6 dB
        let input_1k = generate_stereo_sine(1000.0, 0.15, 9600);
        let mut out_1k = input_1k.clone();
        proc.process_interleaved_stereo(&mut out_1k);
        let measured_1k = linear_to_db(rms_left(&out_1k, 2400) / rms_left(&input_1k, 2400));
        let expected_1k = eq.response_curve_db(SR, &[1000.0])[0];
        assert!(
            (measured_1k - expected_1k).abs() < 0.15,
            "1kHz measured {measured_1k:.2} dB vs analytical {expected_1k:.2} dB"
        );

        // 100 Hz sine should stay nearly untouched
        let input_100 = generate_stereo_sine(100.0, 0.15, 9600);
        let mut out_100 = input_100.clone();
        proc.process_interleaved_stereo(&mut out_100);
        let measured_100 = linear_to_db(rms_left(&out_100, 2400) / rms_left(&input_100, 2400));
        assert!(
            measured_100.abs() < 0.25,
            "100Hz should be near 0 dB, got {measured_100:.2} dB"
        );
    }

    #[test]
    fn low_shelf_and_high_shelf_shape_extremes() {
        let mut eq = EqConfig::flat();
        eq.bands[0] = EqBandConfig::new(0, FilterType::LowShelf, 100.0, 6.0, 0.71);
        eq.bands[7] = EqBandConfig::new(7, FilterType::HighShelf, 8000.0, -6.0, 0.71);

        let shared = SharedDspParams::new(ProfileDspParams {
            volume: 1.0,
            muted: false,
            eq,
        });
        let mut proc = ProfileProcessor::new(shared, SR);

        let low_in = generate_stereo_sine(40.0, 0.15, 19200);
        let mut low_out = low_in.clone();
        proc.process_interleaved_stereo(&mut low_out);
        let low_gain = linear_to_db(rms_left(&low_out, 4800) / rms_left(&low_in, 4800));
        assert!(
            low_gain > 4.5 && low_gain < 6.5,
            "Expected ~+5.5 dB at 40Hz, got {low_gain:.2} dB"
        );

        let hi_in = generate_stereo_sine(14_000.0, 0.15, 9600);
        let mut hi_out = hi_in.clone();
        proc.process_interleaved_stereo(&mut hi_out);
        let hi_gain = linear_to_db(rms_left(&hi_out, 2400) / rms_left(&hi_in, 2400));
        assert!(
            hi_gain < -4.0 && hi_gain > -6.5,
            "Expected ~-5 dB at 14kHz, got {hi_gain:.2} dB"
        );
    }

    #[test]
    fn mute_ramps_smoothly_to_silence() {
        let shared = SharedDspParams::new(ProfileDspParams::default());
        let mut proc = ProfileProcessor::new(shared.clone(), SR);

        let mut warmup = generate_stereo_sine(440.0, 0.5, 480);
        proc.process_interleaved_stereo(&mut warmup);

        shared.update(ProfileDspParams {
            volume: 1.0,
            muted: true,
            eq: EqConfig::flat(),
        });

        // After ~60 ms (2880 frames), smoothed gain should reach exact 0.
        let mut buf = generate_stereo_sine(440.0, 0.5, 4800);
        let meter = proc.process_interleaved_stereo(&mut buf);
        let tail_max = buf[4000 * 2..]
            .iter()
            .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
        assert!(
            tail_max < 1e-5,
            "Expected silent tail after mute, got {tail_max}"
        );
        assert!(meter.peak_l.is_finite() && meter.peak_r.is_finite());
    }

    #[test]
    fn soft_limiter_prevents_hard_clipping() {
        let shared = SharedDspParams::new(ProfileDspParams {
            volume: 2.0,
            muted: false,
            eq: EqConfig {
                enabled: true,
                preamp_db: 12.0,
                bands: EqConfig::flat().bands,
            },
        });
        let mut proc = ProfileProcessor::new(shared, SR);

        let mut hot = generate_stereo_sine(440.0, 0.8, 4800);
        let meter = proc.process_interleaved_stereo(&mut hot);

        let max_sample = hot.iter().fold(0.0_f32, |acc, &s| acc.max(s.abs()));
        assert!(
            max_sample < 1.0,
            "Limiter should stay strictly below 1.0, got {max_sample}"
        );
        assert!(
            meter.clipped,
            "Meter should report clipping engagement on hot signal"
        );
    }

    #[test]
    fn stereo_channels_remain_isolated() {
        let shared = SharedDspParams::new(ProfileDspParams {
            volume: 1.0,
            muted: false,
            eq: preset_by_id("warm-music").unwrap().config,
        });
        let mut proc = ProfileProcessor::new(shared, SR);

        let mut buf = vec![0.0_f32; 4800 * 2];
        for n in 0..4800 {
            buf[n * 2] = 0.25 * (2.0 * PI * 500.0 * n as f32 / SR).sin();
            buf[n * 2 + 1] = 0.0;
        }
        proc.process_interleaved_stereo(&mut buf);

        let right_max = buf
            .as_chunks::<2>()
            .0
            .iter()
            .fold(0.0_f32, |acc, f| acc.max(f[1].abs()));
        assert_eq!(
            right_max, 0.0,
            "Right channel should remain completely silent"
        );
    }

    #[test]
    fn all_builtin_presets_are_stable() {
        for preset in builtin_presets() {
            let shared = SharedDspParams::new(ProfileDspParams {
                volume: 1.0,
                muted: false,
                eq: preset.config.clone(),
            });
            let mut proc = ProfileProcessor::new(shared, SR);
            let mut impulse = vec![0.0_f32; 4096 * 2];
            impulse[0] = 1.0;
            impulse[1] = 1.0;
            proc.process_interleaved_stereo(&mut impulse);
            assert!(
                impulse.iter().all(|s| s.is_finite() && s.abs() < 1.0),
                "Preset {} produced non-finite or unclipped sample",
                preset.id
            );
        }
    }
}
