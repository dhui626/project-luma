use luma_core::{OutputColorSpace, RawMetadata, ENGINE_VERSION};

/// Build a clean, standards-compliant EXIF TIFF payload (without the leading `Exif\0\0` marker)
/// preserving photographic metadata while respecting `strip_location` and setting Orientation = 1
/// (since Luma always renders pixels in canonical upright orientation).
pub fn build_exif_tiff_bytes(
    meta: &RawMetadata,
    color_space: OutputColorSpace,
    strip_location: bool,
) -> Vec<u8> {
    let _ = strip_location; // Luma never copies raw GPS IFD tags; explicitly zero GPS when building fresh EXIF.
    let mut buf = Vec::with_capacity(512);
    // TIFF Little-Endian Header ("II", 42, IFD0 offset = 8)
    buf.extend_from_slice(b"II");
    buf.extend_from_slice(&42u16.to_le_bytes());
    buf.extend_from_slice(&8u32.to_le_bytes());

    struct Entry {
        tag: u16,
        ty: u16,
        count: u32,
        data: Vec<u8>,
    }

    let make_ascii = |tag: u16, s: &str| -> Entry {
        let mut d = s.as_bytes().to_vec();
        d.push(0);
        Entry {
            tag,
            ty: 2,
            count: d.len() as u32,
            data: d,
        }
    };
    let make_u16 = |tag: u16, v: u16| -> Entry {
        Entry {
            tag,
            ty: 3,
            count: 1,
            data: v.to_le_bytes().to_vec(),
        }
    };
    let make_u32 = |tag: u16, v: u32| -> Entry {
        Entry {
            tag,
            ty: 4,
            count: 1,
            data: v.to_le_bytes().to_vec(),
        }
    };
    let make_rational = |tag: u16, val: f64| -> Entry {
        let (num, den): (u32, u32) = if val <= 0.0 || !val.is_finite() {
            (0, 1)
        } else if val < 1.0 {
            let d = (1.0 / val).round().clamp(1.0, 1_000_000.0) as u32;
            (1, d)
        } else {
            let n = (val * 1000.0).round().clamp(0.0, u32::MAX as f64) as u32;
            (n, 1000)
        };
        let mut d = Vec::with_capacity(8);
        d.extend_from_slice(&num.to_le_bytes());
        d.extend_from_slice(&den.to_le_bytes());
        Entry {
            tag,
            ty: 5,
            count: 1,
            data: d,
        }
    };
    let make_srational = |tag: u16, val: f64| -> Entry {
        let n = (val * 1000.0).round().clamp(i32::MIN as f64, i32::MAX as f64) as i32;
        let mut d = Vec::with_capacity(8);
        d.extend_from_slice(&n.to_le_bytes());
        d.extend_from_slice(&1000i32.to_le_bytes());
        Entry {
            tag,
            ty: 10,
            count: 1,
            data: d,
        }
    };

    let mut ifd0: Vec<Entry> = Vec::new();
    if let Some(ref make) = meta.make {
        if !make.trim().is_empty() {
            ifd0.push(make_ascii(271, make.trim()));
        }
    }
    if let Some(ref model) = meta.model {
        if !model.trim().is_empty() {
            ifd0.push(make_ascii(272, model.trim()));
        }
    }
    // Orientation = 1 (Normal; pixels are already rotated upright)
    ifd0.push(make_u16(274, 1));
    ifd0.push(make_ascii(305, &format!("Project Luma {ENGINE_VERSION}")));

    // EXIF SubIFD entries
    let mut exif: Vec<Entry> = Vec::new();
    if let Some(exp) = meta.exposure_time_s {
        exif.push(make_rational(33434, exp));
    }
    if let Some(fnm) = meta.f_number {
        exif.push(make_rational(33437, fnm));
    }
    if let Some(iso) = meta.iso {
        exif.push(make_u16(34855, iso.min(u16::MAX as u32) as u16));
    }
    if let Some(ref dt) = meta.datetime_original {
        if !dt.trim().is_empty() {
            exif.push(make_ascii(36867, dt.trim()));
        }
    }
    if let Some(bias) = meta.exposure_bias_ev {
        exif.push(make_srational(37380, bias));
    }
    if let Some(fl) = meta.focal_length_mm {
        exif.push(make_rational(37386, fl));
    }
    // ColorSpace tag: 1 = sRGB, 0xFFFF = Uncalibrated (with ICC profile)
    let cs_tag = if color_space == OutputColorSpace::Srgb {
        1u16
    } else {
        0xFFFFu16
    };
    exif.push(make_u16(40961, cs_tag));
    if let Some(fl35) = meta.focal_length_35mm {
        exif.push(make_u16(41989, fl35));
    }
    if let Some(ref lens) = meta.lens_model {
        if !lens.trim().is_empty() {
            exif.push(make_ascii(42036, lens.trim()));
        }
    }

    // Reserve placeholder for EXIF SubIFD pointer in IFD0
    let has_exif = !exif.is_empty();
    if has_exif {
        ifd0.push(make_u32(34665, 0)); // patched below
    }

    ifd0.sort_by_key(|e| e.tag);
    exif.sort_by_key(|e| e.tag);

    // Serialize IFD0
    let ifd0_start = buf.len();
    let ifd0_table_len = 2 + ifd0.len() * 12 + 4;
    let mut data_off = ifd0_start + ifd0_table_len;
    let mut overflow = Vec::new();
    let mut exif_ptr_pos = None;

    buf.extend_from_slice(&(ifd0.len() as u16).to_le_bytes());
    for entry in &ifd0 {
        buf.extend_from_slice(&entry.tag.to_le_bytes());
        buf.extend_from_slice(&entry.ty.to_le_bytes());
        buf.extend_from_slice(&entry.count.to_le_bytes());
        if entry.tag == 34665 {
            exif_ptr_pos = Some(buf.len());
            buf.extend_from_slice(&0u32.to_le_bytes());
        } else if entry.data.len() <= 4 {
            let mut pad = [0u8; 4];
            pad[..entry.data.len()].copy_from_slice(&entry.data);
            buf.extend_from_slice(&pad);
        } else {
            buf.extend_from_slice(&(data_off as u32).to_le_bytes());
            overflow.extend_from_slice(&entry.data);
            if overflow.len() % 2 != 0 {
                overflow.push(0);
            }
            data_off = ifd0_start + ifd0_table_len + overflow.len();
        }
    }
    buf.extend_from_slice(&0u32.to_le_bytes()); // Next IFD = 0
    buf.extend_from_slice(&overflow);

    if has_exif {
        if buf.len() % 2 != 0 {
            buf.push(0);
        }
        let exif_off = buf.len();
        if let Some(pos) = exif_ptr_pos {
            buf[pos..pos + 4].copy_from_slice(&(exif_off as u32).to_le_bytes());
        }
        let exif_table_len = 2 + exif.len() * 12 + 4;
        let mut ex_data_off = exif_off + exif_table_len;
        let mut ex_overflow = Vec::new();

        buf.extend_from_slice(&(exif.len() as u16).to_le_bytes());
        for entry in &exif {
            buf.extend_from_slice(&entry.tag.to_le_bytes());
            buf.extend_from_slice(&entry.ty.to_le_bytes());
            buf.extend_from_slice(&entry.count.to_le_bytes());
            if entry.data.len() <= 4 {
                let mut pad = [0u8; 4];
                pad[..entry.data.len()].copy_from_slice(&entry.data);
                buf.extend_from_slice(&pad);
            } else {
                buf.extend_from_slice(&(ex_data_off as u32).to_le_bytes());
                ex_overflow.extend_from_slice(&entry.data);
                if ex_overflow.len() % 2 != 0 {
                    ex_overflow.push(0);
                }
                ex_data_off = exif_off + exif_table_len + ex_overflow.len();
            }
        }
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&ex_overflow);
    }

    buf
}

/// Inject an APP1 EXIF segment immediately after the SOI (`FF D8`) marker of an encoded JPEG.
pub fn inject_jpeg_exif(jpeg_bytes: &[u8], exif_tiff: &[u8]) -> Vec<u8> {
    if jpeg_bytes.len() < 4 || jpeg_bytes[0] != 0xFF || jpeg_bytes[1] != 0xD8 {
        return jpeg_bytes.to_vec();
    }
    let payload_len = 6 + exif_tiff.len();
    if payload_len + 2 > u16::MAX as usize {
        return jpeg_bytes.to_vec();
    }
    let mut out = Vec::with_capacity(jpeg_bytes.len() + payload_len + 4);
    out.extend_from_slice(&jpeg_bytes[..2]);
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&((payload_len + 2) as u16).to_be_bytes());
    out.extend_from_slice(b"Exif\0\0");
    out.extend_from_slice(exif_tiff);
    out.extend_from_slice(&jpeg_bytes[2..]);
    out
}
