//! A pixel canvas shown in half blocks: each terminal cell holds two
//! pixels, its upper and lower half, in 24-bit colour.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

pub type Rgb = [u8; 3];

pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    [(a[0] as f32 + (b[0] as f32 - a[0] as f32) * k) as u8, (a[1] as f32 + (b[1] as f32 - a[1] as f32) * k) as u8, (a[2] as f32 + (b[2] as f32 - a[2] as f32) * k) as u8]
}

pub fn shade(c: Rgb, k: f32) -> Rgb {
    [(c[0] as f32 * k).min(255.0) as u8, (c[1] as f32 * k).min(255.0) as u8, (c[2] as f32 * k).min(255.0) as u8]
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    px: Vec<Rgb>,
    /// rows from here down are hidden (the road in front covers what is
    /// behind it); sprites are drawn with this set
    pub clip_y: f32,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![[0; 3]; w * h], clip_y: f32::MAX }
    }

    pub fn set(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h && (y as f32) < self.clip_y {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        (x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h).then(|| self.px[y as usize * self.w + x as usize])
    }

    /// Lay `c` over the pixel by `k`.
    pub fn tint(&mut self, x: i32, y: i32, c: Rgb, k: f32) {
        if let Some(p) = self.get(x, y) {
            self.set(x, y, mix(p, c, k));
        }
    }

    pub fn hline(&mut self, y: i32, x0: f32, x1: f32, c: Rgb) {
        if y < 0 || y as usize >= self.h || (y as f32) >= self.clip_y {
            return;
        }
        let (a, b) = (x0.min(x1).round().max(0.0) as i32, (x0.max(x1).round() as i32).min(self.w as i32 - 1));
        for x in a..=b {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }

    pub fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb) {
        let (ya, yb) = (y0.min(y1).round() as i32, y0.max(y1).round() as i32);
        for y in ya..yb.max(ya + 1) {
            self.hline(y, x0, x1, c);
        }
    }

    /// A road band: from (x1 +- w1) at row y1 (near) up to (x2 +- w2) at y2.
    pub fn trapezoid(&mut self, x1: f32, y1: f32, w1: f32, x2: f32, y2: f32, w2: f32, c: Rgb) {
        let (top, bottom) = (y2.round() as i32, y1.round() as i32);
        for y in top..bottom.max(top + 1) {
            let k = if bottom == top { 1.0 } else { (y - top) as f32 / (bottom - top) as f32 };
            let (x, w) = (x2 + (x1 - x2) * k, w2 + (w1 - w2) * k);
            self.hline(y, x - w, x + w, c);
        }
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let (ya, yb) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
        for y in ya..=yb {
            let d = (y as f32 + 0.5 - cy) / ry;
            if d.abs() > 1.0 {
                continue;
            }
            let half = rx * (1.0 - d * d).sqrt();
            self.hline(y, cx - half + 0.5, cx + half - 0.5, c);
        }
    }

    pub fn fill(&mut self, c: Rgb) {
        self.px.fill(c);
        self.clip_y = f32::MAX;
    }

    pub fn blit(&self, buf: &mut Buffer, area: Rect) {
        for cy in 0..area.height.min((self.h / 2) as u16) {
            for cx in 0..area.width.min(self.w as u16) {
                let t = self.px[(cy as usize * 2) * self.w + cx as usize];
                let b = self.px[(cy as usize * 2 + 1) * self.w + cx as usize];
                if let Some(cell) = buf.cell_mut((area.x + cx, area.y + cy)) {
                    cell.set_symbol("▀").set_fg(Color::Rgb(t[0], t[1], t[2])).set_bg(Color::Rgb(b[0], b[1], b[2]));
                }
            }
        }
    }
}
