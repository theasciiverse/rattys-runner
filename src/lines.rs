//! The line look (the default): the road as clean thin lines on black, in
//! the spirit of ozzyocak's original Ratty Runner, its edges, lane lines
//! and ties drawn in Braille dots (2 x 4 to a cell, so lines come out
//! fine), obstacles as crisp coloured shapes, a dim field of dots behind.
//! The mouse is laid over it in half blocks (see `Dots::blit`).

use crate::canvas::{Canvas, Rgb, mix};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

pub const BG: Rgb = [15, 18, 22];
/// A half-block pixel nothing was drawn on, in the mouse layer.
pub const SEE_THROUGH: Rgb = [1, 2, 3];

pub struct Dots {
    /// in dots
    pub w: usize,
    pub h: usize,
    cw: usize,
    bits: Vec<u8>,
    col: Vec<Rgb>,
    pub clip_y: f32,
}

impl Dots {
    pub fn new(cols: usize, rows: usize) -> Dots {
        Dots { w: cols * 2, h: rows * 4, cw: cols, bits: vec![0; cols * rows], col: vec![BG; cols * rows], clip_y: f32::MAX }
    }

    pub fn clear(&mut self) {
        self.bits.fill(0);
        self.col.fill(BG);
        self.clip_y = f32::MAX;
    }

    pub fn dot(&mut self, x: i32, y: i32, c: Rgb) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h || y as f32 >= self.clip_y {
            return;
        }
        let (cx, cy, dx, dy) = (x as usize / 2, y as usize / 4, x as usize % 2, y as usize % 4);
        const BIT: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
        let i = cy * self.cw + cx;
        self.bits[i] |= BIT[dx][dy];
        self.col[i] = c;
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb) {
        self.dashed(x0, y0, x1, y1, c, 0, 0);
    }

    /// A line drawn `on` dots, skipping `off` (0, 0 for solid).
    pub fn dashed(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, on: usize, off: usize) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).ceil().max(1.0) as usize;
        if n > 4000 {
            return;
        }
        for i in 0..=n {
            if on > 0 && i % (on + off) >= on {
                continue;
            }
            let k = i as f32 / n as f32;
            self.dot((x0 + (x1 - x0) * k).round() as i32, (y0 + (y1 - y0) * k).round() as i32, c);
        }
    }

    pub fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb) {
        self.line(x0, y0, x1, y0, c);
        self.line(x1, y0, x1, y1, c);
        self.line(x1, y1, x0, y1, c);
        self.line(x0, y1, x0, y0, c);
    }

    /// Filled with every other dot, a hatch like the original's `####`.
    pub fn hatch(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb) {
        for y in y0.min(y1).round() as i32..=y0.max(y1).round() as i32 {
            for x in x0.min(x1).round() as i32..=x0.max(x1).round() as i32 {
                if (x + y) % 2 == 0 {
                    self.dot(x, y, c);
                }
            }
        }
    }

    /// Clears every dot inside the ellipse (for drawing one part in front
    /// of another).
    pub fn erase_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32) {
        const BIT: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
        for y in (cy - ry).floor() as i32..=(cy + ry).ceil() as i32 {
            for x in (cx - rx).floor() as i32..=(cx + rx).ceil() as i32 {
                let (u, v) = ((x as f32 - cx) / rx.max(0.5), (y as f32 - cy) / ry.max(0.5));
                if u * u + v * v < 0.92 && x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
                    let i = y as usize / 4 * self.cw + x as usize / 2;
                    self.bits[i] &= !BIT[x as usize % 2][y as usize % 4];
                }
            }
        }
    }

    /// An outlined ellipse with everything behind it cleared.
    pub fn solid_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb) {
        self.erase_ellipse(cx, cy, rx, ry);
        self.ellipse(cx, cy, rx, ry, c, false);
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb, dashed: bool) {
        let n = ((rx + ry) * 3.0).clamp(8.0, 400.0) as usize;
        for i in 0..n {
            if dashed && (i / 2) % 2 == 1 {
                continue;
            }
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            self.dot((cx + a.cos() * rx).round() as i32, (cy + a.sin() * ry).round() as i32, c);
        }
    }

    /// Into `area`; where the mouse layer `over` has something, its half
    /// blocks win.
    pub fn blit(&self, buf: &mut Buffer, area: Rect, over: &Canvas) {
        let bg = Color::Rgb(BG[0], BG[1], BG[2]);
        for cy in 0..area.height.min((self.h / 4) as u16) {
            for cx in 0..area.width.min(self.cw as u16) {
                let Some(cell) = buf.cell_mut((area.x + cx, area.y + cy)) else { continue };
                let (t, b) = (over.get(cx as i32, cy as i32 * 2), over.get(cx as i32, cy as i32 * 2 + 1));
                if let (Some(t), Some(b)) = (t, b)
                    && (t != SEE_THROUGH || b != SEE_THROUGH)
                {
                    let pick = |p: Rgb| if p == SEE_THROUGH { bg } else { Color::Rgb(p[0], p[1], p[2]) };
                    cell.set_symbol("▀").set_fg(pick(t)).set_bg(pick(b));
                    continue;
                }
                let i = cy as usize * self.cw + cx as usize;
                let bits = self.bits[i];
                if bits == 0 {
                    cell.set_symbol(" ").set_bg(bg);
                } else {
                    let ch = char::from_u32(0x2800 + bits as u32).unwrap_or(' ');
                    let c = self.col[i];
                    cell.set_char(ch).set_fg(Color::Rgb(c[0], c[1], c[2])).set_bg(bg);
                }
            }
        }
    }
}

/// A colour faded toward the background with distance (0 near, 1 gone).
pub fn fade(c: Rgb, k: f32) -> Rgb {
    mix(c, BG, k)
}
