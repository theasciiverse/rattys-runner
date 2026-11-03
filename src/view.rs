//! Drawing the run: the sky and far hills, the road segment by segment
//! from near to far (each one hides what lies behind it below its top
//! edge), the roadside and the obstacles from far to near, and the mouse.
//!
//! The road follows the classic arcade method (as in Jake Gordon's
//! write-ups of it): every segment carries a little curve, and summing
//! them while stepping away from the camera bends the road; heights lift
//! and drop it.

use crate::canvas::{Canvas, Rgb, mix, shade};
use crate::lines::{Dots, Mask, SEE_THROUGH, fade};
use crate::game::{Game, Motion, Phase};
use crate::track::{ItemKind, LANES, ROAD_W, SEG_LEN, STRETCHES, Scenery, Stretch};

const CAM_HEIGHT: f32 = 1000.0;
/// 1 / tan(half the field of view, 50 degrees)
const CAM_DEPTH: f32 = 0.84;
const DRAW: usize = 160;

#[derive(Clone, Copy, Default)]
struct Proj {
    x: f32,
    y: f32,
    /// pixels per world unit at this distance
    s: f32,
    clip: f32,
    seen: bool,
}

fn hash(a: i32, b: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9e37_79b9) ^ (b as u32).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 12)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// clean lines on black, as the original (the default)
    Lines,
    /// filled colour: sky, grass, scenery
    Painted,
}

pub struct View {
    pub look: Look,
    /// the far hills' sideways drift, from the curves run so far
    sky_offset: f32,
    /// the camera's sideways place, following the mouse a little behind
    cam_x: f32,
}

impl View {
    pub fn new() -> View {
        View { look: Look::Lines, sky_offset: 0.0, cam_x: 0.0 }
    }

    pub fn draw(&mut self, c: &mut Canvas, g: &Game, dt: f32) {
        let (w, h) = (c.w as f32, c.h as f32);
        let p = h / 2.0;
        let horizon = h * 0.36;
        let player_z = CAM_HEIGHT * CAM_DEPTH;
        let n = g.track.segs.len();
        let cam_z = (g.travelled - player_z).rem_euclid(g.track.len());
        let base = g.track.seg_at(cam_z);
        let base_pct = (cam_z % SEG_LEN) / SEG_LEN;
        let pseg = &g.track.segs[g.track.seg_at(cam_z + player_z)];
        let ppct = ((cam_z + player_z) % SEG_LEN) / SEG_LEN;
        let player_y = pseg.y1 + (pseg.y2 - pseg.y1) * ppct;
        let st = &STRETCHES[pseg.stretch];
        if g.phase == crate::game::Phase::Running {
            self.sky_offset += pseg.curve * dt * g.speed / 40000.0;
        }
        let want = g.x * LANES[2] * ROAD_W * 0.7;
        self.cam_x += (want - self.cam_x) * (dt * 6.0).min(1.0);

        // the sky, the far hills, and at night the stars
        for y in 0..horizon.ceil() as i32 + 2 {
            let k = y as f32 / horizon;
            c.hline(y, 0.0, w, mix(st.sky.0, st.sky.1, k));
        }
        let night = pseg.stretch >= 2;
        if night {
            for i in 0..(w as i32 * horizon as i32 / 60) {
                let hsh = hash(i, 7);
                let (x, y) = ((hsh % w as u32) as f32 - self.sky_offset * 30.0, (hsh / 7 % horizon.max(1.0) as u32) as f32);
                c.set(x.rem_euclid(w) as i32, y as i32, [200, 210, 230]);
            }
            c.ellipse((w * 0.78 - self.sky_offset * 20.0).rem_euclid(w), horizon * 0.3, h * 0.06, h * 0.06, [235, 235, 210]);
        }
        for x in 0..w as i32 {
            let u = x as f32 / w * 6.0 + self.sky_offset;
            let hh = (u.sin() * 0.5 + (u * 2.3 + 1.0).sin() * 0.3 + (u * 0.7).sin() * 0.4 + 1.2) * h * 0.06;
            for y in (horizon - hh) as i32..horizon as i32 + 1 {
                c.set(x, y, st.hills);
            }
        }
        // ground below the horizon until the road covers it
        for y in horizon as i32..h as i32 {
            c.hline(y, 0.0, w, st.ground.0);
        }

        // the road, near to far
        let mut proj = vec![Proj::default(); DRAW];
        let mut maxy = h;
        let (mut x, mut dx) = (0.0f32, -(g.track.segs[base].curve * base_pct));
        for i in 0..DRAW {
            let si = (base + i) % n;
            let seg = &g.track.segs[si];
            let s_st = &STRETCHES[seg.stretch];
            let z1 = (i as f32 - base_pct) * SEG_LEN;
            let z2 = z1 + SEG_LEN;
            let project = |z: f32, y: f32, xoff: f32| -> (f32, f32, f32) {
                let s = CAM_DEPTH / z.max(1.0);
                (w / 2.0 + s * (xoff - self.cam_x) * p, horizon - s * (y - player_y - CAM_HEIGHT) * p, s)
            };
            let (x1, y1, s1) = project(z1, seg.y1, x);
            let (x2, y2, s2) = project(z2, seg.y2, x + dx);
            x += dx;
            dx += seg.curve;
            proj[i] = Proj { x: x1, y: y1, s: s1, clip: maxy, seen: false };
            if z1 <= CAM_DEPTH * 10.0 || y2 >= y1 || y2 >= maxy {
                continue;
            }
            proj[i].seen = true;
            let fog = ((i as f32 / (DRAW as f32 * s_st.sight)).powf(1.6)).min(1.0);
            let alt = (si / 3) % 2 == 0;
            let f = |col: Rgb| mix(col, s_st.fog, fog);
            let (g1, rd, rb) = if alt { (s_st.ground.0, s_st.road.0, s_st.rumble.0) } else { (s_st.ground.1, s_st.road.1, s_st.rumble.1) };
            let (rw1, rw2) = (ROAD_W * s1 * p, ROAD_W * s2 * p);
            c.clip_y = maxy;
            c.rect(0.0, y2, w, y1, f(g1));
            c.trapezoid(x1, y1, rw1 * 1.12, x2, y2, rw2 * 1.12, f(rb));
            c.trapezoid(x1, y1, rw1, x2, y2, rw2, f(rd));
            if alt {
                for b in [-1.0 / 3.0, 1.0 / 3.0] {
                    c.trapezoid(x1 + rw1 * b, y1, rw1 * 0.02 + 0.3, x2 + rw2 * b, y2, rw2 * 0.02 + 0.3, f(s_st.lane));
                }
            }
            maxy = y2;
        }

        // roadside things and obstacles, far to near
        for i in (1..DRAW).rev() {
            let pr = proj[i];
            if !pr.seen && pr.y > h {
                continue;
            }
            let si = (base + i) % n;
            let seg = &g.track.segs[si];
            let s_st = &STRETCHES[seg.stretch];
            let fog = ((i as f32 / (DRAW as f32 * s_st.sight)).powf(1.6)).min(1.0);
            c.clip_y = pr.clip;
            let unit = pr.s * p;
            for &(kind, off) in &seg.scenery {
                scenery(c, kind, pr.x + off * ROAD_W * unit, pr.y, unit, s_st, fog, si as i32);
            }
            for it in &seg.items {
                if it.done && it.kind == ItemKind::Cheese {
                    continue;
                }
                item(c, it.kind, pr.x + LANES[it.lane] * ROAD_W * unit, pr.y, unit, s_st, fog, g.time + si as f32);
            }
        }
        c.clip_y = f32::MAX;

        // the mouse
        let pz = player_z;
        let s = CAM_DEPTH / pz;
        let mx = w / 2.0 + s * (g.x * LANES[2] * ROAD_W - self.cam_x) * p;
        let my = horizon + s * CAM_HEIGHT * p;
        let size = (h * 0.2).max(10.0);
        let blink = g.hurt > 0.0 && ((g.time * 12.0) as i32) % 2 == 0;
        let (body, rim) = if night { ([20, 20, 24], [206, 210, 236]) } else { ([20, 20, 24], [214, 216, 226]) };
        if g.phase != Phase::Title && !blink {
            mouse(c, mx, my, size, g.time * g.speed / 900.0, g.motion, g.height(), body, rim);
        }
        if g.phase == Phase::Title {
            mouse(c, w / 2.0, my, size, g.time * 3.0, Motion::Run, 0.0, body, rim);
        }
    }

    /// The line look: the road's edges, lane lines and ties as thin lines
    /// on black, obstacles as clean coloured shapes, the mouse as a dark
    /// silhouette with a lit rim laid over it in half blocks (`over`, the
    /// same size in cells as `d`).
    pub fn draw_lines(&mut self, d: &mut Dots, over: &mut Canvas, g: &Game, dt: f32) {
        d.clear();
        over.fill(SEE_THROUGH);
        let (w, h) = (d.w as f32, d.h as f32);
        let p = h / 2.0;
        let horizon = h * 0.36;
        let player_z = CAM_HEIGHT * CAM_DEPTH;
        let n = g.track.segs.len();
        let cam_z = (g.travelled - player_z).rem_euclid(g.track.len());
        let base = g.track.seg_at(cam_z);
        let base_pct = (cam_z % SEG_LEN) / SEG_LEN;
        let pseg = &g.track.segs[g.track.seg_at(cam_z + player_z)];
        let ppct = ((cam_z + player_z) % SEG_LEN) / SEG_LEN;
        let player_y = pseg.y1 + (pseg.y2 - pseg.y1) * ppct;
        if g.phase == Phase::Running {
            self.sky_offset += pseg.curve * dt * g.speed / 40000.0;
        }
        let want = g.x * LANES[2] * ROAD_W * 0.7;
        self.cam_x += (want - self.cam_x) * (dt * 6.0).min(1.0);

        // a still field of dim dots, drifting a little on the bends
        for i in 0..(d.w * d.h / 140) as i32 {
            let hsh = hash(i, 11);
            let x = ((hsh % d.w as u32) as f32 - self.sky_offset * 40.0).rem_euclid(w);
            let y = (hsh / 13 % d.h as u32) as i32;
            let k = if hsh % 7 == 0 { 92 } else { 58 };
            d.dot(x as i32, y, [k, k + 4, k + 12]);
        }

        let tint = |stretch: usize| -> Rgb {
            match stretch {
                0 => [196, 226, 186],
                1 => [238, 218, 186],
                2 => [186, 198, 240],
                _ => [158, 222, 226],
            }
        };
        let mut proj = vec![Proj::default(); DRAW];
        let mut maxy = h;
        let (mut x, mut dx) = (0.0f32, -(g.track.segs[base].curve * base_pct));
        for i in 0..DRAW {
            let si = (base + i) % n;
            let seg = &g.track.segs[si];
            let z1 = (i as f32 - base_pct) * SEG_LEN;
            let z2 = z1 + SEG_LEN;
            let project = |z: f32, y: f32, xoff: f32| -> (f32, f32, f32) {
                let s = CAM_DEPTH / z.max(1.0);
                (w / 2.0 + s * (xoff - self.cam_x) * p, horizon - s * (y - player_y - CAM_HEIGHT) * p, s)
            };
            let (x1, y1, s1) = project(z1, seg.y1, x);
            let (x2, y2, s2) = project(z2, seg.y2, x + dx);
            x += dx;
            dx += seg.curve;
            proj[i] = Proj { x: x1, y: y1, s: s1, clip: maxy, seen: false };
            if z1 <= CAM_DEPTH * 10.0 || y2 >= y1 || y2 >= maxy {
                continue;
            }
            proj[i].seen = true;
            let fog = (i as f32 / (DRAW as f32 * STRETCHES[seg.stretch].sight)).powf(1.3).min(1.0);
            let edge = fade(tint(seg.stretch), fog * 0.9);
            let dim = fade(mix(tint(seg.stretch), [90, 96, 110], 0.55), fog * 0.9);
            let (rw1, rw2) = (ROAD_W * s1 * p, ROAD_W * s2 * p);
            d.clip_y = maxy;
            d.line(x1 - rw1, y1, x2 - rw2, y2, edge);
            d.line(x1 + rw1, y1, x2 + rw2, y2, edge);
            if si % 2 == 0 {
                for b in [-1.0 / 3.0, 1.0 / 3.0] {
                    d.line(x1 + rw1 * b, y1, x2 + rw2 * b, y2, dim);
                }
            }
            if si % 5 == 0 {
                d.dashed(x1 - rw1, y1, x1 + rw1, y1, dim, 2, 3);
            }
            maxy = y2;
        }

        for i in (1..DRAW).rev() {
            let pr = proj[i];
            if !pr.seen && pr.y > h {
                continue;
            }
            let si = (base + i) % n;
            let seg = &g.track.segs[si];
            let fog = (i as f32 / (DRAW as f32 * STRETCHES[seg.stretch].sight)).powf(1.3).min(1.0) * 0.85;
            d.clip_y = pr.clip;
            let unit = pr.s * p;
            for &(kind, off) in &seg.scenery {
                line_scenery(d, kind, pr.x + off * ROAD_W * unit, pr.y, unit, fog);
            }
            for it in &seg.items {
                if it.done && it.kind == ItemKind::Cheese {
                    continue;
                }
                line_item(d, it.kind, pr.x + LANES[it.lane] * ROAD_W * unit, pr.y, unit, fog, g.time + si as f32);
            }
        }
        d.clip_y = f32::MAX;

        // the mouse, as line art in the same dots
        let s = CAM_DEPTH / player_z;
        let mx = w / 2.0 + s * (g.x * LANES[2] * ROAD_W - self.cam_x) * p;
        let my = horizon + s * CAM_HEIGHT * p;
        let size = (h * 0.27).max(20.0);
        let blink = g.hurt > 0.0 && ((g.time * 12.0) as i32) % 2 == 0;
        let _ = over;
        if g.phase != Phase::Title && !blink {
            line_mouse(d, mx, my, size, g.time * g.speed / 900.0, g.motion, g.height());
        }
        if g.phase == Phase::Title {
            line_mouse(d, w / 2.0, my, size, g.time * 3.0, Motion::Run, 0.0);
        }
    }
}

/// The Xfce mouse in the line look: from behind and a little to its right,
/// one silhouette (body, head, two big ears, feet and a long tail built up
/// as a single shape and drawn by its outer edge, a faint texture inside),
/// then the few details that make it the Xfce mouse: the inner curve of
/// each ear, and the white eye with its worried brow at the side of the
/// head.
fn line_mouse(d: &mut Dots, cx: f32, by: f32, size: f32, phase: f32, motion: Motion, lift: f32) {
    let edge: Rgb = [222, 224, 236];
    let fill: Rgb = [74, 76, 92];
    let (squash, stretch) = match motion {
        Motion::Slide(_) => (0.6, 1.18),
        Motion::Jump(_) => (1.1, 0.94),
        Motion::Run => (1.0, 1.0),
    };
    let bob = if matches!(motion, Motion::Run) { (phase * 2.0).sin().abs() * size * 0.05 } else { 0.0 };
    let y0 = by - lift * size * 0.7 - bob;
    let s = size;
    // the shadow on the road
    d.ellipse(cx, by, s * 0.46 * (1.0 - lift * 0.4), s * 0.06, [70, 74, 84], true);

    let mut m = Mask::new(cx - s * 1.5, y0 - s * 1.6, cx + s * 0.8, y0 + s * 0.1);
    // the tail, out to the left and curling up, swishing
    let tail: Vec<(f32, f32)> = (0..=16)
        .map(|i| {
            let t = i as f32 / 16.0;
            let x = cx - s * 0.25 - t * s * 1.05;
            let y = y0 - s * 0.12 - t * t * s * 0.75 * squash + (t * 6.0 + phase * 3.0).sin() * s * 0.07 * t;
            (x, y)
        })
        .collect();
    m.stroke(&tail, (s * 0.09).max(2.0));
    // feet, stepping
    let step = (phase * 2.0).sin();
    if !matches!(motion, Motion::Slide(_)) {
        m.ellipse(cx - s * 0.22, y0 - s * 0.05 - step.max(0.0) * s * 0.09, s * 0.12, s * 0.07, 0.0);
        m.ellipse(cx + s * 0.22, y0 - s * 0.05 - (-step).max(0.0) * s * 0.09, s * 0.12, s * 0.07, 0.0);
    }
    // the body, pear-shaped: broad haunches, narrower shoulders
    let body_y = y0 - s * 0.36 * squash;
    m.ellipse(cx, body_y, s * 0.46 * stretch, s * 0.36 * squash, 0.0);
    m.ellipse(cx + s * 0.04, body_y - s * 0.24 * squash, s * 0.34 * stretch, s * 0.28 * squash, 0.0);
    // the head and the two big ears, tipped outward
    let (hx, hy) = (cx + s * 0.07, y0 - s * 0.84 * squash);
    let ear_drop = if matches!(motion, Motion::Slide(_)) { s * 0.16 } else { 0.0 };
    let ears = [(hx - s * 0.22, hy - s * 0.3 + ear_drop, -0.35), (hx + s * 0.24, hy - s * 0.29 + ear_drop, 0.3)];
    for &(ex, ey, tilt) in &ears {
        m.ellipse(ex, ey, s * 0.13, s * 0.2, tilt);
    }
    m.ellipse(hx, hy, s * 0.29, s * 0.24 * squash.max(0.85), 0.0);
    m.draw(d, edge, fill);

    // the inner curve of each ear
    for &(ex, ey, tilt) in &ears {
        let (sn, cs) = (tilt as f32).sin_cos();
        for k in 0..12 {
            let a = std::f32::consts::PI * (0.6 + k as f32 / 12.0 * 0.8);
            let (u, v) = (a.cos() * s * 0.07, -a.sin() * s * 0.12);
            d.dot((ex + u * cs - v * sn).round() as i32, (ey + u * sn + v * cs + s * 0.03).round() as i32, [150, 152, 170]);
        }
    }
    // the eye, round and white, peeking round the right of the head, and
    // the worried brow above it
    let (ex, ey) = (hx + s * 0.2, hy - s * 0.01);
    let (erx, ery) = ((s * 0.06).max(1.5), (s * 0.08).max(2.0));
    for y in (ey - ery).floor() as i32..=(ey + ery).ceil() as i32 {
        for x in (ex - erx).floor() as i32..=(ex + erx).ceil() as i32 {
            let (u, v) = ((x as f32 - ex) / erx, (y as f32 - ey) / ery);
            if u * u + v * v <= 1.0 {
                d.dot(x, y, [252, 252, 252]);
            }
        }
    }
    d.undot((ex + erx * 0.4).round() as i32, ey.round() as i32);
    d.line(ex - s * 0.09, ey - s * 0.11, ex + s * 0.05, ey - s * 0.16, edge);
}

/// Obstacles in the line look: crisp shapes in a few strong colours, like
/// the original's red blocks, magenta gates and yellow coins.
fn line_item(d: &mut Dots, kind: ItemKind, x: f32, by: f32, unit: f32, fog: f32, t: f32) {
    let lane_w = ROAD_W * 0.55 * unit;
    match kind {
        ItemKind::Cheese => {
            let bob = (t * 4.0).sin() * unit * 40.0;
            let (r, cy) = ((lane_w * 0.22).max(1.0), by - unit * 260.0 + bob);
            let c = fade([250, 210, 60], fog);
            // a wedge of cheese, outlined
            d.line(x - r, cy + r * 0.6, x + r, cy + r * 0.6, c);
            d.line(x - r, cy + r * 0.6, x + r * 0.6, cy - r * 0.6, c);
            d.line(x + r * 0.6, cy - r * 0.6, x + r, cy + r * 0.6, c);
            d.dot(x as i32, (cy + r * 0.2) as i32, c);
        }
        ItemKind::Low => {
            let c = fade([232, 70, 70], fog);
            let hh = lane_w * 0.42;
            d.hatch(x - lane_w * 0.85, by - hh, x + lane_w * 0.85, by, c);
            d.rect(x - lane_w * 0.85, by - hh, x + lane_w * 0.85, by, c);
        }
        ItemKind::High => {
            let c = fade([214, 92, 230], fog);
            let (top, bar) = (by - lane_w * 1.25, lane_w * 0.22);
            d.line(x - lane_w * 0.9, top, x - lane_w * 0.9, by, c);
            d.line(x + lane_w * 0.9, top, x + lane_w * 0.9, by, c);
            d.line(x - lane_w * 0.98, top, x + lane_w * 0.98, top, c);
            d.line(x - lane_w * 0.98, top + bar, x + lane_w * 0.98, top + bar, c);
        }
        ItemKind::Gap => {
            let c = fade([90, 170, 250], fog);
            d.ellipse(x, by - lane_w * 0.08, lane_w * 0.95, lane_w * 0.22 + 0.5, c, true);
            d.ellipse(x, by - lane_w * 0.08, lane_w * 0.6, lane_w * 0.12 + 0.3, c, true);
        }
    }
}

/// The roadside in the line look: quiet marks, so the road keeps the eye.
fn line_scenery(d: &mut Dots, kind: Scenery, x: f32, by: f32, u: f32, fog: f32) {
    let f = |c: Rgb| fade(c, (fog + 0.5).min(1.0));
    match kind {
        Scenery::Tree => {
            d.line(x, by, x, by - u * 600.0, f([150, 120, 90]));
            d.ellipse(x, by - u * 950.0, u * 380.0, u * 420.0, f([120, 200, 130]), false);
        }
        Scenery::Flower | Scenery::Mushroom => d.dot(x as i32, (by - u * 150.0) as i32, f([230, 120, 140])),
        Scenery::Jar | Scenery::Cup => d.rect(x - u * 230.0, by - u * 800.0, x + u * 230.0, by, f([230, 190, 140])),
        Scenery::Lamp => {
            d.line(x, by, x, by - u * 1300.0, f([120, 120, 140]));
            d.ellipse(x, by - u * 1300.0, u * 90.0 + 0.5, u * 90.0 + 0.5, fade([255, 210, 120], fog), false);
        }
        Scenery::House => {
            d.rect(x - u * 600.0, by - u * 700.0, x + u * 600.0, by, f([150, 150, 190]));
            d.line(x - u * 650.0, by - u * 700.0, x, by - u * 1100.0, f([150, 150, 190]));
            d.line(x, by - u * 1100.0, x + u * 650.0, by - u * 700.0, f([150, 150, 190]));
        }
        Scenery::Pillar => {
            d.line(x - u * 150.0, by, x - u * 150.0, by - u * 1300.0, f([130, 190, 200]));
            d.line(x + u * 150.0, by, x + u * 150.0, by - u * 1300.0, f([130, 190, 200]));
            d.line(x - u * 220.0, by - u * 1300.0, x + u * 220.0, by - u * 1300.0, f([130, 190, 200]));
        }
    }
}

fn item(c: &mut Canvas, kind: ItemKind, x: f32, by: f32, unit: f32, st: &Stretch, fog: f32, t: f32) {
    let lane_w = ROAD_W * 0.55 * unit;
    let f = |col: Rgb| mix(col, st.fog, fog);
    let palette = |which: &str| -> (Rgb, Rgb) {
        match which {
            "log" => ([120, 80, 44], [168, 120, 70]),
            "branch" => ([96, 64, 36], [70, 130, 60]),
            "puddle" => ([70, 120, 190], [150, 190, 230]),
            "mousetrap" => ([200, 160, 100], [200, 200, 210]),
            "rolling pin" => ([210, 170, 120], [150, 110, 70]),
            "sink" => ([150, 160, 170], [60, 66, 72]),
            "crate" => ([150, 110, 60], [100, 70, 40]),
            "barrier" => ([230, 60, 50], [240, 240, 240]),
            "pothole" => ([16, 16, 20], [40, 40, 46]),
            "pipe" => ([120, 140, 130], [80, 96, 90]),
            "overhead pipe" => ([140, 160, 150], [90, 110, 104]),
            _ => ([40, 70, 80], [90, 150, 160]),
        }
    };
    match kind {
        ItemKind::Cheese => {
            let bob = (t * 4.0).sin() * unit * 40.0;
            let (cw, ch) = (lane_w * 0.32, lane_w * 0.26);
            let top = by - unit * 260.0 + bob;
            for row in 0..ch.ceil() as i32 {
                let k = row as f32 / ch.max(1.0);
                c.hline((top + row as f32) as i32, x - cw * (0.2 + 0.8 * k), x + cw * 0.6, f([250, 200, 40]));
            }
            c.rect(x + cw * 0.3, top + ch * 0.3, x + cw * 0.6, top + ch, f([220, 160, 20]));
            if ch > 4.0 {
                c.ellipse(x - cw * 0.1, top + ch * 0.6, ch * 0.12, ch * 0.12, f([200, 150, 20]));
            }
        }
        ItemKind::Low => {
            let (a, b) = palette(st.low);
            let hh = lane_w * 0.42;
            c.rect(x - lane_w * 0.85, by - hh, x + lane_w * 0.85, by, f(a));
            c.rect(x - lane_w * 0.85, by - hh, x + lane_w * 0.85, by - hh * 0.7, f(b));
            if st.low == "mousetrap" {
                c.rect(x - lane_w * 0.7, by - hh * 1.6, x + lane_w * 0.7, by - hh * 1.4, f([210, 210, 220]));
            }
        }
        ItemKind::High => {
            let (a, b) = palette(st.high);
            let (top, bar) = (by - lane_w * 1.25, lane_w * 0.28);
            let post = lane_w * 0.08 + 0.4;
            c.rect(x - lane_w * 0.9 - post, top, x - lane_w * 0.9 + post, by, f(b));
            c.rect(x + lane_w * 0.9 - post, top, x + lane_w * 0.9 + post, by, f(b));
            c.rect(x - lane_w * 0.95, top, x + lane_w * 0.95, top + bar, f(a));
            if st.high == "barrier" {
                let stripes = (lane_w / 3.0).max(1.0) as i32;
                for i in 0..stripes {
                    let sx = x - lane_w * 0.95 + i as f32 * lane_w * 1.9 / stripes as f32;
                    if i % 2 == 0 {
                        c.rect(sx, top, sx + lane_w * 1.9 / stripes as f32, top + bar, f(b));
                    }
                }
            }
        }
        ItemKind::Gap => {
            let (a, b) = palette(st.gap);
            c.ellipse(x, by - lane_w * 0.08, lane_w * 0.95, lane_w * 0.22 + 0.5, f(a));
            c.ellipse(x - lane_w * 0.2, by - lane_w * 0.1, lane_w * 0.4, lane_w * 0.07 + 0.3, f(b));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn scenery(c: &mut Canvas, kind: Scenery, x: f32, by: f32, unit: f32, st: &Stretch, fog: f32, seed: i32) {
    let f = |col: Rgb| mix(col, st.fog, fog);
    let u = unit;
    match kind {
        Scenery::Tree => {
            c.rect(x - u * 70.0, by - u * 700.0, x + u * 70.0, by, f([110, 74, 40]));
            let green = if st.name == "The Night Lane" { [24, 60, 40] } else { [52, 130, 60] };
            c.ellipse(x, by - u * 1000.0, u * 420.0, u * 480.0, f(green));
            c.ellipse(x - u * 120.0, by - u * 1150.0, u * 200.0, u * 200.0, f(shade(green, 1.25)));
        }
        Scenery::Flower => {
            c.rect(x - u * 10.0, by - u * 160.0, x + u * 10.0, by, f([60, 130, 50]));
            let col = [[230, 80, 120], [250, 220, 60], [240, 240, 255]][(hash(seed, 3) % 3) as usize];
            c.ellipse(x, by - u * 180.0, u * 60.0, u * 50.0, f(col));
        }
        Scenery::Mushroom => {
            c.rect(x - u * 50.0, by - u * 200.0, x + u * 50.0, by, f([235, 225, 205]));
            c.ellipse(x, by - u * 220.0, u * 160.0, u * 90.0, f([210, 50, 50]));
            c.ellipse(x - u * 50.0, by - u * 250.0, u * 25.0, u * 20.0, f([245, 240, 230]));
        }
        Scenery::Jar => {
            c.rect(x - u * 260.0, by - u * 900.0, x + u * 260.0, by, f([200, 220, 225]));
            c.rect(x - u * 230.0, by - u * 700.0, x + u * 230.0, by - u * 60.0, f([214, 120, 60]));
            c.rect(x - u * 280.0, by - u * 1000.0, x + u * 280.0, by - u * 900.0, f([180, 60, 50]));
        }
        Scenery::Cup => {
            c.rect(x - u * 220.0, by - u * 520.0, x + u * 220.0, by, f([90, 150, 200]));
            c.ellipse(x + u * 280.0, by - u * 280.0, u * 90.0, u * 130.0, f([90, 150, 200]));
            c.ellipse(x + u * 280.0, by - u * 280.0, u * 40.0, u * 70.0, f(st.ground.0));
        }
        Scenery::Lamp => {
            c.rect(x - u * 30.0, by - u * 1300.0, x + u * 30.0, by, f([60, 60, 70]));
            // the glow around the light, laid over what is there
            let (gx, gy, r) = (x, by - u * 1300.0, u * 400.0);
            for yy in (gy - r) as i32..(gy + r) as i32 {
                for xx in (gx - r) as i32..(gx + r) as i32 {
                    let d = ((xx as f32 - gx).powi(2) + (yy as f32 - gy).powi(2)).sqrt() / r.max(1.0);
                    if d < 1.0 {
                        c.tint(xx, yy, [255, 210, 120], (1.0 - d) * 0.6 * (1.0 - fog));
                    }
                }
            }
            c.ellipse(x, by - u * 1300.0, u * 70.0, u * 70.0, f([255, 230, 160]));
        }
        Scenery::House => {
            c.rect(x - u * 600.0, by - u * 700.0, x + u * 600.0, by, f([60, 54, 70]));
            for row in 0..(u * 400.0) as i32 {
                let k = row as f32 / (u * 400.0).max(1.0);
                c.hline((by - u * 1100.0) as i32 + row, x - u * 650.0 * k, x + u * 650.0 * k, f([90, 40, 40]));
            }
            if hash(seed, 9) % 2 == 0 {
                c.rect(x - u * 200.0, by - u * 500.0, x + u * 50.0, by - u * 300.0, f([250, 210, 110]));
            }
        }
        Scenery::Pillar => {
            c.rect(x - u * 160.0, by - u * 2200.0, x + u * 160.0, by, f([70, 84, 90]));
            c.rect(x - u * 200.0, by - u * 2200.0, x + u * 200.0, by - u * 2050.0, f([90, 106, 112]));
            c.ellipse(x, by - u * 1700.0, u * 50.0, u * 50.0, f([140, 230, 240]));
        }
    }
}

/// The Xfce mouse from behind, a little to its right, as in the logo: a
/// black silhouette drawn with light lines. The same shapes as the line
/// look's mouse (`line_mouse`): pear-shaped body, long swishing tail, round
/// head with two big ears tipped outward, each part outlined so head, ears
/// and body read apart even a dozen pixels tall; grey inner ears, the white
/// eye peeking round the right of the head, and the worried brow.
#[allow(clippy::too_many_arguments)]
fn mouse(c: &mut Canvas, cx: f32, by: f32, size: f32, phase: f32, motion: Motion, lift: f32, black: Rgb, rim: Rgb) {
    let (squash, stretch) = match motion {
        Motion::Slide(_) => (0.6, 1.18),
        Motion::Jump(_) => (1.1, 0.94),
        Motion::Run => (1.0, 1.0),
    };
    let bob = if matches!(motion, Motion::Run) { (phase * 2.0).sin().abs() * size * 0.05 } else { 0.0 };
    let y0 = by - lift * size * 1.3 - bob;
    let s = size;
    let sheen = mix(black, rim, 0.18);
    // the light lines: softer the smaller it is drawn, so they shape the
    // mouse without swallowing it
    let rim = mix(black, rim, if size < 13.0 { 0.5 } else { 0.72 });
    // the shadow stays on the road
    c.ellipse(cx, by, s * 0.5 * (1.0 - lift * 0.4), s * 0.1, [8, 9, 11]);

    // the body: tail, feet and the pear of the body, one silhouette
    let mut body = Mask::new(cx - s * 1.5, y0 - s * 1.6, cx + s * 0.8, y0 + s * 0.1);
    let tail: Vec<(f32, f32)> = (0..=16)
        .map(|i| {
            let t = i as f32 / 16.0;
            let x = cx - s * 0.25 - t * s * 1.05;
            let y = y0 - s * 0.12 - t * t * s * 0.75 * squash + (t * 6.0 + phase * 3.0).sin() * s * 0.07 * t;
            (x, y)
        })
        .collect();
    body.stroke(&tail, (s * 0.24).max(3.0));
    let step = (phase * 2.0).sin();
    if !matches!(motion, Motion::Slide(_)) {
        body.ellipse(cx - s * 0.22, y0 - s * 0.05 - step.max(0.0) * s * 0.09, s * 0.14, s * 0.08, 0.0);
        body.ellipse(cx + s * 0.22, y0 - s * 0.05 - (-step).max(0.0) * s * 0.09, s * 0.14, s * 0.08, 0.0);
    }
    let body_y = y0 - s * 0.36 * squash;
    body.ellipse(cx, body_y, s * 0.46 * stretch, s * 0.36 * squash, 0.0);
    body.ellipse(cx + s * 0.04, body_y - s * 0.24 * squash, s * 0.34 * stretch, s * 0.28 * squash, 0.0);
    body.paint(c, rim, black, sheen);

    // the head and the two big ears over it, outlined on their own so they
    // stand apart from the body
    let (hx, hy) = (cx + s * 0.07, y0 - s * 0.84 * squash);
    let ear_drop = if matches!(motion, Motion::Slide(_)) { s * 0.16 } else { 0.0 };
    let ears = [(hx - s * 0.23, hy - s * 0.3 + ear_drop, -0.35f32), (hx + s * 0.25, hy - s * 0.29 + ear_drop, 0.3f32)];
    let mut head = Mask::new(hx - s * 0.6, hy - s * 0.7, hx + s * 0.6, hy + s * 0.4);
    for &(ex, ey, tilt) in &ears {
        head.ellipse(ex, ey, s * 0.15, s * 0.21, tilt);
    }
    head.ellipse(hx, hy, s * 0.3, s * 0.25 * squash.max(0.85), 0.0);
    head.paint(c, rim, black, sheen);
    // the inner ears, grey, where there is room for them
    if s >= 12.0 {
        for &(ex, ey, tilt) in &ears {
            let mut inner = Mask::new(ex - s * 0.2, ey - s * 0.25, ex + s * 0.2, ey + s * 0.25);
            inner.ellipse(ex, ey + s * 0.03, s * 0.07, s * 0.12, tilt);
            inner.paint(c, mix(black, rim, 0.6), mix(black, rim, 0.6), mix(black, rim, 0.6));
        }
    }
    // the eye, white with its pupil, peeking round the right of the head,
    // and the worried brow above it
    let (ex, ey) = (hx + s * 0.12, hy - s * 0.02);
    if s < 13.0 {
        // small: one bright pixel is the eye
        c.set(ex.round() as i32, ey.round() as i32, [250, 250, 248]);
    } else {
        let (erx, ery) = ((s * 0.07).max(1.0), (s * 0.09).max(1.0));
        c.ellipse(ex, ey, erx + 0.5, ery + 0.5, [250, 250, 248]);
        // the pupil looks ahead, to the right
        let (px, py) = ((ex + erx * 0.45).round() as i32, ey.round() as i32);
        c.set(px, py, [10, 10, 12]);
        if s >= 18.0 {
            c.set(px, py + 1, [10, 10, 12]);
        }
    }
    if s >= 14.0 {
        let brow = (s * 0.16).max(2.0) as i32;
        for i in 0..brow {
            c.set((ex - s * 0.08).round() as i32 + i, (ey - s * 0.09 - 2.5).round() as i32 - (i * 2) / brow.max(1), rim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Audio;

    #[test]
    fn draws_every_stretch_without_trouble() {
        let mut g = Game::new(3, Audio::silent());
        g.start();
        let mut v = View::new();
        let mut c = Canvas::new(100, 60);
        for k in 0..4 {
            g.travelled = (k as f32 * 420.0 + 50.0) * SEG_LEN;
            v.draw(&mut c, &g, 1.0 / 30.0);
        }
        // the mouse is drawn near the bottom middle, black
        let found = (30..60).any(|y| (40..60).any(|x| c.get(x, y) == Some([20, 20, 24])));
        assert!(found);
    }

    /// MOUSE_PPM=out.ppm cargo test --release mouse_picture -- --ignored
    #[test]
    #[ignore]
    fn mouse_picture() {
        let mut d = Dots::new(150, 18);
        let poses = [(Motion::Run, 0.0, 0.3), (Motion::Run, 0.0, 1.9), (Motion::Jump(0.3), 0.8, 0.0), (Motion::Slide(0.2), 0.0, 0.0)];
        for (i, (m, lift, ph)) in poses.iter().enumerate() {
            line_mouse(&mut d, 62.0 + i as f32 * 74.0, 66.0, 40.0, *ph, *m, *lift);
        }
        std::fs::write(std::env::var("MOUSE_PPM").unwrap(), d.ppm()).unwrap();
    }

    /// PAINTED_PPM=out.ppm cargo test --release painted_mouse_picture -- --ignored
    /// The painted mouse at the sizes it is drawn at (10, 16, 22 pixels: 30,
    /// 45 and 60 rows), in its poses, on the road's grey; a pixel per pixel.
    #[test]
    #[ignore]
    fn painted_mouse_picture() {
        let (w, h) = (260usize, 110usize);
        let mut c = Canvas::new(w, h);
        c.fill([96, 100, 108]);
        let poses = [(Motion::Run, 0.0, 0.3), (Motion::Run, 0.0, 1.9), (Motion::Jump(0.3), 0.8, 0.0), (Motion::Slide(0.2), 0.0, 0.0)];
        for (row, size) in [10.0f32, 16.0, 22.0].iter().enumerate() {
            for (i, (m, lift, ph)) in poses.iter().enumerate() {
                let x = 30.0 + i as f32 * 60.0;
                let y = 28.0 + row as f32 * 34.0;
                mouse(&mut c, x, y, *size, *ph, *m, *lift, [20, 20, 24], [214, 216, 226]);
            }
        }
        let mut out = format!("P6 {w} {h} 255\n").into_bytes();
        for y in 0..h {
            for x in 0..w {
                out.extend_from_slice(&c.get(x as i32, y as i32).unwrap());
            }
        }
        std::fs::write(std::env::var("PAINTED_PPM").unwrap(), out).unwrap();
    }

    #[test]
    fn the_line_look_draws_the_road_and_the_mouse() {
        let mut g = Game::new(3, Audio::silent());
        g.start();
        let mut v = View::new();
        let (mut d, mut over) = (Dots::new(100, 30), Canvas::new(100, 60));
        for k in 0..4 {
            g.travelled = (k as f32 * 300.0 + 50.0) * SEG_LEN;
            v.draw_lines(&mut d, &mut over, &g, 1.0 / 30.0);
        }
        let mut buf = ratatui::buffer::Buffer::empty(ratatui::layout::Rect::new(0, 0, 100, 30));
        d.blit(&mut buf, ratatui::layout::Rect::new(0, 0, 100, 30), &over);
        let braille = buf.content.iter().filter(|c| c.symbol().chars().next().is_some_and(|ch| ('\u{2801}'..='\u{28ff}').contains(&ch))).count();
        assert!(braille > 200, "only {braille} cells of lines");
    }
}
