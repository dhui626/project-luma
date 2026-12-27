use crate::image::Orientation;
use serde::{Deserialize, Serialize};

/// DNG GainMap opcode (Opcode ID = 9) for spatially varying lens shading / flat-field correction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GainMap {
    pub top: u32,
    pub left: u32,
    pub bottom: u32,
    pub right: u32,
    pub plane: u32,
    pub planes: u32,
    pub row_pitch: u32,
    pub col_pitch: u32,
    pub map_points_v: u32,
    pub map_points_h: u32,
    pub map_spacing_v: f64,
    pub map_spacing_h: f64,
    pub map_origin_v: f64,
    pub map_origin_h: f64,
    pub map_planes: u32,
    pub gains: Vec<f32>,
}

impl GainMap {
    /// Bilinearly evaluate gain factor at normalized coordinates within the opcode rectangle.
    #[inline]
    pub fn sample(&self, row: usize, col: usize, plane_idx: usize) -> f32 {
        if self.map_points_v == 0 || self.map_points_h == 0 || self.gains.is_empty() {
            return 1.0;
        }
        let r = row as f64;
        let c = col as f64;
        let top = self.top as f64;
        let left = self.left as f64;
        let h_span = (self.bottom.saturating_sub(self.top)).max(1) as f64;
        let w_span = (self.right.saturating_sub(self.left)).max(1) as f64;

        let v_norm = ((r - top) / h_span - self.map_origin_v) / self.map_spacing_v.max(1e-9);
        let h_norm = ((c - left) / w_span - self.map_origin_h) / self.map_spacing_h.max(1e-9);

        let v_max = (self.map_points_v - 1) as f64;
        let h_max = (self.map_points_h - 1) as f64;
        let vf = v_norm.clamp(0.0, v_max);
        let hf = h_norm.clamp(0.0, h_max);

        let v0 = (vf.floor() as usize).min(self.map_points_v as usize - 1);
        let v1 = (v0 + 1).min(self.map_points_v as usize - 1);
        let h0 = (hf.floor() as usize).min(self.map_points_h as usize - 1);
        let h1 = (h0 + 1).min(self.map_points_h as usize - 1);

        let dv = (vf - v0 as f64) as f32;
        let dh = (hf - h0 as f64) as f32;

        let mp = (self.map_planes as usize).max(1);
        let p = plane_idx.min(mp - 1);
        let cols = self.map_points_h as usize;

        let get = |vi: usize, hi: usize| -> f32 {
            let idx = (vi * cols + hi) * mp + p;
            self.gains.get(idx).copied().unwrap_or(1.0)
        };

        let g00 = get(v0, h0);
        let g01 = get(v0, h1);
        let g10 = get(v1, h0);
        let g11 = get(v1, h1);

        let top_val = g00 * (1.0 - dh) + g01 * dh;
        let bot_val = g10 * (1.0 - dh) + g11 * dh;
        top_val * (1.0 - dv) + bot_val * dv
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddedPreviewInfo {
    pub index: usize,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub byte_len: usize,
    pub offset: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawMetadata {
    pub make: Option<String>,
    pub model: Option<String>,
    pub unique_camera_model: Option<String>,
    pub software: Option<String>,
    pub lens_model: Option<String>,
    pub input_format: String,
    pub decoder_backend: String,

    pub iso: Option<u32>,
    pub exposure_time_s: Option<f64>,
    pub f_number: Option<f64>,
    pub focal_length_mm: Option<f64>,
    pub focal_length_35mm: Option<u16>,
    pub exposure_bias_ev: Option<f64>,
    pub datetime_original: Option<String>,
    pub orientation: Orientation,

    pub raw_width: usize,
    pub raw_height: usize,
    pub bits_per_sample: u16,
    pub is_linear_dng: bool,
    pub is_floating_point: bool,
    pub dng_version: Option<[u8; 4]>,

    /// Per-CFA-phase or per-channel black levels [R/0, G1/1, G2/2, B/3]
    pub black_level: [f32; 4],
    pub black_level_repeat_dim: (usize, usize),
    pub black_level_grid: Option<Vec<f32>>,
    /// Per-channel saturation white levels
    pub white_level: [f32; 4],
    pub linearization_table: Option<Vec<f32>>,

    /// Active area [top, left, bottom, right] in raw sensor coordinates
    pub active_area: Option<[usize; 4]>,
    /// DefaultCropOrigin [x, y] relative to active area
    pub default_crop_origin: Option<[f32; 2]>,
    /// DefaultCropSize [w, h]
    pub default_crop_size: Option<[f32; 2]>,

    /// DNG AsShotNeutral in camera native coordinates
    pub as_shot_neutral: Option<[f32; 3]>,
    /// Camera WB multipliers [R, G, B, G2] normalized with G=1.0
    pub as_shot_wb_multipliers: Option<[f32; 4]>,
    pub analog_balance: [f32; 3],

    /// DNG ColorMatrix1 (XYZ_D50 -> Camera)
    pub color_matrix_1: Option<[[f32; 3]; 3]>,
    /// DNG ColorMatrix2 (XYZ_D50 -> Camera)
    pub color_matrix_2: Option<[[f32; 3]; 3]>,
    /// DNG ForwardMatrix1 (WB Camera -> XYZ_D50)
    pub forward_matrix_1: Option<[[f32; 3]; 3]>,
    /// DNG ForwardMatrix2 (WB Camera -> XYZ_D50)
    pub forward_matrix_2: Option<[[f32; 3]; 3]>,
    pub camera_calibration_1: Option<[[f32; 3]; 3]>,
    pub camera_calibration_2: Option<[[f32; 3]; 3]>,
    pub calibration_illuminant_1: Option<u16>,
    pub calibration_illuminant_2: Option<u16>,
    pub baseline_exposure: f32,
    pub profile_name: Option<String>,

    /// DNG NoiseProfile pairs (S_i, O_i): variance(x) = S_i * x + O_i for x in [0, 1]
    pub noise_profile: Option<Vec<(f64, f64)>>,
    pub gain_maps: Vec<GainMap>,
    /// FixVignetteRadial coefficients [k0, k1, k2, k3, k4, cx, cy]
    pub vignette_radial: Option<[f64; 7]>,
    /// FixBadPixelsList coordinates (row, col)
    pub bad_pixels: Vec<(usize, usize)>,

    pub embedded_previews: Vec<EmbeddedPreviewInfo>,
    pub has_gps: bool,
}

impl Default for RawMetadata {
    fn default() -> Self {
        Self {
            make: None,
            model: None,
            unique_camera_model: None,
            software: None,
            lens_model: None,
            input_format: "Unknown".to_string(),
            decoder_backend: "native".to_string(),
            iso: None,
            exposure_time_s: None,
            f_number: None,
            focal_length_mm: None,
            focal_length_35mm: None,
            exposure_bias_ev: None,
            datetime_original: None,
            orientation: Orientation::Normal,
            raw_width: 0,
            raw_height: 0,
            bits_per_sample: 16,
            is_linear_dng: false,
            is_floating_point: false,
            dng_version: None,
            black_level: [0.0; 4],
            black_level_repeat_dim: (1, 1),
            black_level_grid: None,
            white_level: [65535.0; 4],
            linearization_table: None,
            active_area: None,
            default_crop_origin: None,
            default_crop_size: None,
            as_shot_neutral: None,
            as_shot_wb_multipliers: None,
            analog_balance: [1.0, 1.0, 1.0],
            color_matrix_1: None,
            color_matrix_2: None,
            forward_matrix_1: None,
            forward_matrix_2: None,
            camera_calibration_1: None,
            camera_calibration_2: None,
            calibration_illuminant_1: None,
            calibration_illuminant_2: None,
            baseline_exposure: 0.0,
            profile_name: None,
            noise_profile: None,
            gain_maps: Vec::new(),
            vignette_radial: None,
            bad_pixels: Vec::new(),
            embedded_previews: Vec::new(),
            has_gps: false,
        }
    }
}

impl RawMetadata {
    pub fn camera_display_name(&self) -> String {
        if let Some(u) = &self.unique_camera_model {
            if !u.trim().is_empty() {
                return u.trim().to_string();
            }
        }
        match (&self.make, &self.model) {
            (Some(make), Some(model)) => {
                let m = make.trim();
                let mo = model.trim();
                if mo.to_lowercase().starts_with(&m.to_lowercase()) {
                    mo.to_string()
                } else {
                    format!("{m} {mo}")
                }
            }
            (None, Some(model)) => model.trim().to_string(),
            (Some(make), None) => make.trim().to_string(),
            (None, None) => "Unknown Camera".to_string(),
        }
    }
}
