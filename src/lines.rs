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

    /// The dots as an image, a pixel per dot (for looking at a drawing).
    #[cfg(test)]
    pub fn ppm(&self) -> Vec<u8> {
        const BIT: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
        let mut out = format!("P6 {} {} 255\n", self.w, self.h).into_bytes();
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y / 4 * self.cw + x / 2;
                let on = self.bits[i] & BIT[x % 2][y % 4] != 0;
                out.extend_from_slice(&if on { self.col[i] } else { BG });
            }
        }
        out
    }

    /// Clears one dot.
    pub fn undot(&mut self, x: i32, y: i32) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return;
        }
        const BIT: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
        let i = y as usize / 4 * self.cw + x as usize / 2;
        self.bits[i] &= !BIT[x as usize % 2][y as usize % 4];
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

/// A figure built up from filled shapes in dot space, drawn as one
/// silhouette: its outer edge as a single line, the inside a faint dot
/// texture that hides whatever is behind it.
pub struct Mask {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    m: Vec<bool>,
}

impl Mask {
    pub fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Mask {
        let (x0, y0) = (x0.floor() as i32 - 1, y0.floor() as i32 - 1);
        let (w, h) = ((x1.ceil() as i32 + 2 - x0).max(1), (y1.ceil() as i32 + 2 - y0).max(1));
        Mask { x0, y0, w, h, m: vec![false; (w * h) as usize] }
    }

    fn at(&self, x: i32, y: i32) -> bool {
        let (u, v) = (x - self.x0, y - self.y0);
        u >= 0 && v >= 0 && u < self.w && v < self.h && self.m[(v * self.w + u) as usize]
    }

    fn set(&mut self, x: i32, y: i32) {
        let (u, v) = (x - self.x0, y - self.y0);
        if u >= 0 && v >= 0 && u < self.w && v < self.h {
            self.m[(v * self.w + u) as usize] = true;
        }
    }

    /// A filled ellipse, turned by `tilt` radians.
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, tilt: f32) {
        let (s, c) = tilt.sin_cos();
        let r = rx.max(ry);
        for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
            for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let (u, v) = ((dx * c + dy * s) / rx.max(0.5), (-dx * s + dy * c) / ry.max(0.5));
                if u * u + v * v <= 1.0 {
                    self.set(x, y);
                }
            }
        }
    }

    /// A thick stroke through `pts`, `width` dots across, thinning to 1.
    pub fn stroke(&mut self, pts: &[(f32, f32)], width: f32) {
        for (i, w) in pts.windows(2).enumerate() {
            let k = 1.0 - i as f32 / pts.len() as f32;
            let r = (width * k / 2.0).max(0.5);
            let n = ((w[1].0 - w[0].0).abs().max((w[1].1 - w[0].1).abs()).ceil() as i32).max(1);
            for j in 0..=n {
                let t = j as f32 / n as f32;
                let (x, y) = (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
                self.ellipse(x, y, r, r, 0.0);
            }
        }
    }

    /// Onto the half-block canvas: the figure filled with `fill`, its outer
    /// edge in `edge`, and a lighter `sheen` just inside the top and left
    /// edges, where the light catches it.
    pub fn paint(&self, c: &mut Canvas, edge: Rgb, fill: Rgb, sheen: Rgb) {
        for v in 0..self.h {
            for u in 0..self.w {
                if !self.m[(v * self.w + u) as usize] {
                    continue;
                }
                let (x, y) = (self.x0 + u, self.y0 + v);
                let outside = !self.at(x - 1, y) || !self.at(x + 1, y) || !self.at(x, y - 1) || !self.at(x, y + 1);
                let lit = !self.at(x - 1, y - 2) || !self.at(x, y - 2);
                c.set(x, y, if outside { edge } else if lit { sheen } else { fill });
            }
        }
    }

    /// Onto `d`: everything under the figure cleared, its edge in `edge`,
    /// a faint texture inside in `fill`.
    pub fn draw(&self, d: &mut Dots, edge: Rgb, fill: Rgb) {
        for v in 0..self.h {
            for u in 0..self.w {
                if !self.m[(v * self.w + u) as usize] {
                    continue;
                }
                let (x, y) = (self.x0 + u, self.y0 + v);
                d.undot(x, y);
                let outside = !self.at(x - 1, y) || !self.at(x + 1, y) || !self.at(x, y - 1) || !self.at(x, y + 1);
                if outside {
                    d.dot(x, y, edge);
                } else if (x + 3 * y) % 7 == 0 {
                    d.dot(x, y, fill);
                }
            }
        }
    }
}
