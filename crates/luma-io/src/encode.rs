use crate::exif_writer::{build_exif_tiff_bytes, inject_jpeg_exif};
use flate2::write::ZlibEncoder;
use flate2::Compression;
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use luma_color::generate_icc_profile;
use luma_core::{
    BitDepth, ImageF32, LumaError, OutputColorSpace, OutputFormat, OutputOptions, RawMetadata,
    Result,
};
use rayon::prelude::*;
use rgb::FromSlice;
use std::io::{Cursor, Write};
use std::path::Path;

/// Deterministic spatial triangular-PDF dithering noise in [-0.5, +0.5] using a single fast PCG hash.
#[inline(always)]
fn tpdf_noise_half(idx: usize) -> f32 {
    let mut h = (idx as u32).wrapping_mul(747796405).wrapping_add(2891336453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277803737);
    h ^= h >> 22;
    let a = (h & 0xFFFF) as i32;
    let b = ((h >> 16) & 0xFFFF) as i32;
    (a - b) as f32 * (0.5 / 65536.0)
}

/// Quantize float [0, 1] RGB image to 8-bit RGB with deterministic TPDF dithering.
pub fn quantize_u8(img: &ImageF32) -> Vec<u8> {
    let mut out = vec![0u8; img.data.len()];
    out.par_iter_mut().enumerate().for_each(|(i, dst)| {
        let v = img.data[i].clamp(0.0, 1.0) * 255.0 + tpdf_noise_half(i);
        *dst = v.round().clamp(0.0, 255.0) as u8;
    });
    out
}

/// Quantize float [0, 1] RGB image to 16-bit RGB with deterministic TPDF dithering.
pub fn quantize_u16(img: &ImageF32) -> Vec<u16> {
    let mut out = vec![0u16; img.data.len()];
    out.par_iter_mut().enumerate().for_each(|(i, dst)| {
        let v = img.data[i].clamp(0.0, 1.0) * 65535.0 + tpdf_noise_half(i);
        *dst = v.round().clamp(0.0, 65535.0) as u16;
    });
    out
}

/// Encode a display-ready `ImageF32` to the configured output format in memory.
pub fn encode_image(
    img: &ImageF32,
    opts: &OutputOptions,
    meta: Option<&RawMetadata>,
) -> Result<Vec<u8>> {
    let icc = if opts.embed_icc {
        Some(generate_icc_profile(opts.color_space))
    } else {
        None
    };

    match opts.format {
        OutputFormat::Jpeg => encode_jpeg(img, opts, meta, icc.as_deref()),
        OutputFormat::Png => encode_png(img, opts, icc.as_deref()),
        OutputFormat::Tiff => encode_tiff(img, opts, icc.as_deref()),
        OutputFormat::Avif => encode_avif(img, opts),
        OutputFormat::Webp => encode_webp(img, icc.as_deref()),
    }
}

fn encode_jpeg(
    img: &ImageF32,
    opts: &OutputOptions,
    meta: Option<&RawMetadata>,
    icc: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let u8_data = quantize_u8(img);
    let mut buf = Vec::with_capacity(img.width * img.height / 2);
    let mut enc = Encoder::new(&mut buf, opts.quality.clamp(1, 100));
    // Preserve full chroma resolution (4:4:4) at high quality (>= 90), 4:2:0 below
    if opts.quality >= 90 {
        enc.set_sampling_factor(SamplingFactor::R_4_4_4);
    } else {
        enc.set_sampling_factor(SamplingFactor::R_4_2_0);
    }
    if let Some(profile) = icc {
        enc.add_icc_profile(profile)
            .map_err(|e| LumaError::Encode(format!("JPEG ICC embed failed: {e}")))?;
    }
    enc.encode(&u8_data, img.width as u16, img.height as u16, ColorType::Rgb)
        .map_err(|e| LumaError::Encode(format!("JPEG encode failed: {e}")))?;

    if !opts.strip_metadata {
        if let Some(m) = meta {
            let exif = build_exif_tiff_bytes(m, opts.color_space, opts.strip_location);
            buf = inject_jpeg_exif(&buf, &exif);
        }
    }
    Ok(buf)
}

fn encode_png(img: &ImageF32, opts: &OutputOptions, icc: Option<&[u8]>) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width as u32, img.height as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_compression(png::Compression::Fast);
        match opts.depth {
            BitDepth::Bit16 => enc.set_depth(png::BitDepth::Sixteen),
            _ => enc.set_depth(png::BitDepth::Eight),
        }
        let mut writer = enc
            .write_header()
            .map_err(|e| LumaError::Encode(format!("PNG header write failed: {e}")))?;

        // Write standards-compliant iCCP chunk when ICC profile is enabled
        if let Some(profile) = icc {
            let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
            z.write_all(profile)?;
            let compressed = z.finish()?;
            let mut chunk = Vec::with_capacity(16 + compressed.len());
            chunk.extend_from_slice(b"Luma ICC");
            chunk.push(0); // null separator
            chunk.push(0); // compression method 0 = zlib
            chunk.extend_from_slice(&compressed);
            writer
                .write_chunk(png::chunk::ChunkType(*b"iCCP"), &chunk)
                .map_err(|e| LumaError::Encode(format!("PNG iCCP write failed: {e}")))?;
        }

        match opts.depth {
            BitDepth::Bit16 => {
                let u16_data = quantize_u16(img);
                let mut be_bytes = Vec::with_capacity(u16_data.len() * 2);
                for v in u16_data {
                    be_bytes.extend_from_slice(&v.to_be_bytes());
                }
                writer
                    .write_image_data(&be_bytes)
                    .map_err(|e| LumaError::Encode(format!("PNG 16-bit encode failed: {e}")))?;
            }
            _ => {
                let u8_data = quantize_u8(img);
                writer
                    .write_image_data(&u8_data)
                    .map_err(|e| LumaError::Encode(format!("PNG 8-bit encode failed: {e}")))?;
            }
        }
    }
    Ok(out)
}

fn encode_tiff(img: &ImageF32, opts: &OutputOptions, icc: Option<&[u8]>) -> Result<Vec<u8>> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut enc = tiff::encoder::TiffEncoder::new(&mut cursor)
            .map_err(|e| LumaError::Encode(format!("TIFF encoder init failed: {e}")))?;
        let w = img.width as u32;
        let h = img.height as u32;
        match opts.depth {
            BitDepth::Float32 => {
                let mut image = enc
                    .new_image::<tiff::encoder::colortype::RGB32Float>(w, h)
                    .map_err(|e| LumaError::Encode(format!("TIFF 32f init failed: {e}")))?;
                if let Some(profile) = icc {
                    image
                        .encoder()
                        .write_tag(tiff::tags::Tag::Unknown(34675), profile)
                        .ok();
                }
                image
                    .write_data(&img.data)
                    .map_err(|e| LumaError::Encode(format!("TIFF 32f write failed: {e}")))?;
            }
            BitDepth::Bit16 => {
                let u16_data = quantize_u16(img);
                let mut image = enc
                    .new_image::<tiff::encoder::colortype::RGB16>(w, h)
                    .map_err(|e| LumaError::Encode(format!("TIFF 16-bit init failed: {e}")))?;
                if let Some(profile) = icc {
                    image
                        .encoder()
                        .write_tag(tiff::tags::Tag::Unknown(34675), profile)
                        .ok();
                }
                image
                    .write_data(&u16_data)
                    .map_err(|e| LumaError::Encode(format!("TIFF 16-bit write failed: {e}")))?;
            }
            BitDepth::Bit8 => {
                let u8_data = quantize_u8(img);
                let mut image = enc
                    .new_image::<tiff::encoder::colortype::RGB8>(w, h)
                    .map_err(|e| LumaError::Encode(format!("TIFF 8-bit init failed: {e}")))?;
                if let Some(profile) = icc {
                    image
                        .encoder()
                        .write_tag(tiff::tags::Tag::Unknown(34675), profile)
                        .ok();
                }
                image
                    .write_data(&u8_data)
                    .map_err(|e| LumaError::Encode(format!("TIFF 8-bit write failed: {e}")))?;
            }
        }
    }
    Ok(cursor.into_inner())
}

fn encode_avif(img: &ImageF32, opts: &OutputOptions) -> Result<Vec<u8>> {
    let u8_data = quantize_u8(img);
    let pixels = u8_data.as_rgb();
    let avif_img = ravif::Img::new(pixels, img.width, img.height);
    let color_model = match opts.color_space {
        OutputColorSpace::Srgb | OutputColorSpace::DisplayP3 | OutputColorSpace::Rec2020 => {
            ravif::ColorModel::YCbCr
        }
        _ => ravif::ColorModel::RGB,
    };
    let enc = ravif::Encoder::new()
        .with_quality((opts.quality as f32).clamp(20.0, 100.0))
        .with_speed(6)
        .with_internal_color_model(color_model)
        .with_bit_depth(ravif::BitDepth::Eight);
    let res = enc
        .encode_rgb(avif_img)
        .map_err(|e| LumaError::Encode(format!("AVIF encode failed: {e}")))?;
    Ok(res.avif_file)
}

fn encode_webp(img: &ImageF32, icc: Option<&[u8]>) -> Result<Vec<u8>> {
    let u8_data = quantize_u8(img);
    let mut buf = Vec::new();
    let enc = image_webp::WebPEncoder::new(&mut buf);
    let _ = icc;
    enc.encode(
        &u8_data,
        img.width as u32,
        img.height as u32,
        image_webp::ColorType::Rgb8,
    )
    .map_err(|e| LumaError::Encode(format!("WebP encode failed: {e}")))?;
    Ok(buf)
}

/// Write bytes atomically via a temporary sibling file + rename so partial outputs never exist on disk.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let tmp_path = path.with_file_name(format!(".{fname}.luma-tmp-{pid}-{nanos}"));
    std::fs::write(&tmp_path, bytes)?;
    if let Err(e) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(e.into());
    }
    Ok(())
}

/// Encode and write atomically to disk (or write raw bytes directly to stdout when `path == "-"`).
pub fn write_encoded_image(
    path: &Path,
    img: &ImageF32,
    opts: &OutputOptions,
    meta: Option<&RawMetadata>,
) -> Result<usize> {
    let bytes = encode_image(img, opts, meta)?;
    let len = bytes.len();
    if path.as_os_str() == "-" {
        let mut stdout = std::io::stdout().lock();
        stdout.write_all(&bytes)?;
        stdout.flush()?;
    } else {
        write_atomic(path, &bytes)?;
    }
    Ok(len)
}
