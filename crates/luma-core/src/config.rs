use crate::error::{LumaError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum RenderingMode {
    #[default]
    Natural,
    Vivid,
}

impl RenderingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            RenderingMode::Natural => "natural",
            RenderingMode::Vivid => "vivid",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum QualityMode {
    Fast,
    #[default]
    Normal,
    Max,
}

impl QualityMode {
    pub fn as_str(self) -> &'static str {
        match self {
            QualityMode::Fast => "fast",
            QualityMode::Normal => "normal",
            QualityMode::Max => "max",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DemosaicAlgorithm {
    #[default]
    Auto,
    Bilinear,
    Vng,
    Rcd,
    Amaze,
    Lmmse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum HighlightRecoveryMode {
    #[default]
    Auto,
    Off,
    Clip,
    Ratio,
    InpaintOpposed,
    GuidedLaplacian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DenoiseAlgorithm {
    #[default]
    Auto,
    Off,
    Fast,
    Wavelet,
    WaveletNlm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ToneMapAlgorithm {
    #[default]
    Auto,
    Agx,
    Sigmoid,
    Filmic,
    Reinhard,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum WhiteBalanceMode {
    #[default]
    Camera,
    Auto,
    GrayWorld,
    ShadesOfGray,
    GrayEdge,
    RobustNeutral,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ToggleAuto {
    #[default]
    Auto,
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum OutputColorSpace {
    #[default]
    Srgb,
    DisplayP3,
    AdobeRgb,
    Rec2020,
    LinearRec2020,
    LinearSrgb,
}

impl OutputColorSpace {
    pub fn as_str(self) -> &'static str {
        match self {
            OutputColorSpace::Srgb => "sRGB",
            OutputColorSpace::DisplayP3 => "Display P3",
            OutputColorSpace::AdobeRgb => "Adobe RGB",
            OutputColorSpace::Rec2020 => "Rec. 2020",
            OutputColorSpace::LinearRec2020 => "Linear Rec. 2020",
            OutputColorSpace::LinearSrgb => "Linear sRGB",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum OutputFormat {
    #[default]
    Jpeg,
    Png,
    Tiff,
    Avif,
    Webp,
}

impl OutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            OutputFormat::Jpeg => "jpg",
            OutputFormat::Png => "png",
            OutputFormat::Tiff => "tiff",
            OutputFormat::Avif => "avif",
            OutputFormat::Webp => "webp",
        }
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => Some(OutputFormat::Jpeg),
            "png" => Some(OutputFormat::Png),
            "tif" | "tiff" => Some(OutputFormat::Tiff),
            "avif" => Some(OutputFormat::Avif),
            "webp" => Some(OutputFormat::Webp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BitDepth {
    #[default]
    Bit8,
    Bit16,
    Float32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResizeSpec {
    LongEdge(u32),
    FitBox { width: u32, height: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Adjustments {
    /// Relative exposure in EV [-5.0, +5.0]
    pub exposure: f32,
    /// Optional absolute color temperature in Kelvin [2000, 25000]
    pub temperature: Option<f32>,
    /// Optional green-magenta tint [-100, +100]
    pub tint: Option<f32>,
    /// Relative warmth [-100, +100]
    pub warmth: f32,
    /// Contrast [-100, +100]
    pub contrast: f32,
    /// Highlights [-100, +100]
    pub highlights: f32,
    /// Shadows [-100, +100]
    pub shadows: f32,
    /// Whites [-100, +100]
    pub whites: f32,
    /// Blacks [-100, +100]
    pub blacks: f32,
    /// Saturation [-100, +100]
    pub saturation: f32,
    /// Vibrance [-100, +100]
    pub vibrance: f32,
    /// Clarity (midtone local contrast) [-100, +100]
    pub clarity: f32,
    /// Texture (fine microcontrast) [-100, +100]
    pub texture: f32,
    /// Local contrast (local tone mapping strength bias) [-100, +100]
    pub local_contrast: f32,
    /// Dehaze [-100, +100]
    pub dehaze: f32,
    /// Explicit sharpening override: None = auto, Some(0.0) = off, Some(0..100)
    pub sharpen: Option<f32>,
    /// Explicit denoising override: None = auto, Some(0.0) = off, Some(0..100)
    pub denoise: Option<f32>,
    /// Rendering mode strength [0.0, 100.0] (default 100.0)
    pub strength: f32,
}

impl Default for Adjustments {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            temperature: None,
            tint: None,
            warmth: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            saturation: 0.0,
            vibrance: 0.0,
            clarity: 0.0,
            texture: 0.0,
            local_contrast: 0.0,
            dehaze: 0.0,
            sharpen: None,
            denoise: None,
            strength: 100.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputOptions {
    pub format: OutputFormat,
    pub quality: u8,
    pub depth: BitDepth,
    pub color_space: OutputColorSpace,
    pub resize: Option<ResizeSpec>,
    pub allow_upscale: bool,
    pub strip_metadata: bool,
    pub strip_location: bool,
    pub embed_icc: bool,
}

impl Default for OutputOptions {
    fn default() -> Self {
        Self {
            format: OutputFormat::Jpeg,
            quality: 95,
            depth: BitDepth::Bit8,
            color_space: OutputColorSpace::Srgb,
            resize: None,
            allow_upscale: false,
            strip_metadata: false,
            strip_location: false,
            embed_icc: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DevelopmentConfig {
    pub mode: RenderingMode,
    pub quality_mode: QualityMode,
    pub auto_enabled: bool,
    pub global_only: bool,
    /// When true, `resolved_auto` values are used directly without re-running automatic analysis.
    pub use_resolved_auto: bool,

    pub demosaic: DemosaicAlgorithm,
    pub highlight_recovery: HighlightRecoveryMode,
    pub denoise_algorithm: DenoiseAlgorithm,
    pub tone_map: ToneMapAlgorithm,
    pub white_balance: WhiteBalanceMode,
    pub lens_correction: ToggleAuto,
    pub chromatic_aberration: ToggleAuto,
    pub hot_pixel_correction: ToggleAuto,
    /// Optional explicit white balance multipliers [R, G, B] (used by recipes or calibration tests)
    pub wb_multipliers_override: Option<[f32; 3]>,
    /// Bypass creative rendering & tone mapping for colorimetric calibration verification
    pub calibration_passthrough: bool,

    pub adjustments: Adjustments,
    pub output: OutputOptions,
    /// Optional pre-resolved automatic decisions (set when loading a saved Recipe)
    pub resolved_auto: Option<AutoDecisions>,
}

impl Default for DevelopmentConfig {
    fn default() -> Self {
        Self {
            mode: RenderingMode::Natural,
            quality_mode: QualityMode::Normal,
            auto_enabled: true,
            global_only: false,
            use_resolved_auto: false,
            demosaic: DemosaicAlgorithm::Auto,
            highlight_recovery: HighlightRecoveryMode::Auto,
            denoise_algorithm: DenoiseAlgorithm::Auto,
            tone_map: ToneMapAlgorithm::Auto,
            white_balance: WhiteBalanceMode::Camera,
            lens_correction: ToggleAuto::Auto,
            chromatic_aberration: ToggleAuto::Auto,
            hot_pixel_correction: ToggleAuto::Auto,
            wb_multipliers_override: None,
            calibration_passthrough: false,
            adjustments: Adjustments::default(),
            output: OutputOptions::default(),
            resolved_auto: None,
        }
    }
}

impl DevelopmentConfig {
    pub fn validate(&self) -> Result<()> {
        let a = &self.adjustments;
        if !(-6.0..=6.0).contains(&a.exposure) || !a.exposure.is_finite() {
            return Err(LumaError::InvalidParameter(format!(
                "exposure must be between -6.0 and +6.0 EV (got {})",
                a.exposure
            )));
        }
        if let Some(t) = a.temperature {
            if !(1500.0..=30000.0).contains(&t) || !t.is_finite() {
                return Err(LumaError::InvalidParameter(format!(
                    "temperature must be between 1500 and 30000 K (got {t})"
                )));
            }
        }
        if !(0.0..=100.0).contains(&a.strength) {
            return Err(LumaError::InvalidParameter(format!(
                "strength must be in 0..=100 (got {})",
                a.strength
            )));
        }
        if self.output.quality == 0 || self.output.quality > 100 {
            return Err(LumaError::InvalidParameter(format!(
                "output quality must be in 1..=100 (got {})",
                self.output.quality
            )));
        }
        if self.output.depth == BitDepth::Float32 && self.output.format != OutputFormat::Tiff {
            return Err(LumaError::InvalidParameter(
                "32-bit floating-point output is only supported for TIFF format".to_string(),
            ));
        }
        if self.output.depth == BitDepth::Bit16
            && !matches!(self.output.format, OutputFormat::Png | OutputFormat::Tiff)
        {
            return Err(LumaError::InvalidParameter(
                "16-bit depth is only supported for PNG and TIFF formats".to_string(),
            ));
        }
        Ok(())
    }
}

/// Measured scene-referred image statistics from Stage 7 analysis.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SceneAnalysis {
    pub p01_luma: f32,
    pub p05_luma: f32,
    pub p10_luma: f32,
    pub p50_luma: f32,
    pub p90_luma: f32,
    pub p95_luma: f32,
    pub p99_luma: f32,
    pub log_mean_luma: f32,
    pub dynamic_range_ev: f32,
    pub highlight_clip_pct: f32,
    pub shadow_clip_pct: f32,
    pub per_channel_clip_pct: [f32; 3],
    pub estimated_noise_sigma: f32,
    pub estimated_cct_k: f32,
    pub estimated_tint_duv: f32,
    pub mean_chroma: f32,
    pub p95_chroma: f32,
    pub edge_density: f32,
    pub skin_tone_fraction: f32,
    pub scene_class: String,
    pub scene_confidence: f32,
}

/// Concrete automatically selected development decisions (stored in Recipes & Reports).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoDecisions {
    pub exposure_ev: f32,
    pub contrast: f32,
    pub highlight_compression: f32,
    pub shadow_lift: f32,
    pub black_point: f32,
    pub local_adaptation_strength: f32,
    pub denoise_luma_strength: f32,
    pub denoise_chroma_strength: f32,
    pub sharpen_strength: f32,
    pub wb_adaptation_factor: f32,
    pub saturation_bias: f32,
    pub candidates_evaluated: usize,
    pub selected_demosaic: String,
    pub selected_highlight_recovery: String,
    pub selected_denoise: String,
    pub selected_tone_map: String,
}

impl Default for AutoDecisions {
    fn default() -> Self {
        Self {
            exposure_ev: 0.0,
            contrast: 0.0,
            highlight_compression: 0.0,
            shadow_lift: 0.0,
            black_point: 0.0,
            local_adaptation_strength: 0.0,
            denoise_luma_strength: 0.0,
            denoise_chroma_strength: 0.0,
            sharpen_strength: 0.0,
            wb_adaptation_factor: 1.0,
            saturation_bias: 0.0,
            candidates_evaluated: 0,
            selected_demosaic: "rcd".to_string(),
            selected_highlight_recovery: "inpaint-opposed".to_string(),
            selected_denoise: "wavelet".to_string(),
            selected_tone_map: "agx".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StageTimings {
    pub decode_ms: f64,
    pub sensor_prep_ms: f64,
    pub highlight_recovery_ms: f64,
    pub demosaic_ms: f64,
    pub color_calibration_ms: f64,
    pub denoise_ms: f64,
    pub analysis_auto_ms: f64,
    pub tone_map_ms: f64,
    pub creative_style_ms: f64,
    pub detail_ms: f64,
    pub output_transform_ms: f64,
    pub encode_ms: f64,
    pub total_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DevelopmentReport {
    pub engine_version: String,
    pub camera: String,
    pub input_format: String,
    pub sensor_layout: String,
    pub input_resolution: [usize; 2],
    pub output_resolution: [usize; 2],
    pub iso: Option<u32>,
    pub rendering_mode: RenderingMode,
    pub quality_mode: QualityMode,
    pub color_space: OutputColorSpace,
    pub wb_multipliers: [f32; 3],
    pub analysis: SceneAnalysis,
    pub decisions: AutoDecisions,
    pub timings: StageTimings,
}
