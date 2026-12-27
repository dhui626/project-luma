use crate::metadata::RawMetadata;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Bayer / CFA color filter array descriptor.
/// Channel codes: 0 = Red, 1 = Green, 2 = Blue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CfaPattern {
    Rggb,
    Bggr,
    Grbg,
    Gbrg,
    Custom {
        width: usize,
        height: usize,
        pattern: Vec<u8>,
    },
}

impl CfaPattern {
    #[inline]
    pub fn color_at(&self, x: usize, y: usize) -> usize {
        match self {
            CfaPattern::Rggb => match (y & 1, x & 1) {
                (0, 0) => 0,
                (0, 1) | (1, 0) => 1,
                _ => 2,
            },
            CfaPattern::Bggr => match (y & 1, x & 1) {
                (0, 0) => 2,
                (0, 1) | (1, 0) => 1,
                _ => 0,
            },
            CfaPattern::Grbg => match (y & 1, x & 1) {
                (0, 0) | (1, 1) => 1,
                (0, 1) => 0,
                _ => 2,
            },
            CfaPattern::Gbrg => match (y & 1, x & 1) {
                (0, 0) | (1, 1) => 1,
                (0, 1) => 2,
                _ => 0,
            },
            CfaPattern::Custom {
                width,
                height,
                pattern,
            } => {
                if *width == 0 || *height == 0 || pattern.is_empty() {
                    return 1;
                }
                let idx = (y % *height) * (*width) + (x % *width);
                pattern.get(idx).copied().unwrap_or(1).min(2) as usize
            }
        }
    }

    pub fn is_bayer_2x2(&self) -> bool {
        matches!(
            self,
            CfaPattern::Rggb | CfaPattern::Bggr | CfaPattern::Grbg | CfaPattern::Gbrg
        )
    }

    /// Shift CFA pattern origin when cropping by (dx, dy).
    pub fn shifted(&self, dx: usize, dy: usize) -> Self {
        if self.is_bayer_2x2() {
            let mut pat = [0u8; 4];
            for y in 0..2 {
                for x in 0..2 {
                    pat[y * 2 + x] = self.color_at(x + dx, y + dy) as u8;
                }
            }
            Self::from_2x2(pat)
        } else if let CfaPattern::Custom {
            width,
            height,
            pattern,
        } = self
        {
            let mut out = vec![1u8; width * height];
            for y in 0..*height {
                for x in 0..*width {
                    out[y * width + x] = self.color_at(x + dx, y + dy) as u8;
                }
            }
            let _ = pattern;
            CfaPattern::Custom {
                width: *width,
                height: *height,
                pattern: out,
            }
        } else {
            self.clone()
        }
    }

    pub fn from_2x2(pat: [u8; 4]) -> Self {
        match pat {
            [0, 1, 1, 2] => CfaPattern::Rggb,
            [2, 1, 1, 0] => CfaPattern::Bggr,
            [1, 0, 2, 1] => CfaPattern::Grbg,
            [1, 2, 0, 1] => CfaPattern::Gbrg,
            _ => CfaPattern::Custom {
                width: 2,
                height: 2,
                pattern: pat.to_vec(),
            },
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            CfaPattern::Rggb => "RGGB",
            CfaPattern::Bggr => "BGGR",
            CfaPattern::Grbg => "GRBG",
            CfaPattern::Gbrg => "GBRG",
            CfaPattern::Custom { .. } => "Custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SensorLayout {
    Bayer(CfaPattern),
    LinearRgb,
    LinearGray,
    NonBayerCfa(CfaPattern),
}

impl SensorLayout {
    pub fn is_mosaic(&self) -> bool {
        matches!(self, SensorLayout::Bayer(_) | SensorLayout::NonBayerCfa(_))
    }

    pub fn display_name(&self) -> String {
        match self {
            SensorLayout::Bayer(p) => format!("Bayer ({})", p.name()),
            SensorLayout::LinearRgb => "Linear RGB (Pre-demosaiced)".to_string(),
            SensorLayout::LinearGray => "Monochrome Linear".to_string(),
            SensorLayout::NonBayerCfa(p) => format!("CFA ({})", p.name()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Orientation {
    #[default]
    Normal = 1,
    FlipH = 2,
    Rotate180 = 3,
    FlipV = 4,
    Transpose = 5,
    Rotate90 = 6,
    Transverse = 7,
    Rotate270 = 8,
}

impl Orientation {
    pub fn from_exif(val: u16) -> Self {
        match val {
            2 => Orientation::FlipH,
            3 => Orientation::Rotate180,
            4 => Orientation::FlipV,
            5 => Orientation::Transpose,
            6 => Orientation::Rotate90,
            7 => Orientation::Transverse,
            8 => Orientation::Rotate270,
            _ => Orientation::Normal,
        }
    }

    pub fn to_exif(self) -> u16 {
        self as u16
    }

    pub fn swaps_axes(self) -> bool {
        matches!(
            self,
            Orientation::Transpose
                | Orientation::Rotate90
                | Orientation::Transverse
                | Orientation::Rotate270
        )
    }
}

/// Raw pixel buffer as decoded from sensor / DNG container.
#[derive(Debug, Clone)]
pub enum RawData {
    U16(Vec<u16>),
    F32(Vec<f32>),
}

impl RawData {
    pub fn len(&self) -> usize {
        match self {
            RawData::U16(v) => v.len(),
            RawData::F32(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug, Clone)]
pub struct RawImage {
    pub data: RawData,
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub layout: SensorLayout,
    pub metadata: RawMetadata,
}

/// Interleaved 3-channel RGB floating-point image (scene-referred or display-referred).
#[derive(Debug, Clone)]
pub struct ImageF32 {
    pub width: usize,
    pub height: usize,
    /// Interleaved [R, G, B, R, G, B, ...], length = width * height * 3.
    pub data: Vec<f32>,
}

impl ImageF32 {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            data: vec![0.0; width * height * 3],
        }
    }

    pub fn from_vec(width: usize, height: usize, data: Vec<f32>) -> Self {
        assert_eq!(data.len(), width * height * 3);
        Self {
            width,
            height,
            data,
        }
    }

    #[inline]
    pub fn pixel(&self, x: usize, y: usize) -> [f32; 3] {
        let i = (y * self.width + x) * 3;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }

    #[inline]
    pub fn set_pixel(&mut self, x: usize, y: usize, rgb: [f32; 3]) {
        let i = (y * self.width + x) * 3;
        self.data[i] = rgb[0];
        self.data[i + 1] = rgb[1];
        self.data[i + 2] = rgb[2];
    }

    #[inline]
    pub fn pixel_clamped(&self, x: isize, y: isize) -> [f32; 3] {
        let cx = x.clamp(0, self.width as isize - 1) as usize;
        let cy = y.clamp(0, self.height as isize - 1) as usize;
        self.pixel(cx, cy)
    }

    pub fn crop(&self, x0: usize, y0: usize, w: usize, h: usize) -> Self {
        let x0 = x0.min(self.width);
        let y0 = y0.min(self.height);
        let w = w.min(self.width - x0);
        let h = h.min(self.height - y0);
        let mut out = ImageF32::new(w, h);
        for y in 0..h {
            let src_start = ((y0 + y) * self.width + x0) * 3;
            let dst_start = y * w * 3;
            out.data[dst_start..dst_start + w * 3]
                .copy_from_slice(&self.data[src_start..src_start + w * 3]);
        }
        out
    }

    pub fn apply_orientation(&self, orientation: Orientation) -> Self {
        if orientation == Orientation::Normal {
            return self.clone();
        }
        let (out_w, out_h) = if orientation.swaps_axes() {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };
        let mut out = ImageF32::new(out_w, out_h);
        let src_w = self.width;
        let src_h = self.height;
        out.data
            .par_chunks_mut(out_w * 3)
            .enumerate()
            .for_each(|(dy, row)| {
                for dx in 0..out_w {
                    let (sx, sy) = match orientation {
                        Orientation::Normal => (dx, dy),
                        Orientation::FlipH => (src_w - 1 - dx, dy),
                        Orientation::Rotate180 => (src_w - 1 - dx, src_h - 1 - dy),
                        Orientation::FlipV => (dx, src_h - 1 - dy),
                        Orientation::Transpose => (dy, dx),
                        Orientation::Rotate90 => (dy, src_h - 1 - dx),
                        Orientation::Transverse => (src_w - 1 - dy, src_h - 1 - dx),
                        Orientation::Rotate270 => (src_w - 1 - dy, dx),
                    };
                    let si = (sy * src_w + sx) * 3;
                    let di = dx * 3;
                    row[di] = self.data[si];
                    row[di + 1] = self.data[si + 1];
                    row[di + 2] = self.data[si + 2];
                }
            });
        out
    }

    /// Fast area-averaged downsampling for analysis and proxy preview generation.
    pub fn downsample_box(&self, target_w: usize, target_h: usize) -> Self {
        let target_w = target_w.max(1);
        let target_h = target_h.max(1);
        if target_w == self.width && target_h == self.height {
            return self.clone();
        }
        let mut out = ImageF32::new(target_w, target_h);
        let sx_scale = self.width as f32 / target_w as f32;
        let sy_scale = self.height as f32 / target_h as f32;
        let src_w = self.width;
        let src_h = self.height;

        out.data
            .par_chunks_mut(target_w * 3)
            .enumerate()
            .for_each(|(dy, row)| {
                let y0 = (dy as f32 * sy_scale).floor() as usize;
                let y1 = (((dy + 1) as f32 * sy_scale).ceil() as usize)
                    .max(y0 + 1)
                    .min(src_h);
                for dx in 0..target_w {
                    let x0 = (dx as f32 * sx_scale).floor() as usize;
                    let x1 = (((dx + 1) as f32 * sx_scale).ceil() as usize)
                        .max(x0 + 1)
                        .min(src_w);
                    let mut sum = [0.0f32; 3];
                    let mut count = 0.0f32;
                    for sy in y0..y1 {
                        let base = sy * src_w * 3;
                        for sx in x0..x1 {
                            let i = base + sx * 3;
                            sum[0] += self.data[i];
                            sum[1] += self.data[i + 1];
                            sum[2] += self.data[i + 2];
                            count += 1.0;
                        }
                    }
                    let inv = 1.0 / count.max(1.0);
                    let di = dx * 3;
                    row[di] = sum[0] * inv;
                    row[di + 1] = sum[1] * inv;
                    row[di + 2] = sum[2] * inv;
                }
            });
        out
    }

    /// High-quality separable Lanczos-3 resampling for final output resizing.
    pub fn resize_lanczos3(&self, target_w: usize, target_h: usize) -> Self {
        let target_w = target_w.max(1);
        let target_h = target_h.max(1);
        if target_w == self.width && target_h == self.height {
            return self.clone();
        }
        let a = 3.0f32;
        let lanczos = |x: f32| -> f32 {
            let ax = x.abs();
            if ax < 1e-6 {
                1.0
            } else if ax >= a {
                0.0
            } else {
                let px = std::f32::consts::PI * ax;
                let px_a = px / a;
                (px.sin() / px) * (px_a.sin() / px_a)
            }
        };

        // Pass 1: horizontal
        let mut tmp = ImageF32::new(target_w, self.height);
        let scale_x = self.width as f32 / target_w as f32;
        let filter_scale_x = scale_x.max(1.0);
        let radius_x = (a * filter_scale_x).ceil() as isize;

        let x_taps: Vec<(usize, Vec<(usize, f32)>)> = (0..target_w)
            .map(|dx| {
                let center = (dx as f32 + 0.5) * scale_x - 0.5;
                let left = (center.floor() as isize - radius_x).max(0);
                let right = (center.ceil() as isize + radius_x).min(self.width as isize - 1);
                let mut taps = Vec::with_capacity((right - left + 1).max(0) as usize);
                let mut wsum = 0.0f32;
                for sx in left..=right {
                    let w = lanczos((sx as f32 - center) / filter_scale_x);
                    if w.abs() > 1e-7 {
                        taps.push((sx as usize, w));
                        wsum += w;
                    }
                }
                if wsum.abs() > 1e-7 {
                    for (_, w) in &mut taps {
                        *w /= wsum;
                    }
                } else {
                    let sx = center.round().clamp(0.0, (self.width - 1) as f32) as usize;
                    taps.push((sx, 1.0));
                }
                (dx, taps)
            })
            .collect();

        tmp.data
            .par_chunks_mut(target_w * 3)
            .enumerate()
            .for_each(|(y, out_row)| {
                let src_row = &self.data[y * self.width * 3..(y + 1) * self.width * 3];
                for (dx, taps) in &x_taps {
                    let mut acc = [0.0f32; 3];
                    for &(sx, w) in taps {
                        let si = sx * 3;
                        acc[0] += src_row[si] * w;
                        acc[1] += src_row[si + 1] * w;
                        acc[2] += src_row[si + 2] * w;
                    }
                    let di = dx * 3;
                    out_row[di] = acc[0];
                    out_row[di + 1] = acc[1];
                    out_row[di + 2] = acc[2];
                }
            });

        // Pass 2: vertical
        let mut out = ImageF32::new(target_w, target_h);
        let scale_y = self.height as f32 / target_h as f32;
        let filter_scale_y = scale_y.max(1.0);
        let radius_y = (a * filter_scale_y).ceil() as isize;

        let y_taps: Vec<Vec<(usize, f32)>> = (0..target_h)
            .map(|dy| {
                let center = (dy as f32 + 0.5) * scale_y - 0.5;
                let top = (center.floor() as isize - radius_y).max(0);
                let bottom = (center.ceil() as isize + radius_y).min(self.height as isize - 1);
                let mut taps = Vec::with_capacity((bottom - top + 1).max(0) as usize);
                let mut wsum = 0.0f32;
                for sy in top..=bottom {
                    let w = lanczos((sy as f32 - center) / filter_scale_y);
                    if w.abs() > 1e-7 {
                        taps.push((sy as usize, w));
                        wsum += w;
                    }
                }
                if wsum.abs() > 1e-7 {
                    for (_, w) in &mut taps {
                        *w /= wsum;
                    }
                } else {
                    let sy = center.round().clamp(0.0, (self.height - 1) as f32) as usize;
                    taps.push((sy, 1.0));
                }
                taps
            })
            .collect();

        out.data
            .par_chunks_mut(target_w * 3)
            .enumerate()
            .for_each(|(dy, out_row)| {
                let taps = &y_taps[dy];
                for x in 0..target_w {
                    let mut acc = [0.0f32; 3];
                    for &(sy, w) in taps {
                        let si = (sy * target_w + x) * 3;
                        acc[0] += tmp.data[si] * w;
                        acc[1] += tmp.data[si + 1] * w;
                        acc[2] += tmp.data[si + 2] * w;
                    }
                    let di = x * 3;
                    out_row[di] = acc[0];
                    out_row[di + 1] = acc[1];
                    out_row[di + 2] = acc[2];
                }
            });

        out
    }

    pub fn to_planar(&self) -> PlanarImageF32 {
        let n = self.width * self.height;
        let mut r = Vec::with_capacity(n);
        let mut g = Vec::with_capacity(n);
        let mut b = Vec::with_capacity(n);
        for px in self.data.chunks_exact(3) {
            r.push(px[0]);
            g.push(px[1]);
            b.push(px[2]);
        }
        PlanarImageF32 {
            width: self.width,
            height: self.height,
            r,
            g,
            b,
        }
    }
}

/// Planar RGB floating-point image for cache/SIMD-friendly spatial filters.
#[derive(Debug, Clone)]
pub struct PlanarImageF32 {
    pub width: usize,
    pub height: usize,
    pub r: Vec<f32>,
    pub g: Vec<f32>,
    pub b: Vec<f32>,
}

impl PlanarImageF32 {
    pub fn to_interleaved(&self) -> ImageF32 {
        let n = self.width * self.height;
        let mut data = vec![0.0f32; n * 3];
        for i in 0..n {
            data[i * 3] = self.r[i];
            data[i * 3 + 1] = self.g[i];
            data[i * 3 + 2] = self.b[i];
        }
        ImageF32 {
            width: self.width,
            height: self.height,
            data,
        }
    }
}
