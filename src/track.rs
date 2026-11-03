//! The road: a loop of short segments, each turning and climbing a little,
//! in four stretches with their own colours, scenery and obstacles. Drawn
//! the old arcade way, segment by segment from near to far (see view.rs).

use crate::canvas::Rgb;
use crate::rng::Rng;

/// World units along the road per segment (2 m)
pub const SEG_LEN: f32 = 200.0;
/// Half the road's width in world units; three lanes across it
pub const ROAD_W: f32 = 1000.0;
/// Each lane's centre, as a fraction of the half width
pub const LANES: [f32; 3] = [-0.66, 0.0, 0.66];
/// Segments in each stretch (600 m)
pub const STRETCH_SEGS: usize = 300;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    Cheese,
    /// jump over it
    Low,
    /// slide under it
    High,
    /// a hole or a puddle: jump it
    Gap,
}

#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub kind: ItemKind,
    /// 0, 1 or 2
    pub lane: usize,
    /// a little way along the segment, so cheese comes in lines
    pub done: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scenery {
    Tree,
    Flower,
    Jar,
    Cup,
    Lamp,
    House,
    Pillar,
    Mushroom,
}

pub struct Stretch {
    pub name: &'static str,
    pub sky: (Rgb, Rgb),
    pub hills: Rgb,
    pub ground: (Rgb, Rgb),
    pub road: (Rgb, Rgb),
    pub rumble: (Rgb, Rgb),
    pub lane: Rgb,
    pub fog: Rgb,
    pub scenery: &'static [Scenery],
    /// what the obstacles are here: low, high, gap
    pub low: &'static str,
    pub high: &'static str,
    pub gap: &'static str,
    /// how far you see, as a fraction of the full draw distance
    pub sight: f32,
}

pub const STRETCHES: [Stretch; 4] = [
    Stretch {
        name: "The Meadow Path",
        sky: ([120, 180, 235], [200, 230, 250]),
        hills: [96, 150, 90],
        ground: ([108, 170, 80], [96, 156, 70]),
        road: ([176, 150, 110], [166, 140, 100]),
        rumble: ([140, 110, 80], [200, 190, 160]),
        lane: [220, 205, 170],
        fog: [200, 230, 250],
        scenery: &[Scenery::Tree, Scenery::Tree, Scenery::Flower, Scenery::Mushroom],
        low: "log",
        high: "branch",
        gap: "puddle",
        sight: 1.0,
    },
    Stretch {
        name: "The Kitchen Counter",
        sky: ([214, 196, 160], [240, 226, 196]),
        hills: [190, 160, 120],
        ground: ([236, 236, 230], [208, 212, 214]),
        road: ([170, 120, 72], [160, 112, 66]),
        rumble: ([120, 80, 50], [230, 220, 200]),
        lane: [196, 150, 100],
        fog: [240, 226, 196],
        scenery: &[Scenery::Jar, Scenery::Cup, Scenery::Jar],
        low: "mousetrap",
        high: "rolling pin",
        gap: "sink",
        sight: 0.9,
    },
    Stretch {
        name: "The Night Lane",
        sky: ([8, 12, 40], [40, 40, 90]),
        hills: [20, 26, 50],
        ground: ([22, 40, 30], [18, 34, 26]),
        road: ([56, 58, 70], [50, 52, 64]),
        rumble: ([90, 90, 100], [200, 200, 210]),
        lane: [230, 200, 90],
        fog: [16, 18, 40],
        scenery: &[Scenery::Lamp, Scenery::House, Scenery::Tree],
        low: "crate",
        high: "barrier",
        gap: "pothole",
        sight: 0.6,
    },
    Stretch {
        name: "The Moonlit Drain",
        sky: ([14, 20, 26], [30, 44, 52]),
        hills: [26, 36, 40],
        ground: ([40, 60, 66], [34, 52, 58]),
        road: ([70, 86, 90], [64, 78, 82]),
        rumble: ([50, 64, 70], [120, 150, 156]),
        lane: [110, 200, 210],
        fog: [26, 38, 44],
        scenery: &[Scenery::Pillar, Scenery::Pillar, Scenery::Mushroom],
        low: "pipe",
        high: "overhead pipe",
        gap: "channel",
        sight: 0.75,
    },
];

pub struct Seg {
    pub curve: f32,
    /// heights at the near and far end
    pub y1: f32,
    pub y2: f32,
    pub stretch: usize,
    pub items: Vec<Item>,
    /// roadside things, at this offset in half widths (negative left)
    pub scenery: Vec<(Scenery, f32)>,
}

pub struct Track {
    pub segs: Vec<Seg>,
}

fn ease_in_out(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * ((-(std::f32::consts::PI * k).cos() / 2.0) + 0.5)
}

impl Track {
    pub fn len(&self) -> f32 {
        self.segs.len() as f32 * SEG_LEN
    }

    pub fn seg_at(&self, z: f32) -> usize {
        ((z / SEG_LEN).floor() as isize).rem_euclid(self.segs.len() as isize) as usize
    }

    fn last_y(&self) -> f32 {
        self.segs.last().map_or(0.0, |s| s.y2)
    }

    /// A bend or a hill: eases in over `enter` segments, holds, eases out.
    fn road(&mut self, stretch: usize, enter: usize, hold: usize, leave: usize, curve: f32, climb: f32) {
        let start_y = self.last_y();
        let end_y = start_y + climb * SEG_LEN;
        let total = (enter + hold + leave) as f32;
        let mut n = 0.0;
        for i in 0..enter + hold + leave {
            let c = if i < enter {
                ease_in_out(0.0, curve, i as f32 / enter as f32)
            } else if i < enter + hold {
                curve
            } else {
                ease_in_out(curve, 0.0, (i - enter - hold) as f32 / leave as f32)
            };
            let y1 = self.last_y();
            n += 1.0;
            let y2 = ease_in_out(start_y, end_y, n / total);
            self.segs.push(Seg { curve: c, y1, y2, stretch, items: Vec::new(), scenery: Vec::new() });
        }
    }

    /// The whole loop, the four stretches in turn, the shape of each road
    /// made up by `rng`, ending level with the start.
    pub fn build(rng: &mut Rng) -> Track {
        let mut t = Track { segs: Vec::new() };
        for stretch in 0..STRETCHES.len() {
            let target = (stretch + 1) * STRETCH_SEGS;
            while t.segs.len() < target {
                let pick = rng.next() % 6;
                let len = 10 + (rng.next() % 30) as usize;
                let side = if rng.next() % 2 == 0 { 1.0 } else { -1.0 };
                match pick {
                    0 => t.road(stretch, 5, len, 5, 0.0, 0.0),
                    1 | 2 => t.road(stretch, 15, len, 15, side * (1.0 + (rng.next() % 30) as f32 / 10.0), 0.0),
                    3 => t.road(stretch, 15, len, 15, 0.0, side * (5.0 + (rng.next() % 15) as f32)),
                    4 => {
                        t.road(stretch, 10, len / 2, 10, side * 2.0, 0.0);
                        t.road(stretch, 10, len / 2, 10, -side * 2.0, 0.0);
                    }
                    _ => t.road(stretch, 12, len, 12, side * 2.0, (rng.next() % 20) as f32 - 10.0),
                }
            }
        }
        // back down to the start's height
        let drop = -t.last_y() / SEG_LEN;
        t.road(STRETCHES.len() - 1, 20, 20, 20, 0.0, drop);
        // roadside scenery
        for i in 0..t.segs.len() {
            let st = &STRETCHES[t.segs[i].stretch];
            if i % 6 == 0 {
                for side in [-1.0f32, 1.0] {
                    if rng.next() % 3 != 0 {
                        let s = st.scenery[(rng.next() % st.scenery.len() as u64) as usize];
                        let off = side * (1.35 + (rng.next() % 100) as f32 / 100.0);
                        t.segs[i].scenery.push((s, off));
                    }
                }
            }
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loop_closes_level() {
        let t = Track::build(&mut Rng::new(3));
        assert!(t.segs.len() > 4 * STRETCH_SEGS);
        assert!(t.last_y().abs() < 1.0, "{}", t.last_y());
        // each segment starts where the last ended
        for w in t.segs.windows(2) {
            assert!((w[0].y2 - w[1].y1).abs() < 0.01);
        }
        // all four stretches are there, in order
        let mut seen = vec![];
        for s in &t.segs {
            if seen.last() != Some(&s.stretch) {
                seen.push(s.stretch);
            }
        }
        assert_eq!(seen, [0, 1, 2, 3]);
    }
}
