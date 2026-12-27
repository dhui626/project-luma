mod batch;
mod commands;

use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use luma_core::{
    BitDepth, DemosaicAlgorithm, DenoiseAlgorithm, DevelopmentConfig, HighlightRecoveryMode,
    OutputColorSpace, OutputFormat, QualityMode, RenderingMode, ResizeSpec, ToggleAuto,
    ToneMapAlgorithm, WhiteBalanceMode, ENGINE_VERSION,
};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "luma",
    version = ENGINE_VERSION,
    about = "Local-first computational RAW photography development engine",
    long_about = "Luma develops RAW and DNG photographs into full-resolution, color-managed images with zero manual configuration.\n\nExample:\n  luma photo.dng\n  luma photo.dng --mode vivid --strength 75 -o vivid.jpg\n  luma ./DCIM -r -o ./developed --jobs 4",
    args_conflicts_with_subcommands = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<SubCommand>,

    /// Input RAW/DNG files or directories (use '-' for stdin)
    #[arg(value_name = "INPUT")]
    pub inputs: Vec<PathBuf>,

    /// Output file path, output directory, or '-' for binary stdout
    #[arg(short = 'o', long = "output", value_name = "PATH")]
    pub output: Option<PathBuf>,

    /// Recursively process input directories
    #[arg(short = 'r', long = "recursive")]
    pub recursive: bool,

    /// Overwrite existing output files (never modifies original RAW inputs)
    #[arg(long = "overwrite", conflicts_with_all = ["skip_existing", "unique"])]
    pub overwrite: bool,

    /// Skip inputs whose output file already exists
    #[arg(long = "skip-existing", conflicts_with_all = ["overwrite", "unique"])]
    pub skip_existing: bool,

    /// Automatically append a numeric suffix when output file already exists
    #[arg(long = "unique", conflicts_with_all = ["overwrite", "skip_existing"])]
    pub unique: bool,

    /// Output filename template for batch mode (supports {stem}, {mode}, {ext})
    #[arg(long = "template", value_name = "PATTERN")]
    pub template: Option<String>,

    /// Photographic rendering mode
    #[arg(long = "mode", value_enum, default_value = "natural")]
    pub mode: CliMode,

    /// Rendering mode intensity (0..100)
    #[arg(long = "strength", default_value_t = 100.0)]
    pub strength: f32,

    /// Computational quality tier
    #[arg(long = "quality-mode", value_enum, default_value = "normal")]
    pub quality_mode: CliQualityMode,

    /// Disable automatic development analysis and decisions
    #[arg(long = "no-auto")]
    pub no_auto: bool,

    /// Disable local edge-aware tone mapping (global tone curve only)
    #[arg(long = "global-only")]
    pub global_only: bool,

    // --- Basic photographic adjustments (allow negative numbers!) ---
    /// Exposure adjustment in EV (-6.0 to +6.0)
    #[arg(long = "exposure", allow_hyphen_values = true)]
    pub exposure: Option<f32>,

    /// Absolute color temperature in Kelvin (2000 to 25000)
    #[arg(long = "temperature")]
    pub temperature: Option<f32>,

    /// Green-magenta tint (-100 to +100)
    #[arg(long = "tint", allow_hyphen_values = true)]
    pub tint: Option<f32>,

    /// Relative warmth shift (-100 to +100)
    #[arg(long = "warmth", allow_hyphen_values = true)]
    pub warmth: Option<f32>,

    /// Contrast (-100 to +100)
    #[arg(long = "contrast", allow_hyphen_values = true)]
    pub contrast: Option<f32>,

    /// Highlights adjustment (-100 to +100)
    #[arg(long = "highlights", allow_hyphen_values = true)]
    pub highlights: Option<f32>,

    /// Shadows adjustment (-100 to +100)
    #[arg(long = "shadows", allow_hyphen_values = true)]
    pub shadows: Option<f32>,

    /// Whites adjustment (-100 to +100)
    #[arg(long = "whites", allow_hyphen_values = true)]
    pub whites: Option<f32>,

    /// Blacks adjustment (-100 to +100)
    #[arg(long = "blacks", allow_hyphen_values = true)]
    pub blacks: Option<f32>,

    /// Saturation (-100 to +100)
    #[arg(long = "saturation", allow_hyphen_values = true)]
    pub saturation: Option<f32>,

    /// Vibrance (-100 to +100)
    #[arg(long = "vibrance", allow_hyphen_values = true)]
    pub vibrance: Option<f32>,

    /// Clarity midtone local contrast (-100 to +100)
    #[arg(long = "clarity", allow_hyphen_values = true)]
    pub clarity: Option<f32>,

    /// Texture fine microcontrast (-100 to +100)
    #[arg(long = "texture", allow_hyphen_values = true)]
    pub texture: Option<f32>,

    /// Local tone adaptation strength bias (-100 to +100)
    #[arg(long = "local-contrast", allow_hyphen_values = true)]
    pub local_contrast: Option<f32>,

    /// Atmospheric dehaze (-100 to +100)
    #[arg(long = "dehaze", allow_hyphen_values = true)]
    pub dehaze: Option<f32>,

    /// Sharpening strength ('auto', 'off', or 0..100)
    #[arg(long = "sharpen")]
    pub sharpen: Option<String>,

    /// Denoising strength or algorithm ('auto', 'off', 0..100, 'fast', 'wavelet', 'wavelet-nlm')
    #[arg(long = "denoise")]
    pub denoise: Option<String>,

    // --- Advanced algorithm selection ---
    /// Demosaicing algorithm
    #[arg(long = "demosaic", value_enum)]
    pub demosaic: Option<CliDemosaic>,

    /// Highlight reconstruction method
    #[arg(long = "highlight-recovery", value_enum)]
    pub highlight_recovery: Option<CliHighlight>,

    /// Global tone mapping operator
    #[arg(long = "tone-map", value_enum)]
    pub tone_map: Option<CliToneMap>,

    /// White balance method
    #[arg(long = "white-balance", value_enum)]
    pub white_balance: Option<CliWhiteBalance>,

    /// Lens shading / GainMap correction (auto|on|off)
    #[arg(long = "lens-correction", value_enum)]
    pub lens_correction: Option<CliToggle>,

    /// Lateral chromatic aberration suppression (auto|on|off)
    #[arg(long = "chromatic-aberration", value_enum)]
    pub chromatic_aberration: Option<CliToggle>,

    /// Compute backend
    #[arg(long = "backend", default_value = "cpu")]
    pub backend: String,

    /// Calibration passthrough (bypass tone curve & creative style for Delta-E calibration measurement)
    #[arg(long = "calibration-passthrough", hide = true)]
    pub calibration_passthrough: bool,

    // --- Output controls ---
    /// Output image format (inferred from -o extension when omitted, else jpeg)
    #[arg(long = "format", value_enum)]
    pub format: Option<CliFormat>,

    /// Compression quality for JPEG/AVIF (1..100, default 95)
    #[arg(long = "quality")]
    pub quality: Option<u8>,

    /// Output bit depth (8, 16, or 32f for TIFF)
    #[arg(long = "depth")]
    pub depth: Option<String>,

    /// Output color space
    #[arg(long = "colorspace", value_enum)]
    pub colorspace: Option<CliColorSpace>,

    /// Resize output preserving aspect ratio (e.g. '2048' for long edge or '1920x1080' fit box)
    #[arg(long = "resize")]
    pub resize: Option<String>,

    /// Allow upscaling when --resize exceeds native resolution
    #[arg(long = "allow-upscale")]
    pub allow_upscale: bool,

    /// Strip all EXIF photographic metadata from output
    #[arg(long = "strip-metadata")]
    pub strip_metadata: bool,

    /// Strip GPS/location metadata while preserving photographic EXIF
    #[arg(long = "strip-location")]
    pub strip_location: bool,

    /// Omit embedded ICC color profile
    #[arg(long = "no-icc")]
    pub no_icc: bool,

    // --- Recipes & Presets ---
    /// Apply a built-in preset name or path to a .toml preset file
    #[arg(long = "preset")]
    pub preset: Option<String>,

    /// Reproduce a saved .toml recipe file
    #[arg(long = "recipe")]
    pub recipe: Option<PathBuf>,

    /// Save the resolved development recipe to a .toml file
    #[arg(long = "save-recipe")]
    pub save_recipe: Option<PathBuf>,

    // --- Comparison & sweep tools ---
    /// Generate a labeled comparison contact sheet (e.g. 'natural,vivid' or 'embedded,natural,vivid')
    #[arg(long = "compare")]
    pub compare: Option<String>,

    /// Generate a labeled parameter sweep sheet (e.g. 'exposure=-1:1:0.25' or 'contrast=-30:30:10')
    #[arg(long = "sweep")]
    pub sweep: Option<String>,

    /// Optional crop region 'X,Y,W,H' for 100% crop comparison sheets
    #[arg(long = "compare-crop")]
    pub compare_crop: Option<String>,

    /// Include pixel-aligned amplified difference map when comparing two variants
    #[arg(long = "diff")]
    pub diff: bool,

    // --- Execution & reporting ---
    /// Parallel file jobs in batch mode
    #[arg(long = "jobs", short = 'j')]
    pub jobs: Option<usize>,

    /// Worker threads for internal Rayon pool
    #[arg(long = "threads")]
    pub threads: Option<usize>,

    /// Show planned actions without decoding or writing files
    #[arg(long = "dry-run")]
    pub dry_run: bool,

    /// Print detailed scene analysis, automatic decisions, and stage timings
    #[arg(long = "explain")]
    pub explain: bool,

    /// Emit structured JSON output
    #[arg(long = "json")]
    pub json: bool,

    /// Suppress non-error output
    #[arg(short = 'q', long = "quiet")]
    pub quiet: bool,

    /// Enable verbose diagnostics
    #[arg(short = 'v', long = "verbose")]
    pub verbose: bool,
}

#[derive(Subcommand, Debug)]
pub enum SubCommand {
    /// Inspect RAW metadata, sensor properties, and DNG calibration matrices
    Info {
        /// Path to RAW or DNG file
        file: PathBuf,
        /// Emit structured JSON output
        #[arg(long = "json")]
        json: bool,
    },
    /// List or extract embedded camera previews without recompression
    Preview {
        /// Path to RAW or DNG file
        file: PathBuf,
        /// Output path for extracted preview JPEG
        #[arg(short = 'o', long = "output")]
        output: Option<PathBuf>,
        /// List available embedded previews and resolutions
        #[arg(long = "list")]
        list: bool,
        /// Specific preview index to extract
        #[arg(long = "index")]
        index: Option<usize>,
        /// Emit JSON output
        #[arg(long = "json")]
        json: bool,
    },
    /// List all implemented processing algorithms and compatibility
    Algorithms {
        /// Emit structured JSON output
        #[arg(long = "json")]
        json: bool,
    },
    /// List built-in and user photographic presets
    Presets {
        /// Emit structured JSON output
        #[arg(long = "json")]
        json: bool,
    },
    /// Check system capabilities, CPU cores, codecs, and optional tools
    Doctor {
        /// Emit structured JSON output
        #[arg(long = "json")]
        json: bool,
    },
    /// Run reproducible stage-by-stage timing benchmarks
    Benchmark {
        /// Optional RAW/DNG file to benchmark (uses synthetic 12 MP Bayer image if omitted)
        file: Option<PathBuf>,
        /// Number of timed iterations per quality mode
        #[arg(long = "runs", default_value_t = 3)]
        runs: usize,
        /// Emit structured JSON output
        #[arg(long = "json")]
        json: bool,
    },
    /// Launch the local offline Web UI server
    Serve {
        /// File or directory to authorize and open (defaults to current directory)
        path: Option<PathBuf>,
        /// Bind host (defaults to 127.0.0.1 for local-only security)
        #[arg(long = "host", default_value = "127.0.0.1")]
        host: String,
        /// Port to listen on
        #[arg(long = "port", default_value_t = 7860)]
        port: u16,
        /// Automatically open the Web UI URL in the system default browser (xdg-open / open)
        #[arg(long = "open")]
        open: bool,
    },
    /// Generate shell completion script
    Completions {
        /// Target shell
        shell: Shell,
    },
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum CliMode {
    Natural,
    Vivid,
}
impl From<CliMode> for RenderingMode {
    fn from(v: CliMode) -> Self {
        match v {
            CliMode::Natural => RenderingMode::Natural,
            CliMode::Vivid => RenderingMode::Vivid,
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum CliQualityMode {
    Fast,
    Normal,
    Max,
}
impl From<CliQualityMode> for QualityMode {
    fn from(v: CliQualityMode) -> Self {
        match v {
            CliQualityMode::Fast => QualityMode::Fast,
            CliQualityMode::Normal => QualityMode::Normal,
            CliQualityMode::Max => QualityMode::Max,
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum CliDemosaic {
    Auto,
    Bilinear,
    Vng,
    Rcd,
    Amaze,
    Lmmse,
}
impl From<CliDemosaic> for DemosaicAlgorithm {
    fn from(v: CliDemosaic) -> Self {
        match v {
            CliDemosaic::Auto => DemosaicAlgorithm::Auto,
            CliDemosaic::Bilinear => DemosaicAlgorithm::Bilinear,
            CliDemosaic::Vng => DemosaicAlgorithm::Vng,
            CliDemosaic::Rcd => DemosaicAlgorithm::Rcd,
            CliDemosaic::Amaze => DemosaicAlgorithm::Amaze,
            CliDemosaic::Lmmse => DemosaicAlgorithm::Lmmse,
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum CliHighlight {
    Auto,
    Off,
    Clip,
    Ratio,
    #[value(name = "inpaint-opposed")]
    InpaintOpposed,
    #[value(name = "guided-laplacian", alias = "guided")]
    GuidedLaplacian,
}
impl From<CliHighlight> for HighlightRecoveryMode {
    fn from(v: CliHighlight) -> Self {
        match v {
            CliHighlight::Auto => HighlightRecoveryMode::Auto,
            CliHighlight::Off => HighlightRecoveryMode::Off,
            CliHighlight::Clip => HighlightRecoveryMode::Clip,
            CliHighlight::Ratio => HighlightRecoveryMode::Ratio,
            CliHighlight::InpaintOpposed => HighlightRecoveryMode::InpaintOpposed,
            CliHighlight::GuidedLaplacian => HighlightRecoveryMode::GuidedLaplacian,
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum CliToneMap {
    Auto,
    Agx,
    Sigmoid,
    Filmic,
    Reinhard,
    Linear,
}
impl From<CliToneMap> for ToneMapAlgorithm {
    fn from(v: CliToneMap) -> Self {
        match v {
            CliToneMap::Auto => ToneMapAlgorithm::Auto,
            CliToneMap::Agx => ToneMapAlgorithm::Agx,
            CliToneMap::Sigmoid => ToneMapAlgorithm::Sigmoid,
            CliToneMap::Filmic => ToneMapAlgorithm::Filmic,
            CliToneMap::Reinhard => ToneMapAlgorithm::Reinhard,
            CliToneMap::Linear => ToneMapAlgorithm::Linear,
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum CliWhiteBalance {
    Camera,
    Auto,
    #[value(name = "gray-world")]
    GrayWorld,
    #[value(name = "shades-of-gray")]
    ShadesOfGray,
    #[value(name = "gray-edge")]
    GrayEdge,
    #[value(name = "robust-neutral")]
    RobustNeutral,
}
impl From<CliWhiteBalance> for WhiteBalanceMode {
    fn from(v: CliWhiteBalance) -> Self {
        match v {
            CliWhiteBalance::Camera => WhiteBalanceMode::Camera,
            CliWhiteBalance::Auto => WhiteBalanceMode::Auto,
            CliWhiteBalance::GrayWorld => WhiteBalanceMode::GrayWorld,
            CliWhiteBalance::ShadesOfGray => WhiteBalanceMode::ShadesOfGray,
            CliWhiteBalance::GrayEdge => WhiteBalanceMode::GrayEdge,
            CliWhiteBalance::RobustNeutral => WhiteBalanceMode::RobustNeutral,
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum CliToggle {
    Auto,
    On,
    Off,
}
impl From<CliToggle> for ToggleAuto {
    fn from(v: CliToggle) -> Self {
        match v {
            CliToggle::Auto => ToggleAuto::Auto,
            CliToggle::On => ToggleAuto::On,
            CliToggle::Off => ToggleAuto::Off,
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum CliFormat {
    #[value(alias = "jpg")]
    Jpeg,
    Png,
    #[value(alias = "tif")]
    Tiff,
    Avif,
    Webp,
}
impl From<CliFormat> for OutputFormat {
    fn from(v: CliFormat) -> Self {
        match v {
            CliFormat::Jpeg => OutputFormat::Jpeg,
            CliFormat::Png => OutputFormat::Png,
            CliFormat::Tiff => OutputFormat::Tiff,
            CliFormat::Avif => OutputFormat::Avif,
            CliFormat::Webp => OutputFormat::Webp,
        }
    }
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum CliColorSpace {
    Srgb,
    #[value(name = "display-p3")]
    DisplayP3,
    #[value(name = "adobe-rgb")]
    AdobeRgb,
    Rec2020,
    #[value(name = "linear-rec2020")]
    LinearRec2020,
    #[value(name = "linear-srgb")]
    LinearSrgb,
}
impl From<CliColorSpace> for OutputColorSpace {
    fn from(v: CliColorSpace) -> Self {
        match v {
            CliColorSpace::Srgb => OutputColorSpace::Srgb,
            CliColorSpace::DisplayP3 => OutputColorSpace::DisplayP3,
            CliColorSpace::AdobeRgb => OutputColorSpace::AdobeRgb,
            CliColorSpace::Rec2020 => OutputColorSpace::Rec2020,
            CliColorSpace::LinearRec2020 => OutputColorSpace::LinearRec2020,
            CliColorSpace::LinearSrgb => OutputColorSpace::LinearSrgb,
        }
    }
}

pub fn parse_resize(s: &str) -> luma_core::Result<ResizeSpec> {
    if let Some((ws, hs)) = s.split_once('x').or_else(|| s.split_once('X')) {
        let w = ws.parse::<u32>().map_err(|_| {
            luma_core::LumaError::InvalidParameter(format!("Invalid resize width in '{s}'"))
        })?;
        let h = hs.parse::<u32>().map_err(|_| {
            luma_core::LumaError::InvalidParameter(format!("Invalid resize height in '{s}'"))
        })?;
        if w == 0 || h == 0 {
            return Err(luma_core::LumaError::InvalidParameter(
                "Resize dimensions must be > 0".to_string(),
            ));
        }
        Ok(ResizeSpec::FitBox {
            width: w,
            height: h,
        })
    } else {
        let edge = s.parse::<u32>().map_err(|_| {
            luma_core::LumaError::InvalidParameter(format!(
                "Invalid --resize '{s}': expected integer long-edge (e.g. 2048) or WxH (e.g. 1920x1080)"
            ))
        })?;
        if edge == 0 {
            return Err(luma_core::LumaError::InvalidParameter(
                "Resize edge must be > 0".to_string(),
            ));
        }
        Ok(ResizeSpec::LongEdge(edge))
    }
}

pub fn build_config_from_cli(cli: &Cli) -> luma_core::Result<DevelopmentConfig> {
    if cli.backend != "cpu" {
        return Err(luma_core::LumaError::InvalidParameter(format!(
            "Backend '{}' is not available on this build (supported: cpu)",
            cli.backend
        )));
    }

    // Precedence: Built-in defaults -> Preset -> Recipe -> Explicit CLI overrides
    let mut cfg = DevelopmentConfig::default();

    if let Some(ref preset_arg) = cli.preset {
        let p_path = PathBuf::from(preset_arg);
        if p_path.exists() {
            let preset = luma_core::Preset::from_toml_file(&p_path)?;
            preset.apply_to(&mut cfg);
        } else {
            let presets = luma_core::Preset::all_presets();
            let found = presets
                .into_iter()
                .find(|p| p.name.eq_ignore_ascii_case(preset_arg))
                .ok_or_else(|| {
                    luma_core::LumaError::Recipe(format!(
                        "Unknown preset '{preset_arg}'. Run `luma presets` to list available presets."
                    ))
                })?;
            found.apply_to(&mut cfg);
        }
    }

    if let Some(ref recipe_path) = cli.recipe {
        let recipe = luma_core::Recipe::load_toml(recipe_path)?;
        cfg = recipe.config;
    }

    // Explicit CLI overrides
    if cli.recipe.is_none() && cli.preset.is_none() {
        cfg.mode = cli.mode.into();
        cfg.adjustments.strength = cli.strength;
    } else {
        // Override mode/strength if user explicitly passed non-default values
        if !matches!(cli.mode, CliMode::Natural) {
            cfg.mode = cli.mode.into();
        }
        if (cli.strength - 100.0).abs() > 1e-4 {
            cfg.adjustments.strength = cli.strength;
        }
    }

    cfg.quality_mode = cli.quality_mode.into();
    if cli.no_auto {
        cfg.auto_enabled = false;
        cfg.use_resolved_auto = false;
    }
    if cli.global_only {
        cfg.global_only = true;
    }
    if cli.calibration_passthrough {
        cfg.calibration_passthrough = true;
    }

    if let Some(v) = cli.exposure {
        cfg.adjustments.exposure = v;
    }
    if let Some(v) = cli.temperature {
        cfg.adjustments.temperature = Some(v);
    }
    if let Some(v) = cli.tint {
        cfg.adjustments.tint = Some(v);
    }
    if let Some(v) = cli.warmth {
        cfg.adjustments.warmth = v;
    }
    if let Some(v) = cli.contrast {
        cfg.adjustments.contrast = v;
    }
    if let Some(v) = cli.highlights {
        cfg.adjustments.highlights = v;
    }
    if let Some(v) = cli.shadows {
        cfg.adjustments.shadows = v;
    }
    if let Some(v) = cli.whites {
        cfg.adjustments.whites = v;
    }
    if let Some(v) = cli.blacks {
        cfg.adjustments.blacks = v;
    }
    if let Some(v) = cli.saturation {
        cfg.adjustments.saturation = v;
    }
    if let Some(v) = cli.vibrance {
        cfg.adjustments.vibrance = v;
    }
    if let Some(v) = cli.clarity {
        cfg.adjustments.clarity = v;
    }
    if let Some(v) = cli.texture {
        cfg.adjustments.texture = v;
    }
    if let Some(v) = cli.local_contrast {
        cfg.adjustments.local_contrast = v;
    }
    if let Some(v) = cli.dehaze {
        cfg.adjustments.dehaze = v;
    }

    if let Some(ref s) = cli.sharpen {
        match s.to_ascii_lowercase().as_str() {
            "auto" => cfg.adjustments.sharpen = None,
            "off" | "none" => cfg.adjustments.sharpen = Some(0.0),
            other => {
                let v = other.parse::<f32>().map_err(|_| {
                    luma_core::LumaError::InvalidParameter(format!(
                        "Invalid --sharpen '{s}': expected 'auto', 'off', or 0..100"
                    ))
                })?;
                cfg.adjustments.sharpen = Some(v.clamp(0.0, 100.0));
            }
        }
    }

    if let Some(ref d) = cli.denoise {
        match d.to_ascii_lowercase().as_str() {
            "auto" => {
                cfg.denoise_algorithm = DenoiseAlgorithm::Auto;
                cfg.adjustments.denoise = None;
            }
            "off" | "none" => {
                cfg.denoise_algorithm = DenoiseAlgorithm::Off;
                cfg.adjustments.denoise = Some(0.0);
            }
            "fast" => cfg.denoise_algorithm = DenoiseAlgorithm::Fast,
            "wavelet" => cfg.denoise_algorithm = DenoiseAlgorithm::Wavelet,
            "wavelet-nlm" | "nlm" => cfg.denoise_algorithm = DenoiseAlgorithm::WaveletNlm,
            other => {
                let v = other.parse::<f32>().map_err(|_| {
                    luma_core::LumaError::InvalidParameter(format!(
                        "Invalid --denoise '{d}': expected 'auto', 'off', 0..100, 'fast', 'wavelet', or 'wavelet-nlm'"
                    ))
                })?;
                cfg.adjustments.denoise = Some(v.clamp(0.0, 100.0));
            }
        }
    }

    if let Some(v) = cli.demosaic {
        cfg.demosaic = v.into();
    }
    if let Some(v) = cli.highlight_recovery {
        cfg.highlight_recovery = v.into();
    }
    if let Some(v) = cli.tone_map {
        cfg.tone_map = v.into();
    }
    if let Some(v) = cli.white_balance {
        cfg.white_balance = v.into();
    }
    if let Some(v) = cli.lens_correction {
        cfg.lens_correction = v.into();
    }
    if let Some(v) = cli.chromatic_aberration {
        cfg.chromatic_aberration = v.into();
    }

    if let Some(fmt) = cli.format {
        cfg.output.format = fmt.into();
    } else if let Some(ref out) = cli.output {
        if out.as_os_str() != "-" {
            if let Some(ext) = out.extension().and_then(|e| e.to_str()) {
                if let Some(inferred) = OutputFormat::from_extension(ext) {
                    cfg.output.format = inferred;
                }
            }
        }
    }

    if let Some(q) = cli.quality {
        cfg.output.quality = q;
    }
    if let Some(ref depth) = cli.depth {
        cfg.output.depth = match depth.to_ascii_lowercase().as_str() {
            "8" => BitDepth::Bit8,
            "16" => BitDepth::Bit16,
            "32" | "32f" | "f32" | "float" => BitDepth::Float32,
            _ => {
                return Err(luma_core::LumaError::InvalidParameter(format!(
                    "Invalid --depth '{depth}': expected 8, 16, or 32f"
                )))
            }
        };
    }
    if let Some(cs) = cli.colorspace {
        cfg.output.color_space = cs.into();
    }
    if let Some(ref rs) = cli.resize {
        cfg.output.resize = Some(parse_resize(rs)?);
    }
    cfg.output.allow_upscale = cli.allow_upscale;
    cfg.output.strip_metadata = cli.strip_metadata;
    cfg.output.strip_location = cli.strip_location;
    if cli.no_icc {
        cfg.output.embed_icc = false;
    }

    cfg.validate()?;
    Ok(cfg)
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    if let Some(threads) = cli.threads {
        if threads > 0 {
            let _ = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build_global();
        }
    }

    let result = match &cli.command {
        Some(SubCommand::Info { file, json }) => commands::cmd_info(file, *json),
        Some(SubCommand::Preview {
            file,
            output,
            list,
            index,
            json,
        }) => commands::cmd_preview(file, output.as_deref(), *list, *index, *json),
        Some(SubCommand::Algorithms { json }) => commands::cmd_algorithms(*json),
        Some(SubCommand::Presets { json }) => commands::cmd_presets(*json),
        Some(SubCommand::Doctor { json }) => commands::cmd_doctor(*json),
        Some(SubCommand::Benchmark { file, runs, json }) => {
            commands::cmd_benchmark(file.as_deref(), *runs, *json)
        }
        Some(SubCommand::Serve {
            path,
            host,
            port,
            open,
        }) => commands::cmd_serve(path.as_deref(), host, *port, *open),
        Some(SubCommand::Completions { shell }) => {
            let mut cmd = Cli::command();
            clap_complete::generate(*shell, &mut cmd, "luma", &mut std::io::stdout());
            Ok(())
        }
        None => {
            if cli.inputs.is_empty() {
                let mut cmd = Cli::command();
                let _ = cmd.print_help();
                eprintln!();
                return ExitCode::from(2);
            }
            batch::run_develop_command(&cli)
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
