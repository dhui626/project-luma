pub mod dng;
pub mod ljpeg;
pub mod rawler_backend;

use luma_core::{EmbeddedPreviewInfo, LumaError, RawImage, RawMetadata, Result};
use std::path::Path;

/// Maximum pixel count permitted during decoding to prevent OOM on corrupted headers (250 MP).
pub const MAX_DECODE_PIXELS: usize = 250_000_000;

/// Decode a RAW or DNG file into a `RawImage` (Bayer CFA or Linear RGB) + full `RawMetadata`.
pub fn decode_raw_file(path: &Path) -> Result<RawImage> {
    let bytes = std::fs::read(path)?;
    decode_raw_bytes(&bytes, path)
}

/// Decode a RAW or DNG buffer from memory.
pub fn decode_raw_bytes(bytes: &[u8], hint_path: &Path) -> Result<RawImage> {
    if bytes.len() < 16 {
        return Err(LumaError::Decode(format!(
            "File too small ({} bytes) to be a valid RAW/DNG file: {}",
            bytes.len(),
            hint_path.display()
        )));
    }

    let ext = hint_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Try native TIFF/DNG parser first for TIFF-headered files (captures full DNG tags,
    // Linear DNG, Float DNG, Deflate, Lossy JPEG DNG, GainMap/OpcodeList, NoiseProfile, previews).
    let dng_parsed = if dng::is_tiff_header(bytes) {
        dng::parse_dng_container(bytes).ok()
    } else {
        None
    };

    if let Some(ref container) = dng_parsed {
        if container.is_dng || ext == "dng" {
            // Try decoding pixels directly via our native DNG decoder (Uncompressed, Deflate, Float, Linear, Lossy JPEG).
            if let Ok(img) = dng::decode_dng_pixels(bytes, container) {
                return Ok(img);
            }
            // Otherwise (e.g. Lossless JPEG SOF3 DNG), decode pixels with `rawler` and enrich with our full native DNG metadata!
            if let Ok(mut img) = rawler_backend::decode_with_rawler(bytes, hint_path) {
                dng::merge_native_dng_metadata(&mut img.metadata, &container.metadata);
                img.metadata.input_format = "DNG".to_string();
                img.metadata.decoder_backend = "rawler+native-dng-meta".to_string();
                return Ok(img);
            }
        }
    }

    // Fallback to `rawler` for proprietary RAW formats (ARW, CR2, CR3, NEF, RAF, RW2, ORF, PEF, etc.)
    match rawler_backend::decode_with_rawler(bytes, hint_path) {
        Ok(mut img) => {
            if let Some(ref container) = dng_parsed {
                dng::merge_native_dng_metadata(&mut img.metadata, &container.metadata);
            }
            Ok(img)
        }
        Err(rawler_err) => {
            // Last resort: if it was a valid TIFF container without explicit DNG version tag, try native decode
            if let Some(ref container) = dng_parsed {
                if let Ok(img) = dng::decode_dng_pixels(bytes, container) {
                    return Ok(img);
                }
            }
            Err(rawler_err)
        }
    }
}

/// Fast metadata-only inspection (does not unpack full sensor pixels when native TIFF/DNG parsing succeeds).
pub fn inspect_raw_file(path: &Path) -> Result<(RawMetadata, String)> {
    let bytes = std::fs::read(path)?;
    if bytes.len() < 16 {
        return Err(LumaError::Decode("File too small to inspect".to_string()));
    }
    if dng::is_tiff_header(&bytes) {
        if let Ok(container) = dng::parse_dng_container(&bytes) {
            if container.is_dng && container.metadata.raw_width > 0 {
                let layout = container.sensor_layout().display_name();
                return Ok((container.metadata, layout));
            }
        }
    }
    let img = decode_raw_bytes(&bytes, path)?;
    let layout = img.layout.display_name();
    Ok((img.metadata, layout))
}

/// List embedded previews without decoding sensor pixels.
pub fn list_embedded_previews(path: &Path) -> Result<Vec<EmbeddedPreviewInfo>> {
    let bytes = std::fs::read(path)?;
    if dng::is_tiff_header(&bytes) {
        if let Ok(container) = dng::parse_dng_container(&bytes) {
            if !container.metadata.embedded_previews.is_empty() {
                return Ok(container.metadata.embedded_previews);
            }
        }
    }
    // Try rawler preview extraction as fallback
    if let Ok(Some(preview_bytes)) = rawler_backend::extract_rawler_preview(&bytes) {
        return Ok(vec![EmbeddedPreviewInfo {
            index: 0,
            width: 0,
            height: 0,
            format: "JPEG".to_string(),
            byte_len: preview_bytes.len(),
            offset: 0,
        }]);
    }
    Ok(Vec::new())
}

/// Extract the best (largest) or indexed embedded JPEG preview verbatim without recompression.
pub fn extract_embedded_preview(path: &Path, index: Option<usize>) -> Result<(Vec<u8>, EmbeddedPreviewInfo)> {
    let bytes = std::fs::read(path)?;
    if dng::is_tiff_header(&bytes) {
        if let Ok(container) = dng::parse_dng_container(&bytes) {
            if !container.metadata.embedded_previews.is_empty() {
                let info = if let Some(idx) = index {
                    container
                        .metadata
                        .embedded_previews
                        .iter()
                        .find(|p| p.index == idx)
                        .cloned()
                        .ok_or_else(|| {
                            LumaError::InvalidParameter(format!("Preview index {idx} not found"))
                        })?
                } else {
                    container
                        .metadata
                        .embedded_previews
                        .iter()
                        .max_by_key(|p| (p.width as u64 * p.height as u64, p.byte_len as u64))
                        .cloned()
                        .unwrap()
                };
                let start = info.offset as usize;
                let end = start.saturating_add(info.byte_len);
                if end <= bytes.len() {
                    return Ok((bytes[start..end].to_vec(), info));
                }
            }
        }
    }
    if let Ok(Some(preview_bytes)) = rawler_backend::extract_rawler_preview(&bytes) {
        let info = EmbeddedPreviewInfo {
            index: 0,
            width: 0,
            height: 0,
            format: "JPEG".to_string(),
            byte_len: preview_bytes.len(),
            offset: 0,
        };
        return Ok((preview_bytes, info));
    }
    Err(LumaError::Decode(format!(
        "No embedded preview found in {}",
        path.display()
    )))
}
