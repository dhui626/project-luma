use luma_core::ImageF32;

/// A labeled image panel for contact-sheet comparison or parameter sweeps.
pub struct ComparisonPanel {
    pub label: String,
    pub image: ImageF32,
}

/// Built-in 5x7 crisp bitmap font for offline labeled contact sheets (ASCII 32..126).
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10011, 0b10101, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '=' => [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        ':' => [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000],
        '/' => [0b00001, 0b00010, 0b00100, 0b00100, 0b01000, 0b10000, 0b00000],
        '%' => [0b11001, 0b11010, 0b00100, 0b00100, 0b01011, 0b10011, 0b00000],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        _ => [0; 7],
    }
}

fn draw_text(img: &mut ImageF32, text: &str, x0: usize, y0: usize, scale: usize, color: [f32; 3]) {
    let mut cx = x0;
    for ch in text.chars() {
        let g = glyph_5x7(ch);
        for (row, bits) in g.iter().enumerate() {
            for col in 0..5 {
                if (bits >> (4 - col)) & 1 != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = cx + col * scale + sx;
                            let py = y0 + row * scale + sy;
                            if px < img.width && py < img.height {
                                img.set_pixel(px, py, color);
                            }
                        }
                    }
                }
            }
        }
        cx += 6 * scale;
    }
}

/// Arrange comparison panels into a clean, dark-neutral labeled grid contact sheet.
pub fn render_contact_sheet(panels: &[ComparisonPanel], max_panel_edge: usize) -> ImageF32 {
    if panels.is_empty() {
        return ImageF32::new(64, 64);
    }

    // Resize panels to uniform dimensions matching the first panel's aspect ratio
    let base_w = panels[0].image.width;
    let base_h = panels[0].image.height;
    let scale = (max_panel_edge as f32 / base_w.max(base_h).max(1) as f32).min(1.0);
    let pw = ((base_w as f32 * scale).round() as usize).max(64);
    let ph = ((base_h as f32 * scale).round() as usize).max(64);

    let cols = match panels.len() {
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 2,
        5 | 6 => 3,
        _ => 4,
    };
    let rows = panels.len().div_ceil(cols);
    let pad = 16usize;
    let label_h = 34usize;
    let cell_w = pw + pad;
    let cell_h = ph + label_h + pad;
    let out_w = cols * cell_w + pad;
    let out_h = rows * cell_h + pad;

    let mut canvas = ImageF32::from_vec(
        out_w,
        out_h,
        vec![0.08f32; out_w * out_h * 3], // Dark neutral surface
    );

    for (idx, panel) in panels.iter().enumerate() {
        let r = idx / cols;
        let c = idx % cols;
        let x0 = pad + c * cell_w;
        let y0 = pad + r * cell_h;

        let resized = if panel.image.width != pw || panel.image.height != ph {
            panel.image.resize_lanczos3(pw, ph)
        } else {
            panel.image.clone()
        };

        // Blit panel
        for y in 0..ph {
            let s = y * pw * 3;
            let d = ((y0 + y) * out_w + x0) * 3;
            canvas.data[d..d + pw * 3].copy_from_slice(&resized.data[s..s + pw * 3]);
        }

        // Subtle label bar below panel
        for y in (y0 + ph)..(y0 + ph + label_h) {
            for x in x0..(x0 + pw) {
                canvas.set_pixel(x, y, [0.11, 0.11, 0.12]);
            }
        }
        draw_text(&mut canvas, &panel.label, x0 + 10, y0 + ph + 10, 2, [0.92, 0.92, 0.94]);
    }

    canvas
}

/// Generate a pixel-aligned amplified difference visualization (`|A - B| * gain`) for diagnostic comparison.
pub fn render_diff_map(a: &ImageF32, b: &ImageF32, gain: f32) -> ImageF32 {
    let b_aligned = if a.width != b.width || a.height != b.height {
        b.resize_lanczos3(a.width, a.height)
    } else {
        b.clone()
    };
    let mut out = ImageF32::new(a.width, a.height);
    for i in 0..out.data.len() {
        out.data[i] = ((a.data[i] - b_aligned.data[i]).abs() * gain).clamp(0.0, 1.0);
    }
    out
}
