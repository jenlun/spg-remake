//! Draw a ratatui buffer as pixels with the IBM VGA 8x16 font (PxPlus, int10h.org).

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use std::collections::HashMap;

pub const FONT: &[u8] = include_bytes!("../assets/PxPlus_IBM_VGA_8x16.ttf");
pub const CELL_W: usize = 8;
pub const CELL_H: usize = 16;

/// Glyph masks for one scale (cell = 8s x 16s pixels).
pub struct Glyphs {
    font: fontdue::Font,
    scale: usize,
    ascent: f32,
    cache: HashMap<char, Vec<u8>>,
}

impl Glyphs {
    pub fn new(scale: usize) -> Self {
        let font = fontdue::Font::from_bytes(FONT, fontdue::FontSettings::default()).expect("embedded font");
        let mut g = Glyphs { font, scale: 0, ascent: 0.0, cache: HashMap::new() };
        g.set_scale(scale);
        g
    }

    pub fn scale(&self) -> usize {
        self.scale
    }

    pub fn set_scale(&mut self, scale: usize) {
        let scale = scale.max(1);
        if scale != self.scale {
            self.scale = scale;
            self.cache.clear();
            let px = (CELL_H * scale) as f32;
            self.ascent = self.font.horizontal_line_metrics(px).map(|m| m.ascent).unwrap_or(px * 0.75);
        }
    }

    /// Coverage mask of `c`, cell sized, 0..255.
    pub fn mask(&mut self, c: char) -> &[u8] {
        let (cw, ch) = (CELL_W * self.scale, CELL_H * self.scale);
        let (font, ascent) = (&self.font, self.ascent);
        self.cache.entry(c).or_insert_with(|| {
            let mut m = vec![0u8; cw * ch];
            let c = if font.has_glyph(c) { c } else { '?' };
            let (mt, bmp) = font.rasterize(c, ch as f32);
            let top = (ascent - mt.ymin as f32 - mt.height as f32).round() as i32;
            for gy in 0..mt.height {
                for gx in 0..mt.width {
                    let (x, y) = (mt.xmin + gx as i32, top + gy as i32);
                    if x >= 0 && y >= 0 && (x as usize) < cw && (y as usize) < ch {
                        // Pixel font at whole multiples: keep it crisp.
                        m[y as usize * cw + x as usize] = if bmp[gy * mt.width + gx] >= 128 { 255 } else { 0 };
                    }
                }
            }
            m
        })
    }
}

pub fn rgb(c: Color, fg: bool) -> u32 {
    let (r, g, b) = match c {
        Color::Rgb(r, g, b) => (r, g, b),
        Color::Reset => {
            if fg {
                (170, 170, 170)
            } else {
                (0, 0, 0)
            }
        }
        Color::Black => (0, 0, 0),
        Color::Red => (170, 0, 0),
        Color::Green => (0, 170, 0),
        Color::Yellow => (170, 85, 0),
        Color::Blue => (0, 0, 170),
        Color::Magenta => (170, 0, 170),
        Color::Cyan => (0, 170, 170),
        Color::Gray => (170, 170, 170),
        Color::DarkGray => (85, 85, 85),
        Color::LightRed => (255, 85, 85),
        Color::LightGreen => (85, 255, 85),
        Color::LightYellow => (255, 255, 85),
        Color::LightBlue => (85, 85, 255),
        Color::LightMagenta => (255, 85, 255),
        Color::LightCyan => (85, 255, 255),
        Color::White => (255, 255, 255),
        Color::Indexed(_) => {
            if fg {
                (170, 170, 170)
            } else {
                (0, 0, 0)
            }
        }
    };
    (r as u32) << 16 | (g as u32) << 8 | b as u32
}

/// Draw `buf` into `out` (0RGB, `width` pixels per row) with its top-left at (ox, oy).
/// `blink_on` shows blinking text; `cursor` draws an underline cursor in that cell.
pub fn draw(buf: &Buffer, g: &mut Glyphs, out: &mut [u32], width: usize, ox: usize, oy: usize, blink_on: bool, cursor: Option<(u16, u16)>) {
    let s = g.scale();
    let (cw, ch) = (CELL_W * s, CELL_H * s);
    let height = out.len() / width.max(1);
    let area = buf.area;
    for y in 0..area.height {
        for x in 0..area.width {
            let cell = &buf[(area.x + x, area.y + y)];
            let mut fg = rgb(cell.fg, true);
            let mut bg = rgb(cell.bg, false);
            if cell.modifier.contains(Modifier::REVERSED) {
                std::mem::swap(&mut fg, &mut bg);
            }
            let hidden = cell.modifier.intersects(Modifier::SLOW_BLINK | Modifier::RAPID_BLINK) && !blink_on;
            let c = cell.symbol().chars().next().unwrap_or(' ');
            let mask = if c == ' ' || hidden { None } else { Some(g.mask(c).to_vec()) };
            let under = cursor == Some((x, y)) && blink_on;
            let (px, py) = (ox + x as usize * cw, oy + y as usize * ch);
            for yy in 0..ch {
                let row = py + yy;
                if row >= height {
                    break;
                }
                let line = &mut out[row * width..(row + 1) * width];
                let cur = under && yy >= ch - 2 * s;
                for xx in 0..cw {
                    let col = px + xx;
                    if col >= width {
                        break;
                    }
                    let on = cur || mask.as_ref().is_some_and(|m| m[yy * cw + xx] != 0);
                    line[col] = if on { fg } else { bg };
                }
            }
        }
    }
}

/// Pixel layout for a window: (scale, rows, x offset, y offset). 80 columns always;
/// the scale is the largest whole multiple that fits 80x25, and extra height gives rows.
pub fn layout(width: usize, height: usize) -> (usize, u16, usize, usize) {
    let s = (width / (80 * CELL_W)).min(height / (25 * CELL_H)).max(1);
    let rows = (height / (CELL_H * s)).max(25).min(200);
    let ox = width.saturating_sub(80 * CELL_W * s) / 2;
    let oy = height.saturating_sub(rows * CELL_H * s) / 2;
    (s, rows as u16, ox, oy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_drawing_fills_the_cell() {
        let mut g = Glyphs::new(2);
        let (cw, ch) = (16, 32);
        // A vertical line runs from the top to the bottom row of its cell.
        let m = g.mask('│').to_vec();
        assert!((0..cw).any(|x| m[x] != 0), "top row empty");
        assert!((0..cw).any(|x| m[(ch - 1) * cw + x] != 0), "bottom row empty");
        // A horizontal line runs from the left to the right edge.
        let m = g.mask('─').to_vec();
        assert!((0..ch).any(|y| m[y * cw] != 0) && (0..ch).any(|y| m[y * cw + cw - 1] != 0));
        // Shaded and full blocks.
        assert!(g.mask('█').iter().all(|&v| v != 0));
    }

    #[test]
    fn layout_scales_by_whole_multiples() {
        assert_eq!(layout(640, 400), (1, 25, 0, 0));
        assert_eq!(layout(2560, 1600), (4, 25, 0, 0));
        let (s, rows, ox, _) = layout(1400, 1000);
        assert_eq!((s, rows, ox), (2, 31, 60));
    }
}
