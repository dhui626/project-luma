use crate::MAX_DECODE_PIXELS;
use flate2::read::ZlibDecoder;
use luma_core::{
    CfaPattern, EmbeddedPreviewInfo, GainMap, LumaError, Orientation, RawData, RawImage,
    RawMetadata, Result, SensorLayout,
};
use std::collections::HashMap;
use std::io::Read;

// Standard TIFF / EXIF / DNG Tag IDs
const TAG_NEW_SUBFILE_TYPE: u16 = 254;
const TAG_IMAGE_WIDTH: u16 = 256;
const TAG_IMAGE_LENGTH: u16 = 257;
const TAG_BITS_PER_SAMPLE: u16 = 258;
const TAG_COMPRESSION: u16 = 259;
const TAG_PHOTOMETRIC: u16 = 262;
const TAG_MAKE: u16 = 271;
const TAG_MODEL: u16 = 272;
const TAG_STRIP_OFFSETS: u16 = 273;
const TAG_ORIENTATION: u16 = 274;
const TAG_SAMPLES_PER_PIXEL: u16 = 277;
const TAG_ROWS_PER_STRIP: u16 = 278;
const TAG_STRIP_BYTE_COUNTS: u16 = 279;
const TAG_PLANAR_CONFIG: u16 = 284;
const TAG_SOFTWARE: u16 = 305;
const TAG_PREDICTOR: u16 = 317;
const TAG_TILE_WIDTH: u16 = 322;
const TAG_TILE_LENGTH: u16 = 323;
const TAG_TILE_OFFSETS: u16 = 324;
const TAG_TILE_BYTE_COUNTS: u16 = 325;
const TAG_SUB_IFDS: u16 = 330;
const TAG_SAMPLE_FORMAT: u16 = 339;
const TAG_JPEG_INTERCHANGE_OFFSET: u16 = 513;
const TAG_JPEG_INTERCHANGE_LENGTH: u16 = 514;
const TAG_CFA_REPEAT_DIM: u16 = 33421;
const TAG_CFA_PATTERN: u16 = 33422;
const TAG_EXPOSURE_TIME: u16 = 33434;
const TAG_F_NUMBER: u16 = 33437;
const TAG_EXIF_IFD: u16 = 34665;
const TAG_GPS_IFD: u16 = 34853;
const TAG_ISO_SPEED: u16 = 34855;
const TAG_DATETIME_ORIGINAL: u16 = 36867;
const TAG_EXPOSURE_BIAS: u16 = 37380;
const TAG_FOCAL_LENGTH: u16 = 37386;
const TAG_FOCAL_LENGTH_35MM: u16 = 41989;
const TAG_LENS_MODEL: u16 = 42036;

// DNG-specific Tags
const TAG_DNG_VERSION: u16 = 50706;
const TAG_UNIQUE_CAMERA_MODEL: u16 = 50708;
const TAG_LINEARIZATION_TABLE: u16 = 50712;
const TAG_BLACK_LEVEL_REPEAT_DIM: u16 = 50713;
const TAG_BLACK_LEVEL: u16 = 50714;
const TAG_WHITE_LEVEL: u16 = 50717;
const TAG_DEFAULT_CROP_ORIGIN: u16 = 50719;
const TAG_DEFAULT_CROP_SIZE: u16 = 50720;
const TAG_COLOR_MATRIX_1: u16 = 50721;
const TAG_COLOR_MATRIX_2: u16 = 50722;
const TAG_CAMERA_CALIB_1: u16 = 50723;
const TAG_CAMERA_CALIB_2: u16 = 50724;
const TAG_ANALOG_BALANCE: u16 = 50727;
const TAG_AS_SHOT_NEUTRAL: u16 = 50728;
const TAG_BASELINE_EXPOSURE: u16 = 50730;
const TAG_CALIB_ILLUMINANT_1: u16 = 50778;
const TAG_CALIB_ILLUMINANT_2: u16 = 50779;
const TAG_ACTIVE_AREA: u16 = 50829;
const TAG_PROFILE_NAME: u16 = 50936;
const TAG_FORWARD_MATRIX_1: u16 = 50964;
const TAG_FORWARD_MATRIX_2: u16 = 50965;
const TAG_OPCODE_LIST_1: u16 = 51008;
const TAG_OPCODE_LIST_2: u16 = 51009;
const TAG_OPCODE_LIST_3: u16 = 51022;
const TAG_NOISE_PROFILE: u16 = 51041;

#[derive(Debug, Clone, Copy)]
enum Endian {
    Little,
    Big,
}

impl Endian {
    #[inline]
    fn u16(self, b: &[u8]) -> u16 {
        match self {
            Endian::Little => u16::from_le_bytes([b[0], b[1]]),
            Endian::Big => u16::from_be_bytes([b[0], b[1]]),
        }
    }
    #[inline]
    fn i16(self, b: &[u8]) -> i16 {
        match self {
            Endian::Little => i16::from_le_bytes([b[0], b[1]]),
            Endian::Big => i16::from_be_bytes([b[0], b[1]]),
        }
    }
    #[inline]
    fn u32(self, b: &[u8]) -> u32 {
        match self {
            Endian::Little => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            Endian::Big => u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
        }
    }
    #[inline]
    fn i32(self, b: &[u8]) -> i32 {
        match self {
            Endian::Little => i32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            Endian::Big => i32::from_be_bytes([b[0], b[1], b[2], b[3]]),
        }
    }
    #[inline]
    fn f32(self, b: &[u8]) -> f32 {
        f32::from_bits(self.u32(b))
    }
    #[inline]
    fn f64(self, b: &[u8]) -> f64 {
        let bits = match self {
            Endian::Little => u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
            Endian::Big => u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
        };
        f64::from_bits(bits)
    }
}

#[derive(Debug, Clone)]
struct IfdEntry {
    field_type: u16,
    count: u32,
    raw_bytes: Vec<u8>,
}

impl IfdEntry {
    fn as_u32_vec(&self, e: Endian) -> Vec<u32> {
        let mut out = Vec::with_capacity(self.count as usize);
        match self.field_type {
            1 | 7 => {
                for &b in self.raw_bytes.iter().take(self.count as usize) {
                    out.push(b as u32);
                }
            }
            3 => {
                for ch in self.raw_bytes.chunks_exact(2).take(self.count as usize) {
                    out.push(e.u16(ch) as u32);
                }
            }
            4 | 13 => {
                for ch in self.raw_bytes.chunks_exact(4).take(self.count as usize) {
                    out.push(e.u32(ch));
                }
            }
            _ => {}
        }
        out
    }

    fn as_f64_vec(&self, e: Endian) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.count as usize);
        match self.field_type {
            1 | 7 => {
                for &b in self.raw_bytes.iter().take(self.count as usize) {
                    out.push(b as f64);
                }
            }
            3 => {
                for ch in self.raw_bytes.chunks_exact(2).take(self.count as usize) {
                    out.push(e.u16(ch) as f64);
                }
            }
            4 => {
                for ch in self.raw_bytes.chunks_exact(4).take(self.count as usize) {
                    out.push(e.u32(ch) as f64);
                }
            }
            5 => {
                // RATIONAL (u32/u32)
                for ch in self.raw_bytes.chunks_exact(8).take(self.count as usize) {
                    let num = e.u32(&ch[0..4]) as f64;
                    let den = e.u32(&ch[4..8]) as f64;
                    out.push(if den.abs() > 1e-12 { num / den } else { 0.0 });
                }
            }
            8 => {
                for ch in self.raw_bytes.chunks_exact(2).take(self.count as usize) {
                    out.push(e.i16(ch) as f64);
                }
            }
            9 => {
                for ch in self.raw_bytes.chunks_exact(4).take(self.count as usize) {
                    out.push(e.i32(ch) as f64);
                }
            }
            10 => {
                // SRATIONAL (i32/i32)
                for ch in self.raw_bytes.chunks_exact(8).take(self.count as usize) {
                    let num = e.i32(&ch[0..4]) as f64;
                    let den = e.i32(&ch[4..8]) as f64;
                    out.push(if den.abs() > 1e-12 { num / den } else { 0.0 });
                }
            }
            11 => {
                for ch in self.raw_bytes.chunks_exact(4).take(self.count as usize) {
                    out.push(e.f32(ch) as f64);
                }
            }
            12 => {
                for ch in self.raw_bytes.chunks_exact(8).take(self.count as usize) {
                    out.push(e.f64(ch));
                }
            }
            _ => {}
        }
        out
    }

    fn as_string(&self) -> String {
        let bytes = match self.raw_bytes.iter().position(|&b| b == 0) {
            Some(pos) => &self.raw_bytes[..pos],
            None => &self.raw_bytes[..],
        };
        String::from_utf8_lossy(bytes).trim().to_string()
    }
}

type Ifd = HashMap<u16, IfdEntry>;

#[derive(Debug, Clone)]
pub struct DngContainer {
    endian: Endian,
    pub is_dng: bool,
    pub metadata: RawMetadata,
    raw_ifd: Ifd,
    pub photometric: u32,
    pub compression: u32,
    pub samples_per_pixel: usize,
    pub sample_format: u32,
    pub predictor: u32,
    pub planar_config: u32,
    pub cfa_pattern: Option<CfaPattern>,
}

impl DngContainer {
    pub fn sensor_layout(&self) -> SensorLayout {
        if self.photometric == 32803 {
            let pat = self.cfa_pattern.clone().unwrap_or(CfaPattern::Rggb);
            if pat.is_bayer_2x2() {
                SensorLayout::Bayer(pat)
            } else {
                SensorLayout::NonBayerCfa(pat)
            }
        } else if self.samples_per_pixel >= 3 {
            SensorLayout::LinearRgb
        } else {
            SensorLayout::LinearGray
        }
    }
}

pub fn is_tiff_header(bytes: &[u8]) -> bool {
    if bytes.len() < 8 {
        return false;
    }
    (bytes[0] == b'I' && bytes[1] == b'I' && bytes[2] == 42 && bytes[3] == 0)
        || (bytes[0] == b'M' && bytes[1] == b'M' && bytes[2] == 0 && bytes[3] == 42)
}

fn type_size(ft: u16) -> usize {
    match ft {
        1 | 2 | 6 | 7 => 1,
        3 | 8 => 2,
        4 | 9 | 11 | 13 => 4,
        5 | 10 | 12 => 8,
        _ => 1,
    }
}

fn read_ifd(bytes: &[u8], offset: usize, e: Endian) -> Result<(Ifd, u32)> {
    if offset.checked_add(2).map_or(true, |end| end > bytes.len()) {
        return Err(LumaError::Decode("TIFF IFD offset out of bounds".to_string()));
    }
    let count = e.u16(&bytes[offset..offset + 2]) as usize;
    let table_end = offset
        .checked_add(2 + count * 12 + 4)
        .ok_or_else(|| LumaError::Decode("TIFF IFD overflow".to_string()))?;
    if table_end > bytes.len() {
        return Err(LumaError::Decode("Truncated TIFF IFD table".to_string()));
    }

    let mut map = HashMap::with_capacity(count);
    for i in 0..count {
        let pos = offset + 2 + i * 12;
        let tag = e.u16(&bytes[pos..pos + 2]);
        let field_type = e.u16(&bytes[pos + 2..pos + 4]);
        let val_count = e.u32(&bytes[pos + 4..pos + 8]);
        let total_bytes = (val_count as usize).saturating_mul(type_size(field_type));
        // Cap single metadata tag reads at 32 MB to stay safe against malformed counts
        if total_bytes > 32 * 1024 * 1024 {
            continue;
        }
        let raw_bytes = if total_bytes <= 4 {
            bytes[pos + 8..pos + 8 + total_bytes].to_vec()
        } else {
            let val_off = e.u32(&bytes[pos + 8..pos + 12]) as usize;
            if val_off
                .checked_add(total_bytes)
                .map_or(true, |end| end > bytes.len())
            {
                continue;
            }
            bytes[val_off..val_off + total_bytes].to_vec()
        };
        map.insert(
            tag,
            IfdEntry {
                field_type,
                count: val_count,
                raw_bytes,
            },
        );
    }
    let next_ifd = e.u32(&bytes[offset + 2 + count * 12..table_end]);
    Ok((map, next_ifd))
}

fn parse_mat3(entry: &IfdEntry, e: Endian) -> Option<[[f32; 3]; 3]> {
    let v = entry.as_f64_vec(e);
    if v.len() < 9 {
        return None;
    }
    Some([
        [v[0] as f32, v[1] as f32, v[2] as f32],
        [v[3] as f32, v[4] as f32, v[5] as f32],
        [v[6] as f32, v[7] as f32, v[8] as f32],
    ])
}

fn parse_opcode_list(data: &[u8], meta: &mut RawMetadata) {
    if data.len() < 4 {
        return;
    }
    let count = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let mut pos = 4usize;
    for _ in 0..count.min(64) {
        if pos + 16 > data.len() {
            break;
        }
        let opcode_id = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
        let _dng_spec_ver = u32::from_be_bytes([
            data[pos + 4],
            data[pos + 5],
            data[pos + 6],
            data[pos + 7],
        ]);
        let _flags = u32::from_be_bytes([
            data[pos + 8],
            data[pos + 9],
            data[pos + 10],
            data[pos + 11],
        ]);
        let param_len = u32::from_be_bytes([
            data[pos + 12],
            data[pos + 13],
            data[pos + 14],
            data[pos + 15],
        ]) as usize;
        pos += 16;
        if pos + param_len > data.len() {
            break;
        }
        let params = &data[pos..pos + param_len];
        pos += param_len;

        match opcode_id {
            // Opcode 3: FixVignetteRadial (7 big-endian f64 values)
            3 if params.len() >= 56 => {
                let mut c = [0.0f64; 7];
                for i in 0..7 {
                    c[i] = f64::from_be_bytes(params[i * 8..i * 8 + 8].try_into().unwrap());
                }
                meta.vignette_radial = Some(c);
            }
            // Opcode 5: FixBadPixelsList
            5 if params.len() >= 12 => {
                let bad_point_count =
                    u32::from_be_bytes(params[4..8].try_into().unwrap()) as usize;
                let mut p = 12usize;
                for _ in 0..bad_point_count.min(100_000) {
                    if p + 8 > params.len() {
                        break;
                    }
                    let row = u32::from_be_bytes(params[p..p + 4].try_into().unwrap()) as usize;
                    let col = u32::from_be_bytes(params[p + 4..p + 8].try_into().unwrap()) as usize;
                    meta.bad_pixels.push((row, col));
                    p += 8;
                }
            }
            // Opcode 9: GainMap
            9 if params.len() >= 76 => {
                let r_u32 = |o: usize| u32::from_be_bytes(params[o..o + 4].try_into().unwrap());
                let r_f64 = |o: usize| f64::from_be_bytes(params[o..o + 8].try_into().unwrap());
                let top = r_u32(0);
                let left = r_u32(4);
                let bottom = r_u32(8);
                let right = r_u32(12);
                let plane = r_u32(16);
                let planes = r_u32(20);
                let row_pitch = r_u32(24).max(1);
                let col_pitch = r_u32(28).max(1);
                let map_points_v = r_u32(32);
                let map_points_h = r_u32(36);
                let map_spacing_v = r_f64(40);
                let map_spacing_h = r_f64(48);
                let map_origin_v = r_f64(56);
                let map_origin_h = r_f64(64);
                let map_planes = r_u32(72).max(1);
                let expected = (map_points_v as usize)
                    .saturating_mul(map_points_h as usize)
                    .saturating_mul(map_planes as usize);
                if expected <= 4_000_000 && 76 + expected * 4 <= params.len() {
                    let mut gains = Vec::with_capacity(expected);
                    for i in 0..expected {
                        let o = 76 + i * 4;
                        gains.push(f32::from_be_bytes(params[o..o + 4].try_into().unwrap()));
                    }
                    meta.gain_maps.push(GainMap {
                        top,
                        left,
                        bottom,
                        right,
                        plane,
                        planes,
                        row_pitch,
                        col_pitch,
                        map_points_v,
                        map_points_h,
                        map_spacing_v,
                        map_spacing_h,
                        map_origin_v,
                        map_origin_h,
                        map_planes,
                        gains,
                    });
                }
            }
            _ => {}
        }
    }
}

/// Parse TIFF/DNG IFD tree, extract full metadata and embedded preview descriptors.
pub fn parse_dng_container(bytes: &[u8]) -> Result<DngContainer> {
    if !is_tiff_header(bytes) {
        return Err(LumaError::Decode("Not a TIFF/DNG header".to_string()));
    }
    let e = if bytes[0] == b'I' {
        Endian::Little
    } else {
        Endian::Big
    };
    let first_ifd = e.u32(&bytes[4..8]) as usize;

    // Collect IFD0, chained IFDs, and all SubIFDs
    let mut all_ifds: Vec<Ifd> = Vec::new();
    let mut visited = Vec::new();
    let mut queue = vec![first_ifd];

    while let Some(off) = queue.pop() {
        if off == 0 || visited.contains(&off) || all_ifds.len() >= 32 {
            continue;
        }
        visited.push(off);
        if let Ok((ifd, next)) = read_ifd(bytes, off, e) {
            if next != 0 {
                queue.push(next as usize);
            }
            if let Some(sub) = ifd.get(&TAG_SUB_IFDS) {
                for sub_off in sub.as_u32_vec(e) {
                    queue.push(sub_off as usize);
                }
            }
            all_ifds.push(ifd);
        }
    }

    if all_ifds.is_empty() {
        return Err(LumaError::Decode("No readable IFDs found".to_string()));
    }

    let ifd0 = &all_ifds[0];
    let mut meta = RawMetadata::default();
    meta.decoder_backend = "native-dng".to_string();

    let is_dng = ifd0.contains_key(&TAG_DNG_VERSION);
    if let Some(v) = ifd0.get(&TAG_DNG_VERSION) {
        let u = v.as_u32_vec(e);
        if u.len() >= 4 {
            meta.dng_version = Some([u[0] as u8, u[1] as u8, u[2] as u8, u[3] as u8]);
        }
        meta.input_format = "DNG".to_string();
    } else {
        meta.input_format = "TIFF/RAW".to_string();
    }

    // Parse EXIF SubIFD if present
    let exif_ifd = ifd0
        .get(&TAG_EXIF_IFD)
        .and_then(|en| en.as_u32_vec(e).first().copied())
        .and_then(|off| read_ifd(bytes, off as usize, e).ok())
        .map(|(m, _)| m);

    meta.has_gps = ifd0.contains_key(&TAG_GPS_IFD);

    // Pick primary RAW IFD: prefer NewSubfileType == 0 & Photometric CFA(32803)/LinearRaw(34892), else largest image IFD
    let mut best_idx = 0usize;
    let mut best_score: i64 = -1;
    let mut preview_idx = 0usize;

    for (idx, ifd) in all_ifds.iter().enumerate() {
        let subfile = ifd
            .get(&TAG_NEW_SUBFILE_TYPE)
            .and_then(|v| v.as_u32_vec(e).first().copied())
            .unwrap_or(0);
        let w = ifd
            .get(&TAG_IMAGE_WIDTH)
            .and_then(|v| v.as_u32_vec(e).first().copied())
            .unwrap_or(0);
        let h = ifd
            .get(&TAG_IMAGE_LENGTH)
            .and_then(|v| v.as_u32_vec(e).first().copied())
            .unwrap_or(0);
        let photo = ifd
            .get(&TAG_PHOTOMETRIC)
            .and_then(|v| v.as_u32_vec(e).first().copied())
            .unwrap_or(0);
        let comp = ifd
            .get(&TAG_COMPRESSION)
            .and_then(|v| v.as_u32_vec(e).first().copied())
            .unwrap_or(1);

        // Detect embedded JPEG previews (single-strip JPEG compression 7/6 or JPEGInterchangeFormat)
        let is_preview_subfile = (subfile & 1) != 0;
        if let (Some(off_e), Some(len_e)) = (
            ifd.get(&TAG_JPEG_INTERCHANGE_OFFSET),
            ifd.get(&TAG_JPEG_INTERCHANGE_LENGTH),
        ) {
            if let (Some(&off), Some(&len)) = (
                off_e.as_u32_vec(e).first(),
                len_e.as_u32_vec(e).first(),
            ) {
                if len > 128 && (off as usize + len as usize) <= bytes.len() {
                    meta.embedded_previews.push(EmbeddedPreviewInfo {
                        index: preview_idx,
                        width: w,
                        height: h,
                        format: "JPEG".to_string(),
                        byte_len: len as usize,
                        offset: off as u64,
                    });
                    preview_idx += 1;
                }
            }
        } else if (comp == 7 || comp == 6) && (is_preview_subfile || (photo != 32803 && photo != 34892)) {
            if let (Some(off_e), Some(cnt_e)) =
                (ifd.get(&TAG_STRIP_OFFSETS), ifd.get(&TAG_STRIP_BYTE_COUNTS))
            {
                let offs = off_e.as_u32_vec(e);
                let cnts = cnt_e.as_u32_vec(e);
                if offs.len() == 1 && cnts.len() == 1 {
                    let off = offs[0] as usize;
                    let len = cnts[0] as usize;
                    if len > 128
                        && off + len <= bytes.len()
                        && bytes[off] == 0xFF
                        && bytes[off + 1] == 0xD8
                    {
                        meta.embedded_previews.push(EmbeddedPreviewInfo {
                            index: preview_idx,
                            width: w,
                            height: h,
                            format: "JPEG".to_string(),
                            byte_len: len,
                            offset: off as u64,
                        });
                        preview_idx += 1;
                    }
                }
            }
        }

        let mut score = (w as i64) * (h as i64);
        if photo == 32803 || photo == 34892 {
            score += 1_000_000_000;
        }
        if subfile == 0 {
            score += 500_000_000;
        }
        if w > 0 && h > 0 && score > best_score {
            best_score = score;
            best_idx = idx;
        }
    }

    let raw_ifd = all_ifds[best_idx].clone();

    // Helper: lookup tag in raw_ifd first, then ifd0, then exif_ifd
    let get_tag = |tag: u16| -> Option<&IfdEntry> {
        raw_ifd
            .get(&tag)
            .or_else(|| ifd0.get(&tag))
            .or_else(|| exif_ifd.as_ref().and_then(|ex| ex.get(&tag)))
    };

    if let Some(t) = get_tag(TAG_MAKE) {
        meta.make = Some(t.as_string());
    }
    if let Some(t) = get_tag(TAG_MODEL) {
        meta.model = Some(t.as_string());
    }
    if let Some(t) = get_tag(TAG_UNIQUE_CAMERA_MODEL) {
        meta.unique_camera_model = Some(t.as_string());
    }
    if let Some(t) = get_tag(TAG_SOFTWARE) {
        meta.software = Some(t.as_string());
    }
    if let Some(t) = get_tag(TAG_LENS_MODEL) {
        meta.lens_model = Some(t.as_string());
    }
    if let Some(t) = get_tag(TAG_DATETIME_ORIGINAL) {
        meta.datetime_original = Some(t.as_string());
    }
    if let Some(t) = get_tag(TAG_ORIENTATION) {
        if let Some(&v) = t.as_u32_vec(e).first() {
            meta.orientation = Orientation::from_exif(v as u16);
        }
    }
    if let Some(t) = get_tag(TAG_ISO_SPEED) {
        meta.iso = t.as_u32_vec(e).first().copied();
    }
    if let Some(t) = get_tag(TAG_EXPOSURE_TIME) {
        meta.exposure_time_s = t.as_f64_vec(e).first().copied();
    }
    if let Some(t) = get_tag(TAG_F_NUMBER) {
        meta.f_number = t.as_f64_vec(e).first().copied();
    }
    if let Some(t) = get_tag(TAG_FOCAL_LENGTH) {
        meta.focal_length_mm = t.as_f64_vec(e).first().copied();
    }
    if let Some(t) = get_tag(TAG_FOCAL_LENGTH_35MM) {
        meta.focal_length_35mm = t.as_u32_vec(e).first().map(|&v| v as u16);
    }
    if let Some(t) = get_tag(TAG_EXPOSURE_BIAS) {
        meta.exposure_bias_ev = t.as_f64_vec(e).first().copied();
    }

    meta.raw_width = raw_ifd
        .get(&TAG_IMAGE_WIDTH)
        .and_then(|t| t.as_u32_vec(e).first().copied())
        .unwrap_or(0) as usize;
    meta.raw_height = raw_ifd
        .get(&TAG_IMAGE_LENGTH)
        .and_then(|t| t.as_u32_vec(e).first().copied())
        .unwrap_or(0) as usize;
    meta.bits_per_sample = raw_ifd
        .get(&TAG_BITS_PER_SAMPLE)
        .and_then(|t| t.as_u32_vec(e).first().copied())
        .unwrap_or(16) as u16;

    let photometric = raw_ifd
        .get(&TAG_PHOTOMETRIC)
        .and_then(|t| t.as_u32_vec(e).first().copied())
        .unwrap_or(32803);
    let compression = raw_ifd
        .get(&TAG_COMPRESSION)
        .and_then(|t| t.as_u32_vec(e).first().copied())
        .unwrap_or(1);
    let samples_per_pixel = raw_ifd
        .get(&TAG_SAMPLES_PER_PIXEL)
        .and_then(|t| t.as_u32_vec(e).first().copied())
        .unwrap_or(1) as usize;
    let sample_format = raw_ifd
        .get(&TAG_SAMPLE_FORMAT)
        .and_then(|t| t.as_u32_vec(e).first().copied())
        .unwrap_or(1);
    let predictor = raw_ifd
        .get(&TAG_PREDICTOR)
        .and_then(|t| t.as_u32_vec(e).first().copied())
        .unwrap_or(1);
    let planar_config = raw_ifd
        .get(&TAG_PLANAR_CONFIG)
        .and_then(|t| t.as_u32_vec(e).first().copied())
        .unwrap_or(1);

    meta.is_linear_dng = photometric == 34892 || (photometric == 2 && samples_per_pixel >= 3);
    meta.is_floating_point = sample_format == 3;

    // CFA Pattern
    let cfa_pattern = if photometric == 32803 {
        let dim = raw_ifd
            .get(&TAG_CFA_REPEAT_DIM)
            .map(|t| t.as_u32_vec(e))
            .unwrap_or_else(|| vec![2, 2]);
        let pat_bytes = raw_ifd
            .get(&TAG_CFA_PATTERN)
            .map(|t| t.raw_bytes.clone())
            .unwrap_or_else(|| vec![0, 1, 1, 2]);
        let rows = dim.first().copied().unwrap_or(2) as usize;
        let cols = dim.get(1).copied().unwrap_or(2) as usize;
        if rows == 2 && cols == 2 && pat_bytes.len() >= 4 {
            Some(CfaPattern::from_2x2([
                pat_bytes[0],
                pat_bytes[1],
                pat_bytes[2],
                pat_bytes[3],
            ]))
        } else if rows > 0 && cols > 0 && pat_bytes.len() >= rows * cols {
            Some(CfaPattern::Custom {
                width: cols,
                height: rows,
                pattern: pat_bytes[..rows * cols].to_vec(),
            })
        } else {
            Some(CfaPattern::Rggb)
        }
    } else {
        None
    };

    // BlackLevel & BlackLevelRepeatDim
    if let Some(dim) = get_tag(TAG_BLACK_LEVEL_REPEAT_DIM) {
        let d = dim.as_u32_vec(e);
        if d.len() >= 2 {
            meta.black_level_repeat_dim = (d[0].max(1) as usize, d[1].max(1) as usize);
        }
    }
    if let Some(bl) = get_tag(TAG_BLACK_LEVEL) {
        let vals: Vec<f32> = bl.as_f64_vec(e).into_iter().map(|v| v as f32).collect();
        if !vals.is_empty() {
            if vals.len() == 1 {
                meta.black_level = [vals[0]; 4];
            } else {
                for i in 0..4 {
                    meta.black_level[i] = vals[i % vals.len()];
                }
            }
            if vals.len() > 1 {
                meta.black_level_grid = Some(vals);
            }
        }
    }

    // WhiteLevel
    if let Some(wl) = get_tag(TAG_WHITE_LEVEL) {
        let vals: Vec<f32> = wl.as_f64_vec(e).into_iter().map(|v| v as f32).collect();
        if !vals.is_empty() {
            for i in 0..4 {
                meta.white_level[i] = vals[i % vals.len()];
            }
        }
    } else if meta.is_floating_point {
        meta.white_level = [1.0; 4];
    } else {
        let max_v = ((1u32 << meta.bits_per_sample.min(16)) - 1) as f32;
        meta.white_level = [max_v; 4];
    }

    if let Some(lt) = get_tag(TAG_LINEARIZATION_TABLE) {
        let vals: Vec<f32> = lt.as_f64_vec(e).into_iter().map(|v| v as f32).collect();
        if !vals.is_empty() {
            meta.linearization_table = Some(vals);
        }
    }

    if let Some(aa) = get_tag(TAG_ACTIVE_AREA) {
        let v = aa.as_u32_vec(e);
        if v.len() >= 4 {
            meta.active_area = Some([v[0] as usize, v[1] as usize, v[2] as usize, v[3] as usize]);
        }
    }
    if let Some(co) = get_tag(TAG_DEFAULT_CROP_ORIGIN) {
        let v = co.as_f64_vec(e);
        if v.len() >= 2 {
            meta.default_crop_origin = Some([v[0] as f32, v[1] as f32]);
        }
    }
    if let Some(cs) = get_tag(TAG_DEFAULT_CROP_SIZE) {
        let v = cs.as_f64_vec(e);
        if v.len() >= 2 {
            meta.default_crop_size = Some([v[0] as f32, v[1] as f32]);
        }
    }

    if let Some(ab) = get_tag(TAG_ANALOG_BALANCE) {
        let v = ab.as_f64_vec(e);
        if v.len() >= 3 {
            meta.analog_balance = [v[0] as f32, v[1] as f32, v[2] as f32];
        }
    }
    if let Some(asn) = get_tag(TAG_AS_SHOT_NEUTRAL) {
        let v = asn.as_f64_vec(e);
        if v.len() >= 3 {
            meta.as_shot_neutral = Some([v[0] as f32, v[1] as f32, v[2] as f32]);
        }
    }
    if let Some(be) = get_tag(TAG_BASELINE_EXPOSURE) {
        if let Some(&v) = be.as_f64_vec(e).first() {
            meta.baseline_exposure = v as f32;
        }
    }

    if let Some(m) = get_tag(TAG_COLOR_MATRIX_1).and_then(|t| parse_mat3(t, e)) {
        meta.color_matrix_1 = Some(m);
    }
    if let Some(m) = get_tag(TAG_COLOR_MATRIX_2).and_then(|t| parse_mat3(t, e)) {
        meta.color_matrix_2 = Some(m);
    }
    if let Some(m) = get_tag(TAG_CAMERA_CALIB_1).and_then(|t| parse_mat3(t, e)) {
        meta.camera_calibration_1 = Some(m);
    }
    if let Some(m) = get_tag(TAG_CAMERA_CALIB_2).and_then(|t| parse_mat3(t, e)) {
        meta.camera_calibration_2 = Some(m);
    }
    if let Some(m) = get_tag(TAG_FORWARD_MATRIX_1).and_then(|t| parse_mat3(t, e)) {
        meta.forward_matrix_1 = Some(m);
    }
    if let Some(m) = get_tag(TAG_FORWARD_MATRIX_2).and_then(|t| parse_mat3(t, e)) {
        meta.forward_matrix_2 = Some(m);
    }
    if let Some(c) = get_tag(TAG_CALIB_ILLUMINANT_1) {
        meta.calibration_illuminant_1 = c.as_u32_vec(e).first().map(|&v| v as u16);
    }
    if let Some(c) = get_tag(TAG_CALIB_ILLUMINANT_2) {
        meta.calibration_illuminant_2 = c.as_u32_vec(e).first().map(|&v| v as u16);
    }
    if let Some(p) = get_tag(TAG_PROFILE_NAME) {
        meta.profile_name = Some(p.as_string());
    }

    if let Some(np) = get_tag(TAG_NOISE_PROFILE) {
        let v = np.as_f64_vec(e);
        if v.len() >= 2 {
            let mut pairs = Vec::new();
            for ch in v.chunks_exact(2) {
                pairs.push((ch[0], ch[1]));
            }
            meta.noise_profile = Some(pairs);
        }
    }

    for op_tag in [TAG_OPCODE_LIST_1, TAG_OPCODE_LIST_2, TAG_OPCODE_LIST_3] {
        if let Some(op) = get_tag(op_tag) {
            parse_opcode_list(&op.raw_bytes, &mut meta);
        }
    }

    Ok(DngContainer {
        endian: e,
        is_dng,
        metadata: meta,
        raw_ifd,
        photometric,
        compression,
        samples_per_pixel,
        sample_format,
        predictor,
        planar_config,
        cfa_pattern,
    })
}

/// Merge rich native DNG metadata tags into metadata extracted by another decoder (e.g. `rawler`).
pub fn merge_native_dng_metadata(dst: &mut RawMetadata, src: &RawMetadata) {
    if dst.make.is_none() {
        dst.make = src.make.clone();
    }
    if dst.model.is_none() {
        dst.model = src.model.clone();
    }
    if dst.unique_camera_model.is_none() {
        dst.unique_camera_model = src.unique_camera_model.clone();
    }
    if dst.software.is_none() {
        dst.software = src.software.clone();
    }
    if dst.lens_model.is_none() {
        dst.lens_model = src.lens_model.clone();
    }
    if dst.iso.is_none() {
        dst.iso = src.iso;
    }
    if dst.exposure_time_s.is_none() {
        dst.exposure_time_s = src.exposure_time_s;
    }
    if dst.f_number.is_none() {
        dst.f_number = src.f_number;
    }
    if dst.focal_length_mm.is_none() {
        dst.focal_length_mm = src.focal_length_mm;
    }
    if dst.exposure_bias_ev.is_none() {
        dst.exposure_bias_ev = src.exposure_bias_ev;
    }
    if dst.datetime_original.is_none() {
        dst.datetime_original = src.datetime_original.clone();
    }
    if src.dng_version.is_some() {
        dst.dng_version = src.dng_version;
    }
    if src.color_matrix_1.is_some() {
        dst.color_matrix_1 = src.color_matrix_1;
    }
    if src.color_matrix_2.is_some() {
        dst.color_matrix_2 = src.color_matrix_2;
    }
    if src.forward_matrix_1.is_some() {
        dst.forward_matrix_1 = src.forward_matrix_1;
    }
    if src.forward_matrix_2.is_some() {
        dst.forward_matrix_2 = src.forward_matrix_2;
    }
    if src.camera_calibration_1.is_some() {
        dst.camera_calibration_1 = src.camera_calibration_1;
    }
    if src.camera_calibration_2.is_some() {
        dst.camera_calibration_2 = src.camera_calibration_2;
    }
    if src.calibration_illuminant_1.is_some() {
        dst.calibration_illuminant_1 = src.calibration_illuminant_1;
    }
    if src.calibration_illuminant_2.is_some() {
        dst.calibration_illuminant_2 = src.calibration_illuminant_2;
    }
    if src.as_shot_neutral.is_some() {
        dst.as_shot_neutral = src.as_shot_neutral;
    }
    dst.analog_balance = src.analog_balance;
    if src.baseline_exposure.abs() > 1e-6 {
        dst.baseline_exposure = src.baseline_exposure;
    }
    if src.noise_profile.is_some() {
        dst.noise_profile = src.noise_profile.clone();
    }
    if !src.gain_maps.is_empty() {
        dst.gain_maps = src.gain_maps.clone();
    }
    if src.vignette_radial.is_some() {
        dst.vignette_radial = src.vignette_radial;
    }
    if !src.bad_pixels.is_empty() {
        dst.bad_pixels = src.bad_pixels.clone();
    }
    if !src.embedded_previews.is_empty() {
        dst.embedded_previews = src.embedded_previews.clone();
    }
    dst.has_gps |= src.has_gps;
}

/// Convert IEEE 754 binary16 (half-float) to f32.
fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) & 1) as u32;
    let exp = ((bits >> 10) & 0x1F) as u32;
    let frac = (bits & 0x3FF) as u32;
    if exp == 0 {
        if frac == 0 {
            f32::from_bits(sign << 31)
        } else {
            let mut m = frac;
            let mut e: i32 = -14;
            while (m & 0x400) == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x3FF;
            f32::from_bits((sign << 31) | (((e + 127) as u32) << 23) | (m << 13))
        }
    } else if exp == 31 {
        f32::from_bits((sign << 31) | (0xFF << 23) | (frac << 13))
    } else {
        f32::from_bits((sign << 31) | ((exp + 112) << 23) | (frac << 13))
    }
}

/// Undo Adobe TIFF Predictor=3 (floating-point byte-plane horizontal differencing) for one row.
fn undo_fp_predictor_row(src: &[u8], dst: &mut [u8], width_samples: usize, bytes_per_sample: usize) {
    let row_bytes = width_samples * bytes_per_sample;
    if src.len() < row_bytes || dst.len() < row_bytes {
        return;
    }
    let mut un_diff = src[..row_bytes].to_vec();
    for i in 1..row_bytes {
        un_diff[i] = un_diff[i].wrapping_add(un_diff[i - 1]);
    }
    // Re-interleave MSB-first byte planes into big-endian sample order
    for s in 0..width_samples {
        for b in 0..bytes_per_sample {
            dst[s * bytes_per_sample + b] = un_diff[b * width_samples + s];
        }
    }
}

fn unpack_u16_samples(
    raw: &[u8],
    count: usize,
    bps: u16,
    e: Endian,
    predictor: u32,
    width_samples: usize,
    spp: usize,
) -> Result<Vec<u16>> {
    let mut out = vec![0u16; count];
    match bps {
        8 => {
            for (o, &b) in out.iter_mut().zip(raw.iter()) {
                *o = b as u16;
            }
        }
        16 => {
            if raw.len() < count * 2 {
                return Err(LumaError::Decode("Truncated 16-bit raw strip/tile".to_string()));
            }
            for (i, ch) in raw.chunks_exact(2).take(count).enumerate() {
                out[i] = e.u16(ch);
            }
        }
        10 | 12 | 14 => {
            // Packed MSB-first bitstream (standard DNG bit packing)
            let bps_u = bps as usize;
            let mask = (1u32 << bps_u) - 1;
            let mut bit_buf: u64 = 0;
            let mut bit_cnt: usize = 0;
            let mut byte_idx: usize = 0;
            for dst in &mut out {
                while bit_cnt < bps_u {
                    if byte_idx >= raw.len() {
                        break;
                    }
                    bit_buf = (bit_buf << 8) | (raw[byte_idx] as u64);
                    bit_cnt += 8;
                    byte_idx += 1;
                }
                if bit_cnt >= bps_u {
                    bit_cnt -= bps_u;
                    *dst = ((bit_buf >> bit_cnt) as u32 & mask) as u16;
                }
            }
        }
        _ => {
            return Err(LumaError::UnsupportedFormat(format!(
                "Unsupported integer BitsPerSample={bps} in native DNG decoder"
            )));
        }
    }

    if predictor == 2 && width_samples > 0 {
        let stride = spp.max(1);
        for row in out.chunks_mut(width_samples) {
            for i in stride..row.len() {
                row[i] = row[i].wrapping_add(row[i - stride]);
            }
        }
    }
    Ok(out)
}

fn unpack_f32_samples(
    raw: &[u8],
    count: usize,
    bps: u16,
    e: Endian,
    predictor: u32,
    width_samples: usize,
) -> Result<Vec<f32>> {
    let bytes_per_sample = (bps / 8) as usize;
    if bytes_per_sample != 2 && bytes_per_sample != 4 {
        return Err(LumaError::UnsupportedFormat(format!(
            "Unsupported float BitsPerSample={bps}"
        )));
    }
    let total_bytes = count * bytes_per_sample;
    if raw.len() < total_bytes {
        return Err(LumaError::Decode("Truncated floating-point raw strip/tile".to_string()));
    }

    let decoded_buf: Vec<u8>;
    let (buf, read_endian) = if predictor == 3 && width_samples > 0 {
        let row_bytes = width_samples * bytes_per_sample;
        let rows = count / width_samples;
        let mut out_b = vec![0u8; total_bytes];
        for r in 0..rows {
            undo_fp_predictor_row(
                &raw[r * row_bytes..(r + 1) * row_bytes],
                &mut out_b[r * row_bytes..(r + 1) * row_bytes],
                width_samples,
                bytes_per_sample,
            );
        }
        decoded_buf = out_b;
        (decoded_buf.as_slice(), Endian::Big)
    } else {
        (raw, e)
    };

    let mut out = vec![0.0f32; count];
    if bytes_per_sample == 4 {
        for (i, ch) in buf.chunks_exact(4).take(count).enumerate() {
            out[i] = read_endian.f32(ch);
        }
    } else {
        for (i, ch) in buf.chunks_exact(2).take(count).enumerate() {
            out[i] = f16_to_f32(read_endian.u16(ch));
        }
    }
    Ok(out)
}

fn decompress_chunk(chunk: &[u8], compression: u32) -> Result<Vec<u8>> {
    match compression {
        1 => Ok(chunk.to_vec()),
        8 | 32946 => {
            let mut dec = ZlibDecoder::new(chunk);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| LumaError::Decode(format!("Deflate decompression failed: {e}")))?;
            Ok(out)
        }
        _ => Err(LumaError::UnsupportedFormat(format!(
            "Compression={compression} deferred to fallback decoder"
        ))),
    }
}

/// Check if a JPEG chunk uses Baseline/Progressive lossy coding (SOF0/SOF1/SOF2) vs Lossless (SOF3).
fn is_lossy_jpeg(chunk: &[u8]) -> bool {
    if chunk.len() < 4 || chunk[0] != 0xFF || chunk[1] != 0xD8 {
        return false;
    }
    let mut i = 2;
    while i + 3 < chunk.len() {
        if chunk[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = chunk[i + 1];
        if marker == 0xC0 || marker == 0xC1 || marker == 0xC2 {
            return true;
        }
        if marker == 0xC3 || marker == 0xC7 || marker == 0xCB || marker == 0xCF {
            return false; // Lossless JPEG
        }
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        let seg_len = u16::from_be_bytes([chunk[i + 2], chunk[i + 3]]) as usize;
        if seg_len < 2 {
            break;
        }
        i += 2 + seg_len;
    }
    false
}

/// Decode uncompressed, Deflate, Floating-Point, Linear, or Lossy JPEG DNG pixels natively.
pub fn decode_dng_pixels(bytes: &[u8], c: &DngContainer) -> Result<RawImage> {
    let w = c.metadata.raw_width;
    let h = c.metadata.raw_height;
    let spp = c.samples_per_pixel;
    if w == 0 || h == 0 || w.saturating_mul(h) > MAX_DECODE_PIXELS {
        return Err(LumaError::Decode(format!(
            "Invalid or oversized DNG dimensions: {w}x{h}"
        )));
    }
    if c.planar_config != 1 {
        return Err(LumaError::UnsupportedFormat(
            "PlanarConfiguration=2 deferred to fallback decoder".to_string(),
        ));
    }

    let is_tiled = c.raw_ifd.contains_key(&TAG_TILE_OFFSETS);
    let e = c.endian;
    let bps = c.metadata.bits_per_sample;
    let is_fp = c.sample_format == 3;
    let layout = c.sensor_layout();

    // JPEG-compressed DNG (Compression == 7): supports BOTH Lossless JPEG (SOF3, including
    // Samsung Galaxy S23 12-bit 3-component Linear DNG with DRI restart markers AND Bayer LJPEG!)
    // AND Baseline/Progressive Lossy JPEG DNG!
    if c.compression == 7 {
        let (offsets, counts, tw, th) = if is_tiled {
            let offs = c.raw_ifd[&TAG_TILE_OFFSETS].as_u32_vec(e);
            let cnts = c.raw_ifd[&TAG_TILE_BYTE_COUNTS].as_u32_vec(e);
            let tw = c.raw_ifd[&TAG_TILE_WIDTH].as_u32_vec(e)[0] as usize;
            let th = c.raw_ifd[&TAG_TILE_LENGTH].as_u32_vec(e)[0] as usize;
            (offs, cnts, tw, th)
        } else {
            let offs = c.raw_ifd[&TAG_STRIP_OFFSETS].as_u32_vec(e);
            let cnts = c.raw_ifd[&TAG_STRIP_BYTE_COUNTS].as_u32_vec(e);
            let rps = c
                .raw_ifd
                .get(&TAG_ROWS_PER_STRIP)
                .and_then(|v| v.as_u32_vec(e).first().copied())
                .unwrap_or(h as u32) as usize;
            (offs, cnts, w, rps)
        };
        let first_off = *offsets.first().ok_or_else(|| LumaError::Decode("Empty offsets".into()))? as usize;
        let first_cnt = *counts.first().ok_or_else(|| LumaError::Decode("Empty counts".into()))? as usize;
        if first_off + first_cnt > bytes.len() {
            return Err(LumaError::Decode("Truncated JPEG chunk".to_string()));
        }
        let first_slice = &bytes[first_off..first_off + first_cnt];

        // Path A: Native ITU-T T.81 Lossless JPEG (SOF3)
        if crate::ljpeg::is_lossless_jpeg(first_slice) {
            let mut out = vec![0u16; w * h * spp];
            let tiles_x = w.div_ceil(tw);
            for (idx, (&off, &cnt)) in offsets.iter().zip(counts.iter()).enumerate() {
                let off = off as usize;
                let cnt = cnt as usize;
                if off + cnt > bytes.len() {
                    return Err(LumaError::Decode("Truncated LJPEG strip/tile".to_string()));
                }
                let frame = crate::ljpeg::decode_lossless_jpeg(&bytes[off..off + cnt])?;
                let (tx, ty) = if is_tiled {
                    ((idx % tiles_x) * tw, (idx / tiles_x) * th)
                } else {
                    (0, idx * th)
                };
                let copy_w = tw.min(w.saturating_sub(tx));
                let copy_h = th.min(h.saturating_sub(ty));

                // Standard case 1: Linear RGB / matching width & components (e.g. Samsung Galaxy S23!)
                if frame.width == tw && frame.components == spp && frame.height >= copy_h {
                    for row in 0..copy_h {
                        let s0 = row * tw * spp;
                        let d0 = ((ty + row) * w + tx) * spp;
                        out[d0..d0 + copy_w * spp].copy_from_slice(&frame.data[s0..s0 + copy_w * spp]);
                    }
                } else if spp == 1 && frame.width * frame.components == tw && frame.height >= copy_h {
                    // Standard case 2: Bayer CFA encoded as 2-component (tw/2) x th LJPEG
                    for row in 0..copy_h {
                        let s0 = row * tw;
                        let d0 = (ty + row) * w + tx;
                        out[d0..d0 + copy_w].copy_from_slice(&frame.data[s0..s0 + copy_w]);
                    }
                } else if spp == 1
                    && frame.components == 4
                    && frame.width * 2 == tw
                    && frame.height * 2 >= copy_h
                {
                    // Standard case 3: Bayer CFA encoded as 4-component (tw/2) x (th/2) quad-Bayer LJPEG
                    for ry in 0..(copy_h / 2) {
                        for rx in 0..(copy_w / 2) {
                            let s = (ry * frame.width + rx) * 4;
                            let y0 = ty + ry * 2;
                            let x0 = tx + rx * 2;
                            out[y0 * w + x0] = frame.data[s];
                            out[y0 * w + x0 + 1] = frame.data[s + 1];
                            out[(y0 + 1) * w + x0] = frame.data[s + 2];
                            out[(y0 + 1) * w + x0 + 1] = frame.data[s + 3];
                        }
                    }
                } else {
                    return Err(LumaError::UnsupportedFormat(format!(
                        "Exotic LJPEG layout {}x{}x{} for {}x{}x{} deferred to rawler",
                        frame.width, frame.height, frame.components, tw, th, spp
                    )));
                }
            }
            return Ok(RawImage {
                data: RawData::U16(out),
                width: w,
                height: h,
                channels: spp,
                layout,
                metadata: c.metadata.clone(),
            });
        }

        if !is_lossy_jpeg(first_slice) {
            return Err(LumaError::UnsupportedFormat(
                "Unknown JPEG compression variant deferred to rawler".to_string(),
            ));
        }

        // Decode lossy JPEG tiles/strips (8-bit RGB/gray linear or sRGB-encoded DNG)
        let mut out = vec![0u16; w * h * spp];
        let tiles_x = w.div_ceil(tw);
        for (idx, (&off, &cnt)) in offsets.iter().zip(counts.iter()).enumerate() {
            let off = off as usize;
            let cnt = cnt as usize;
            if off + cnt > bytes.len() {
                return Err(LumaError::Decode("Truncated lossy JPEG tile".to_string()));
            }
            let mut dec = zune_jpeg::JpegDecoder::new(&bytes[off..off + cnt]);
            let pixels = dec
                .decode()
                .map_err(|err| LumaError::Decode(format!("Lossy JPEG tile decode failed: {err:?}")))?;
            let (tx, ty) = if is_tiled {
                ((idx % tiles_x) * tw, (idx / tiles_x) * th)
            } else {
                (0, idx * th)
            };
            let copy_w = tw.min(w.saturating_sub(tx));
            let copy_h = th.min(h.saturating_sub(ty));
            for row in 0..copy_h {
                for col in 0..copy_w {
                    for ch in 0..spp {
                        let si = (row * tw + col) * spp + ch;
                        let di = ((ty + row) * w + (tx + col)) * spp + ch;
                        if si < pixels.len() {
                            out[di] = pixels[si] as u16;
                        }
                    }
                }
            }
        }
        return Ok(RawImage {
            data: RawData::U16(out),
            width: w,
            height: h,
            channels: spp,
            layout,
            metadata: c.metadata.clone(),
        });
    }

    // Standard Uncompressed (1) or Deflate (8 / 32946)
    if c.compression != 1 && c.compression != 8 && c.compression != 32946 {
        return Err(LumaError::UnsupportedFormat(format!(
            "Compression {} delegated to fallback",
            c.compression
        )));
    }

    if is_tiled {
        let offs = c.raw_ifd[&TAG_TILE_OFFSETS].as_u32_vec(e);
        let cnts = c.raw_ifd[&TAG_TILE_BYTE_COUNTS].as_u32_vec(e);
        let tw = c.raw_ifd[&TAG_TILE_WIDTH].as_u32_vec(e)[0] as usize;
        let th = c.raw_ifd[&TAG_TILE_LENGTH].as_u32_vec(e)[0] as usize;
        let tiles_x = w.div_ceil(tw);

        if is_fp {
            let mut out = vec![0.0f32; w * h * spp];
            for (idx, (&off, &cnt)) in offs.iter().zip(cnts.iter()).enumerate() {
                let off = off as usize;
                let cnt = cnt as usize;
                if off + cnt > bytes.len() {
                    return Err(LumaError::Decode("Truncated tile".to_string()));
                }
                let raw = decompress_chunk(&bytes[off..off + cnt], c.compression)?;
                let tile_vals = unpack_f32_samples(&raw, tw * th * spp, bps, e, c.predictor, tw * spp)?;
                let tx = (idx % tiles_x) * tw;
                let ty = (idx / tiles_x) * th;
                let cw = tw.min(w.saturating_sub(tx));
                let ch = th.min(h.saturating_sub(ty));
                for r in 0..ch {
                    let s0 = r * tw * spp;
                    let d0 = ((ty + r) * w + tx) * spp;
                    out[d0..d0 + cw * spp].copy_from_slice(&tile_vals[s0..s0 + cw * spp]);
                }
            }
            Ok(RawImage {
                data: RawData::F32(out),
                width: w,
                height: h,
                channels: spp,
                layout,
                metadata: c.metadata.clone(),
            })
        } else {
            let mut out = vec![0u16; w * h * spp];
            for (idx, (&off, &cnt)) in offs.iter().zip(cnts.iter()).enumerate() {
                let off = off as usize;
                let cnt = cnt as usize;
                if off + cnt > bytes.len() {
                    return Err(LumaError::Decode("Truncated tile".to_string()));
                }
                let raw = decompress_chunk(&bytes[off..off + cnt], c.compression)?;
                let tile_vals =
                    unpack_u16_samples(&raw, tw * th * spp, bps, e, c.predictor, tw * spp, spp)?;
                let tx = (idx % tiles_x) * tw;
                let ty = (idx / tiles_x) * th;
                let cw = tw.min(w.saturating_sub(tx));
                let ch = th.min(h.saturating_sub(ty));
                for r in 0..ch {
                    let s0 = r * tw * spp;
                    let d0 = ((ty + r) * w + tx) * spp;
                    out[d0..d0 + cw * spp].copy_from_slice(&tile_vals[s0..s0 + cw * spp]);
                }
            }
            Ok(RawImage {
                data: RawData::U16(out),
                width: w,
                height: h,
                channels: spp,
                layout,
                metadata: c.metadata.clone(),
            })
        }
    } else {
        let offs = c
            .raw_ifd
            .get(&TAG_STRIP_OFFSETS)
            .ok_or_else(|| LumaError::Decode("Missing StripOffsets".to_string()))?
            .as_u32_vec(e);
        let cnts = c
            .raw_ifd
            .get(&TAG_STRIP_BYTE_COUNTS)
            .ok_or_else(|| LumaError::Decode("Missing StripByteCounts".to_string()))?
            .as_u32_vec(e);
        let rps = c
            .raw_ifd
            .get(&TAG_ROWS_PER_STRIP)
            .and_then(|v| v.as_u32_vec(e).first().copied())
            .unwrap_or(h as u32) as usize;

        if is_fp {
            let mut out = vec![0.0f32; w * h * spp];
            let mut y = 0usize;
            for (&off, &cnt) in offs.iter().zip(cnts.iter()) {
                if y >= h {
                    break;
                }
                let rows = rps.min(h - y);
                let off = off as usize;
                let cnt = cnt as usize;
                if off + cnt > bytes.len() {
                    return Err(LumaError::Decode("Truncated strip".to_string()));
                }
                let raw = decompress_chunk(&bytes[off..off + cnt], c.compression)?;
                let strip_vals =
                    unpack_f32_samples(&raw, w * rows * spp, bps, e, c.predictor, w * spp)?;
                let d0 = y * w * spp;
                out[d0..d0 + w * rows * spp].copy_from_slice(&strip_vals);
                y += rows;
            }
            Ok(RawImage {
                data: RawData::F32(out),
                width: w,
                height: h,
                channels: spp,
                layout,
                metadata: c.metadata.clone(),
            })
        } else {
            let mut out = vec![0u16; w * h * spp];
            let mut y = 0usize;
            for (&off, &cnt) in offs.iter().zip(cnts.iter()) {
                if y >= h {
                    break;
                }
                let rows = rps.min(h - y);
                let off = off as usize;
                let cnt = cnt as usize;
                if off + cnt > bytes.len() {
                    return Err(LumaError::Decode("Truncated strip".to_string()));
                }
                let raw = decompress_chunk(&bytes[off..off + cnt], c.compression)?;
                let strip_vals = unpack_u16_samples(
                    &raw,
                    w * rows * spp,
                    bps,
                    e,
                    c.predictor,
                    w * spp,
                    spp,
                )?;
                let d0 = y * w * spp;
                out[d0..d0 + w * rows * spp].copy_from_slice(&strip_vals);
                y += rows;
            }
            Ok(RawImage {
                data: RawData::U16(out),
                width: w,
                height: h,
                channels: spp,
                layout,
                metadata: c.metadata.clone(),
            })
        }
    }
}
