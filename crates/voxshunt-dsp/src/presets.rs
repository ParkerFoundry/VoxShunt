use crate::biquad::{EqBandConfig, FilterType};
use crate::eq::EqConfig;
use serde::{Deserialize, Serialize};

/// Named parametric EQ preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub config: EqConfig,
}

/// Built-in starter EQ presets modeled for gaming, music, voice chat, and media.
pub fn builtin_presets() -> Vec<EqPreset> {
    vec![
        EqPreset {
            id: "flat".into(),
            name: "Flat Reference".into(),
            description: "Neutral unity response across all bands.".into(),
            config: EqConfig::flat(),
        },
        EqPreset {
            id: "fps-footsteps".into(),
            name: "FPS Tactical".into(),
            description: "Trims sub-bass rumble and boosts 2–6 kHz spatial cues and footsteps."
                .into(),
            config: EqConfig {
                enabled: true,
                preamp_db: -2.0,
                bands: vec![
                    EqBandConfig::new(0, FilterType::LowShelf, 65.0, -4.5, 0.71),
                    EqBandConfig::new(1, FilterType::Peaking, 160.0, -2.0, 1.0),
                    EqBandConfig::new(2, FilterType::Peaking, 400.0, -1.0, 1.0),
                    EqBandConfig::new(3, FilterType::Peaking, 1000.0, 0.5, 1.0),
                    EqBandConfig::new(4, FilterType::Peaking, 2500.0, 3.5, 1.1),
                    EqBandConfig::new(5, FilterType::Peaking, 5000.0, 4.5, 1.2),
                    EqBandConfig::new(6, FilterType::Peaking, 10000.0, 2.0, 1.0),
                    EqBandConfig::new(7, FilterType::HighShelf, 14000.0, 0.5, 0.71),
                ],
            },
        },
        EqPreset {
            id: "warm-music".into(),
            name: "Warm Studio Music".into(),
            description: "Gentle low-end weight and airy treble lift for fatigue-free listening."
                .into(),
            config: EqConfig {
                enabled: true,
                preamp_db: -1.5,
                bands: vec![
                    EqBandConfig::new(0, FilterType::LowShelf, 60.0, 3.5, 0.71),
                    EqBandConfig::new(1, FilterType::Peaking, 150.0, 2.0, 0.9),
                    EqBandConfig::new(2, FilterType::Peaking, 400.0, -0.5, 1.0),
                    EqBandConfig::new(3, FilterType::Peaking, 1000.0, 0.0, 1.0),
                    EqBandConfig::new(4, FilterType::Peaking, 2500.0, 0.5, 1.0),
                    EqBandConfig::new(5, FilterType::Peaking, 5000.0, 1.5, 1.0),
                    EqBandConfig::new(6, FilterType::Peaking, 10000.0, 2.5, 0.9),
                    EqBandConfig::new(7, FilterType::HighShelf, 14000.0, 2.0, 0.71),
                ],
            },
        },
        EqPreset {
            id: "bass-boost".into(),
            name: "Sub & Bass Punch".into(),
            description: "Deep sub-bass shelf with controlled mid-bass clarity.".into(),
            config: EqConfig {
                enabled: true,
                preamp_db: -3.5,
                bands: vec![
                    EqBandConfig::new(0, FilterType::LowShelf, 65.0, 6.5, 0.71),
                    EqBandConfig::new(1, FilterType::Peaking, 140.0, 3.5, 1.0),
                    EqBandConfig::new(2, FilterType::Peaking, 350.0, -1.5, 1.1),
                    EqBandConfig::new(3, FilterType::Peaking, 1000.0, 0.0, 1.0),
                    EqBandConfig::new(4, FilterType::Peaking, 2500.0, 0.5, 1.0),
                    EqBandConfig::new(5, FilterType::Peaking, 5000.0, 1.0, 1.0),
                    EqBandConfig::new(6, FilterType::Peaking, 10000.0, 1.5, 1.0),
                    EqBandConfig::new(7, FilterType::HighShelf, 14000.0, 1.0, 0.71),
                ],
            },
        },
        EqPreset {
            id: "vocal-clarity".into(),
            name: "Vox Clarity (Chat)".into(),
            description:
                "High-passes desk rumble and lifts speech intelligibility for Discord/comms.".into(),
            config: EqConfig {
                enabled: true,
                preamp_db: -1.0,
                bands: vec![
                    EqBandConfig::new(0, FilterType::HighPass, 85.0, 0.0, 0.71),
                    EqBandConfig::new(1, FilterType::Peaking, 180.0, -2.5, 1.0),
                    EqBandConfig::new(2, FilterType::Peaking, 450.0, -1.5, 1.0),
                    EqBandConfig::new(3, FilterType::Peaking, 1200.0, 1.5, 1.0),
                    EqBandConfig::new(4, FilterType::Peaking, 2800.0, 3.5, 1.1),
                    EqBandConfig::new(5, FilterType::Peaking, 5000.0, 2.0, 1.2),
                    EqBandConfig::new(6, FilterType::Peaking, 9000.0, -1.5, 1.2),
                    EqBandConfig::new(7, FilterType::HighShelf, 14000.0, -2.0, 0.71),
                ],
            },
        },
        EqPreset {
            id: "late-night".into(),
            name: "Late Night".into(),
            description: "Softens harsh highs and booming lows for low-volume listening.".into(),
            config: EqConfig {
                enabled: true,
                preamp_db: 0.0,
                bands: vec![
                    EqBandConfig::new(0, FilterType::LowShelf, 70.0, -3.5, 0.71),
                    EqBandConfig::new(1, FilterType::Peaking, 150.0, 1.5, 0.9),
                    EqBandConfig::new(2, FilterType::Peaking, 400.0, 1.0, 1.0),
                    EqBandConfig::new(3, FilterType::Peaking, 1000.0, 1.5, 1.0),
                    EqBandConfig::new(4, FilterType::Peaking, 2500.0, 1.0, 1.0),
                    EqBandConfig::new(5, FilterType::Peaking, 5000.0, -1.5, 1.0),
                    EqBandConfig::new(6, FilterType::Peaking, 10000.0, -3.0, 1.0),
                    EqBandConfig::new(7, FilterType::HighShelf, 14000.0, -4.0, 0.71),
                ],
            },
        },
    ]
}

/// Look up a built-in preset by ID.
pub fn preset_by_id(id: &str) -> Option<EqPreset> {
    builtin_presets().into_iter().find(|p| p.id == id)
}
