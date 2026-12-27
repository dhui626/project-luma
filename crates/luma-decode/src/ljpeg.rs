use luma_core::{LumaError, Result};

/// Decoded ITU-T T.81 Lossless JPEG (SOF3) frame.
#[derive(Debug)]
pub struct LjpegFrame {
    pub width: usize,
    pub height: usize,
    pub components: usize,
    pub precision: u8,
    /// Interleaved decoded samples of length `width * height * components`.
    pub data: Vec<u16>,
}

#[derive(Clone)]
struct HuffTable {
    /// Fast 12-bit lookup: `(code_len, symbol)`, `code_len == 0` means code > 12 bits.
    fast: Vec<(u8, u8)>,
    /// Canonical table for codes up to 16 bits.
    max_code: [i32; 17],
    val_offset: [i32; 17],
    huff_val: Vec<u8>,
}

impl HuffTable {
    fn build(bits: &[u8; 16], vals: &[u8]) -> Result<Self> {
        let mut huff_val = vals.to_vec();
        let mut max_code = [-1i32; 17];
        let mut val_offset = [0i32; 17];
        let mut fast = vec![(0u8, 0u8); 4096];

        let mut code: i32 = 0;
        let mut idx: usize = 0;
        for len in 1..=16usize {
            let count = bits[len - 1] as usize;
            if count > 0 {
                val_offset[len] = (idx as i32) - code;
                for _ in 0..count {
                    if idx >= huff_val.len() {
                        huff_val.push(0);
                    }
                    let sym = huff_val[idx];
                    if len <= 12 {
                        let shift = 12 - len;
                        let start = (code as usize) << shift;
                        let fill = 1usize << shift;
                        for entry in &mut fast[start..(start + fill).min(4096)] {
                            *entry = (len as u8, sym);
                        }
                    }
                    code += 1;
                    idx += 1;
                }
                max_code[len] = code - 1;
            }
            code <<= 1;
        }
        Ok(Self {
            fast,
            max_code,
            val_offset,
            huff_val,
        })
    }
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit_buf: u64,
    bits_left: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        Self {
            data,
            pos,
            bit_buf: 0,
            bits_left: 0,
        }
    }

    #[inline(always)]
    fn fill(&mut self) {
        while self.bits_left <= 48 && self.pos < self.data.len() {
            let b = self.data[self.pos];
            self.pos += 1;
            if b == 0xFF {
                if self.pos < self.data.len() {
                    let next = self.data[self.pos];
                    if next == 0x00 {
                        // Byte-stuffed literal 0xFF
                        self.pos += 1;
                    } else if (0xD0..=0xD7).contains(&next) || next == 0xD9 {
                        // Hit RSTm or EOI marker: step back so sync_restart can consume it, pad zeros
                        self.pos -= 1;
                        self.bit_buf <<= 8;
                        self.bits_left += 8;
                        continue;
                    } else {
                        // Skip unexpected fill 0xFF bytes
                        while self.pos < self.data.len() && self.data[self.pos] == 0xFF {
                            self.pos += 1;
                        }
                        if self.pos < self.data.len() && self.data[self.pos] == 0x00 {
                            self.pos += 1;
                        } else {
                            self.pos = self.pos.saturating_sub(1);
                            self.bit_buf <<= 8;
                            self.bits_left += 8;
                            continue;
                        }
                    }
                }
            }
            self.bit_buf = (self.bit_buf << 8) | (b as u64);
            self.bits_left += 8;
        }
    }

    #[inline(always)]
    fn decode_huff(&mut self, table: &HuffTable) -> Result<u8> {
        if self.bits_left < 16 {
            self.fill();
        }
        if self.bits_left >= 12 {
            let peek = ((self.bit_buf >> (self.bits_left - 12)) & 0xFFF) as usize;
            let (len, sym) = table.fast[peek];
            if len != 0 {
                self.bits_left -= len as u32;
                return Ok(sym);
            }
        }
        // Slow path for 13..16-bit codes (or near end of stream)
        let mut code: i32 = 0;
        for len in 1..=16usize {
            if self.bits_left == 0 {
                self.fill();
                if self.bits_left == 0 {
                    return Ok(0);
                }
            }
            self.bits_left -= 1;
            let bit = ((self.bit_buf >> self.bits_left) & 1) as i32;
            code = (code << 1) | bit;
            if code <= table.max_code[len] {
                let idx = (code + table.val_offset[len]) as usize;
                return Ok(table.huff_val.get(idx).copied().unwrap_or(0));
            }
        }
        Err(LumaError::Decode("Invalid Huffman code in Lossless JPEG".to_string()))
    }

    #[inline(always)]
    fn decode_diff(&mut self, table: &HuffTable) -> Result<i32> {
        let ssss = self.decode_huff(table)? as u32;
        if ssss == 0 {
            return Ok(0);
        }
        if ssss == 16 {
            return Ok(-32768);
        }
        if ssss > 16 {
            return Err(LumaError::Decode(format!("Invalid LJPEG SSSS={ssss}")));
        }
        if self.bits_left < ssss {
            self.fill();
        }
        let bits = if self.bits_left >= ssss {
            self.bits_left -= ssss;
            ((self.bit_buf >> self.bits_left) & ((1u64 << ssss) - 1)) as i32
        } else {
            0
        };
        // ITU-T T.81 Table H.2 sign extension
        if (bits & (1 << (ssss - 1))) == 0 {
            Ok(bits - ((1 << ssss) - 1))
        } else {
            Ok(bits)
        }
    }

    /// Flush partial bits and advance past the next `FF D0..D7` restart marker.
    fn sync_restart_marker(&mut self) {
        // Rewind any unread whole bytes still sitting in `bit_buf`
        // (Only rewind bytes that were NOT zero-padded at a marker)
        let unread_bytes = (self.bits_left / 8) as usize;
        // Scan forward from safe position to locate the 0xFF 0xD0..0xD7 marker cleanly
        let search_start = self.pos.saturating_sub(unread_bytes + 4);
        let mut p = search_start;
        while p + 1 < self.data.len() {
            if self.data[p] == 0xFF && (0xD0..=0xD7).contains(&self.data[p + 1]) {
                self.pos = p + 2;
                self.bit_buf = 0;
                self.bits_left = 0;
                return;
            }
            p += 1;
        }
        self.bit_buf = 0;
        self.bits_left = 0;
    }
}

/// Check if a JPEG byte stream uses Lossless JPEG (SOF3 = `0xFFC3`).
pub fn is_lossless_jpeg(bytes: &[u8]) -> bool {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return false;
    }
    let mut i = 2usize;
    while i + 3 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let m = bytes[i + 1];
        if m == 0xC3 {
            return true;
        }
        if m == 0xC0 || m == 0xC1 || m == 0xC2 || m == 0xDA || m == 0xD9 {
            return false;
        }
        if m == 0x00 || m == 0xD8 || (0xD0..=0xD7).contains(&m) {
            i += 2;
            continue;
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        if len < 2 {
            break;
        }
        i += 2 + len;
    }
    false
}

/// Decode an ITU-T T.81 Lossless JPEG (SOF3) stream (supports multiple DHTs, 1..4 components,
/// predictors Ss=1..7, point transform Al, and DRI restart intervals).
pub fn decode_lossless_jpeg(bytes: &[u8]) -> Result<LjpegFrame> {
    if bytes.len() < 8 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return Err(LumaError::Decode("Missing JPEG SOI in LJPEG stream".to_string()));
    }

    let mut precision: u8 = 0;
    let mut height: usize = 0;
    let mut width: usize = 0;
    let mut num_comp: usize = 0;
    let mut comp_ids = [0u8; 4];
    let mut tables: [Option<HuffTable>; 4] = [None, None, None, None];
    let mut restart_interval: usize = 0;
    let mut scan_table_sel = [0usize; 4];
    let mut predictor: u8 = 1;
    let mut point_transform: u8 = 0;
    let mut scan_start: Option<usize> = None;

    let mut i = 2usize;
    while i + 3 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        while i + 1 < bytes.len() && bytes[i + 1] == 0xFF {
            i += 1;
        }
        if i + 1 >= bytes.len() {
            break;
        }
        let marker = bytes[i + 1];
        if marker == 0xD9 {
            break;
        }
        if marker == 0xD8 || (0xD0..=0xD7).contains(&marker) {
            i += 2;
            continue;
        }
        if i + 4 > bytes.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        if seg_len < 2 || i + 2 + seg_len > bytes.len() {
            return Err(LumaError::Decode("Truncated LJPEG marker segment".to_string()));
        }
        let seg = &bytes[i + 4..i + 2 + seg_len];

        match marker {
            0xC3 => {
                // SOF3 (Lossless Huffman)
                if seg.len() < 6 {
                    return Err(LumaError::Decode("Truncated SOF3".to_string()));
                }
                precision = seg[0];
                height = u16::from_be_bytes([seg[1], seg[2]]) as usize;
                width = u16::from_be_bytes([seg[3], seg[4]]) as usize;
                num_comp = seg[5] as usize;
                if num_comp == 0 || num_comp > 4 || seg.len() < 6 + num_comp * 3 {
                    return Err(LumaError::Decode(format!(
                        "Unsupported LJPEG component count {num_comp}"
                    )));
                }
                for c in 0..num_comp {
                    comp_ids[c] = seg[6 + c * 3];
                    let hv = seg[6 + c * 3 + 1];
                    if hv != 0x11 {
                        return Err(LumaError::UnsupportedFormat(format!(
                            "Non-1x1 LJPEG subsampling (0x{hv:02x}) deferred to fallback"
                        )));
                    }
                }
            }
            0xC4 => {
                // DHT (one or more tables inside a single DHT marker)
                let mut p = 0usize;
                while p + 17 <= seg.len() {
                    let tc_th = seg[p];
                    let th = (tc_th & 0x0F) as usize;
                    let mut bits = [0u8; 16];
                    bits.copy_from_slice(&seg[p + 1..p + 17]);
                    let total: usize = bits.iter().map(|&b| b as usize).sum();
                    p += 17;
                    if p + total > seg.len() {
                        return Err(LumaError::Decode("Truncated DHT values".to_string()));
                    }
                    if th < 4 {
                        tables[th] = Some(HuffTable::build(&bits, &seg[p..p + total])?);
                    }
                    p += total;
                }
            }
            0xDD => {
                // DRI (Define Restart Interval)
                if seg.len() >= 2 {
                    restart_interval = u16::from_be_bytes([seg[0], seg[1]]) as usize;
                }
            }
            0xDA => {
                // SOS (Start of Scan)
                if seg.len() < 4 {
                    return Err(LumaError::Decode("Truncated SOS".to_string()));
                }
                let ns = seg[0] as usize;
                if ns != num_comp || seg.len() < 1 + ns * 2 + 3 {
                    return Err(LumaError::Decode("SOS component mismatch".to_string()));
                }
                for s in 0..ns {
                    let cid = seg[1 + s * 2];
                    let td = (seg[1 + s * 2 + 1] >> 4) as usize;
                    let comp_idx = comp_ids[..num_comp]
                        .iter()
                        .position(|&id| id == cid)
                        .unwrap_or(s);
                    scan_table_sel[comp_idx] = td.min(3);
                }
                predictor = seg[1 + ns * 2];
                point_transform = seg[1 + ns * 2 + 2] & 0x0F;
                scan_start = Some(i + 2 + seg_len);
                break;
            }
            _ => {}
        }
        i += 2 + seg_len;
    }

    let start = scan_start.ok_or_else(|| LumaError::Decode("Missing LJPEG SOS".to_string()))?;
    if width == 0 || height == 0 || precision < 2 || precision > 16 {
        return Err(LumaError::Decode(format!(
            "Invalid LJPEG geometry {width}x{height} P={precision}"
        )));
    }
    let h_tables: Vec<&HuffTable> = (0..num_comp)
        .map(|c| {
            tables[scan_table_sel[c]]
                .as_ref()
                .ok_or_else(|| LumaError::Decode(format!("Missing DHT table {}", scan_table_sel[c])))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut out = vec![0u16; width * height * num_comp];
    let mut br = BitReader::new(bytes, start);
    let init_pred: i32 = 1 << ((precision as i32) - (point_transform as i32) - 1);
    let shift = point_transform as u32;
    let stride = width * num_comp;

    let mut mcu_in_interval = 0usize;
    let mut at_restart_row = true;

    for y in 0..height {
        let row_off = y * stride;
        for x in 0..width {
            if restart_interval > 0 && mcu_in_interval == restart_interval {
                br.sync_restart_marker();
                mcu_in_interval = 0;
                at_restart_row = true;
            }
            let px_off = row_off + x * num_comp;
            for c in 0..num_comp {
                let pred: i32 = if at_restart_row && x == 0 {
                    init_pred
                } else if at_restart_row {
                    // First row (or first line after restart): predictor 1 (left neighbor Ra)
                    out[px_off - num_comp + c] as i32
                } else if x == 0 {
                    // First column of subsequent rows: predictor 2 (above neighbor Rb)
                    out[px_off - stride + c] as i32
                } else {
                    let ra = out[px_off - num_comp + c] as i32;
                    let rb = out[px_off - stride + c] as i32;
                    let rc = out[px_off - stride - num_comp + c] as i32;
                    match predictor {
                        1 => ra,
                        2 => rb,
                        3 => rc,
                        4 => ra + rb - rc,
                        5 => ra + ((rb - rc) >> 1),
                        6 => rb + ((ra - rc) >> 1),
                        7 => (ra + rb) >> 1,
                        _ => ra,
                    }
                };
                let diff = br.decode_diff(h_tables[c])?;
                let val = ((pred + diff) & 0xFFFF) as u16;
                out[px_off + c] = val;
            }
            mcu_in_interval += 1;
            if restart_interval > 0 && mcu_in_interval == restart_interval {
                // Next pixel will trigger restart
            }
        }
        at_restart_row = false;
    }

    if shift > 0 {
        for v in &mut out {
            *v = v.wrapping_shl(shift);
        }
    }

    Ok(LjpegFrame {
        width,
        height,
        components: num_comp,
        precision,
        data: out,
    })
}
