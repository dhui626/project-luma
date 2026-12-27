use crate::adaptation::{adapt_matrix, AdaptationMethod};
use crate::illuminant::{D50_XYZ, D65_XYZ};
use crate::matrix::Mat3;
use crate::spaces::{
    ADOBE_RGB_TO_XYZ_D65, DISPLAY_P3_TO_XYZ_D65, REC2020_TO_XYZ_D65, SRGB_TO_XYZ_D65,
};
use luma_core::OutputColorSpace;

fn s15fixed16(v: f64) -> i32 {
    (v * 65536.0).round() as i32
}

fn push_u16_be(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_be_bytes());
}

fn push_u32_be(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_be_bytes());
}

fn push_i32_be(buf: &mut Vec<u8>, v: i32) {
    buf.extend_from_slice(&v.to_be_bytes());
}

fn pad4(buf: &mut Vec<u8>) {
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

fn make_xyz_tag(xyz: [f64; 3]) -> Vec<u8> {
    let mut b = Vec::with_capacity(20);
    b.extend_from_slice(b"XYZ ");
    push_u32_be(&mut b, 0);
    push_i32_be(&mut b, s15fixed16(xyz[0]));
    push_i32_be(&mut b, s15fixed16(xyz[1]));
    push_i32_be(&mut b, s15fixed16(xyz[2]));
    b
}

fn make_sf32_tag(m: Mat3) -> Vec<u8> {
    let mut b = Vec::with_capacity(44);
    b.extend_from_slice(b"sf32");
    push_u32_be(&mut b, 0);
    for r in 0..3 {
        for c in 0..3 {
            push_i32_be(&mut b, s15fixed16(m.0[r][c]));
        }
    }
    b
}

fn make_desc_tag(ascii: &str) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"desc");
    push_u32_be(&mut b, 0);
    let ascii_bytes = ascii.as_bytes();
    push_u32_be(&mut b, (ascii_bytes.len() + 1) as u32);
    b.extend_from_slice(ascii_bytes);
    b.push(0);
    // Unicode language code + count = 0
    push_u32_be(&mut b, 0);
    push_u32_be(&mut b, 0);
    // ScriptCode code (2 bytes) + count (1 byte) + 67 bytes
    b.extend_from_slice(&[0u8; 70]);
    b
}

fn make_text_tag(ascii: &str) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"text");
    push_u32_be(&mut b, 0);
    b.extend_from_slice(ascii.as_bytes());
    b.push(0);
    b
}

fn make_curv_gamma_tag(gamma: f64) -> Vec<u8> {
    let mut b = Vec::with_capacity(14);
    b.extend_from_slice(b"curv");
    push_u32_be(&mut b, 0);
    push_u32_be(&mut b, 1);
    let u8f8 = (gamma * 256.0).round().clamp(0.0, 65535.0) as u16;
    push_u16_be(&mut b, u8f8);
    b
}

fn make_curv_lut_tag<F: Fn(f64) -> f64>(eotf: F, n: usize) -> Vec<u8> {
    let mut b = Vec::with_capacity(12 + n * 2);
    b.extend_from_slice(b"curv");
    push_u32_be(&mut b, 0);
    push_u32_be(&mut b, n as u32);
    for i in 0..n {
        let x = i as f64 / (n - 1) as f64;
        let y = eotf(x).clamp(0.0, 1.0);
        push_u16_be(&mut b, (y * 65535.0).round() as u16);
    }
    b
}

/// Generate a valid, standards-compliant ICC v2.4 RGB display profile for the given OutputColorSpace.
pub fn generate_icc_profile(space: OutputColorSpace) -> Vec<u8> {
    let (desc, rgb_to_xyz_d65, trc_tag) = match space {
        OutputColorSpace::Srgb => (
            "Luma sRGB IEC61966-2.1",
            SRGB_TO_XYZ_D65,
            make_curv_lut_tag(
                |x| {
                    if x <= 0.04045 {
                        x / 12.92
                    } else {
                        ((x + 0.055) / 1.055).powf(2.4)
                    }
                },
                1024,
            ),
        ),
        OutputColorSpace::DisplayP3 => (
            "Luma Display P3",
            DISPLAY_P3_TO_XYZ_D65,
            make_curv_lut_tag(
                |x| {
                    if x <= 0.04045 {
                        x / 12.92
                    } else {
                        ((x + 0.055) / 1.055).powf(2.4)
                    }
                },
                1024,
            ),
        ),
        OutputColorSpace::AdobeRgb => (
            "Luma Adobe RGB (1998)",
            ADOBE_RGB_TO_XYZ_D65,
            make_curv_gamma_tag(563.0 / 256.0),
        ),
        OutputColorSpace::Rec2020 => (
            "Luma Rec. 2020",
            REC2020_TO_XYZ_D65,
            make_curv_lut_tag(
                |x| {
                    const ALPHA: f64 = 1.09929682680944;
                    const BETA: f64 = 0.018053968510807;
                    if x < 4.5 * BETA {
                        x / 4.5
                    } else {
                        ((x + (ALPHA - 1.0)) / ALPHA).powf(1.0 / 0.45)
                    }
                },
                1024,
            ),
        ),
        OutputColorSpace::LinearRec2020 => (
            "Luma Linear Rec. 2020",
            REC2020_TO_XYZ_D65,
            make_curv_gamma_tag(1.0),
        ),
        OutputColorSpace::LinearSrgb => (
            "Luma Linear sRGB",
            SRGB_TO_XYZ_D65,
            make_curv_gamma_tag(1.0),
        ),
    };

    // Bradford chromatic adaptation matrix from D65 -> PCS D50
    let chad = adapt_matrix(D65_XYZ, D50_XYZ, AdaptationMethod::Bradford, 1.0);
    let rgb_to_xyz_d50 = chad.mul(rgb_to_xyz_d65);

    let r_xyz = [
        rgb_to_xyz_d50.0[0][0],
        rgb_to_xyz_d50.0[1][0],
        rgb_to_xyz_d50.0[2][0],
    ];
    let g_xyz = [
        rgb_to_xyz_d50.0[0][1],
        rgb_to_xyz_d50.0[1][1],
        rgb_to_xyz_d50.0[2][1],
    ];
    let b_xyz = [
        rgb_to_xyz_d50.0[0][2],
        rgb_to_xyz_d50.0[1][2],
        rgb_to_xyz_d50.0[2][2],
    ];

    // Tag payloads (rTRC, gTRC, bTRC share the same offset cleanly per ICC spec)
    let desc_bytes = make_desc_tag(desc);
    let cprt_bytes = make_text_tag("Project Luma (CC0 / Public Domain ICC Profile)");
    let wtpt_bytes = make_xyz_tag(D50_XYZ);
    let chad_bytes = make_sf32_tag(chad);
    let rxyz_bytes = make_xyz_tag(r_xyz);
    let gxyz_bytes = make_xyz_tag(g_xyz);
    let bxyz_bytes = make_xyz_tag(b_xyz);

    let tag_count: u32 = 10;
    let header_and_table_len = 128 + 4 + (tag_count as usize) * 12;

    let mut data_section = Vec::new();
    let mut entries: Vec<([u8; 4], u32, u32)> = Vec::new();

    let mut add_tag = |sig: [u8; 4], payload: &[u8]| {
        pad4(&mut data_section);
        let offset = (header_and_table_len + data_section.len()) as u32;
        let size = payload.len() as u32;
        data_section.extend_from_slice(payload);
        entries.push((sig, offset, size));
        (offset, size)
    };

    add_tag(*b"desc", &desc_bytes);
    add_tag(*b"cprt", &cprt_bytes);
    add_tag(*b"wtpt", &wtpt_bytes);
    add_tag(*b"chad", &chad_bytes);
    add_tag(*b"rXYZ", &rxyz_bytes);
    add_tag(*b"gXYZ", &gxyz_bytes);
    add_tag(*b"bXYZ", &bxyz_bytes);
    let (trc_off, trc_sz) = add_tag(*b"rTRC", &trc_tag);
    entries.push((*b"gTRC", trc_off, trc_sz));
    entries.push((*b"bTRC", trc_off, trc_sz));
    pad4(&mut data_section);

    let total_size = (header_and_table_len + data_section.len()) as u32;

    let mut out = Vec::with_capacity(total_size as usize);
    // 128-byte ICC v2.4 header
    push_u32_be(&mut out, total_size); // 0..4 Profile size
    out.extend_from_slice(b"LUMA"); // 4..8 Preferred CMM
    out.extend_from_slice(&[0x02, 0x40, 0x00, 0x00]); // 8..12 Version 2.4.0
    out.extend_from_slice(b"mntr"); // 12..16 Device class: Display
    out.extend_from_slice(b"RGB "); // 16..20 Data color space
    out.extend_from_slice(b"XYZ "); // 20..24 PCS
    // 24..36 Creation date: 2026-01-01 00:00:00
    push_u16_be(&mut out, 2026);
    push_u16_be(&mut out, 1);
    push_u16_be(&mut out, 1);
    push_u16_be(&mut out, 0);
    push_u16_be(&mut out, 0);
    push_u16_be(&mut out, 0);
    out.extend_from_slice(b"acsp"); // 36..40 Signature
    out.extend_from_slice(b"APPL"); // 40..44 Primary platform
    push_u32_be(&mut out, 0); // 44..48 Flags
    out.extend_from_slice(b"LUMA"); // 48..52 Manufacturer
    push_u32_be(&mut out, 0); // 52..56 Model
    out.extend_from_slice(&[0u8; 8]); // 56..64 Attributes
    push_u32_be(&mut out, 1); // 64..68 Rendering intent: Relative colorimetric
    // 68..80 PCS Illuminant D50
    push_i32_be(&mut out, s15fixed16(D50_XYZ[0]));
    push_i32_be(&mut out, s15fixed16(D50_XYZ[1]));
    push_i32_be(&mut out, s15fixed16(D50_XYZ[2]));
    out.extend_from_slice(b"LUMA"); // 80..84 Creator
    out.extend_from_slice(&[0u8; 44]); // 84..128 Profile ID + reserved
    debug_assert_eq!(out.len(), 128);

    // Tag table
    push_u32_be(&mut out, tag_count);
    for (sig, off, sz) in entries {
        out.extend_from_slice(&sig);
        push_u32_be(&mut out, off);
        push_u32_be(&mut out, sz);
    }
    debug_assert_eq!(out.len(), header_and_table_len);
    out.extend_from_slice(&data_section);
    debug_assert_eq!(out.len(), total_size as usize);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calibration::build_camera_transform;
    use crate::spaces::{
        ciede2000, oklab_to_rec2020, rec2020_to_oklab, srgb_eotf, srgb_oetf,
    };
    use luma_core::RawMetadata;

    #[test]
    fn oklab_roundtrip_rec2020() {
        let samples = [
            [0.18, 0.18, 0.18],
            [0.8, 0.2, 0.1],
            [0.05, 0.5, 0.9],
            [0.95, 0.92, 0.1],
        ];
        for rgb in samples {
            let lab = rec2020_to_oklab(rgb);
            let back = oklab_to_rec2020(lab);
            for c in 0..3 {
                assert!(
                    (rgb[c] - back[c]).abs() < 1e-4,
                    "roundtrip mismatch: {rgb:?} -> {back:?}"
                );
            }
        }
    }

    #[test]
    fn srgb_transfer_roundtrip() {
        for i in 0..=100 {
            let x = i as f32 / 100.0;
            let y = srgb_eotf(srgb_oetf(x));
            assert!((x - y).abs() < 1e-5);
        }
    }

    #[test]
    fn ciede2000_sharma_reference_pair_1() {
        // Sharma et al. 2005 Table 1, pair 1: (50, 2.6772, -79.7751) vs (50, 0, -82.7485) => 2.0425
        let de = ciede2000([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485]);
        assert!((de - 2.0425).abs() < 0.001, "got {de}");
    }

    #[test]
    fn dng_identity_calibration_maps_white_to_white() {
        let mut meta = RawMetadata::default();
        // Camera whose native space is sRGB D50
        let d65_to_d50 = adapt_matrix(D65_XYZ, D50_XYZ, AdaptationMethod::Bradford, 1.0);
        let xyz_d50_to_srgb = crate::spaces::XYZ_D65_TO_SRGB
            .mul(d65_to_d50.invert().unwrap())
            .to_f32()
            .0;
        meta.color_matrix_1 = Some(xyz_d50_to_srgb);
        meta.calibration_illuminant_1 = Some(21); // D65
        meta.as_shot_neutral = Some([1.0, 1.0, 1.0]);

        let tf = build_camera_transform(&meta, None, None, 0.0, 1.0);
        let white_rec2020 = tf.wb_cam_to_rec2020.mul_vec([1.0, 1.0, 1.0]);
        for c in 0..3 {
            assert!(
                (white_rec2020[c] - 1.0).abs() < 0.02,
                "expected white near 1.0, got {white_rec2020:?}"
            );
        }
    }

    #[test]
    fn icc_profiles_have_valid_headers() {
        for space in [
            OutputColorSpace::Srgb,
            OutputColorSpace::DisplayP3,
            OutputColorSpace::AdobeRgb,
            OutputColorSpace::Rec2020,
            OutputColorSpace::LinearRec2020,
        ] {
            let icc = generate_icc_profile(space);
            assert!(icc.len() >= 128);
            assert_eq!(&icc[36..40], b"acsp");
            let declared_len = u32::from_be_bytes([icc[0], icc[1], icc[2], icc[3]]) as usize;
            assert_eq!(declared_len, icc.len());
        }
    }
}
