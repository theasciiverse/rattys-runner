//! The run: three lanes, jump over the low things and the gaps, slide under
//! the high ones, pick up the cheese, three lives. The road gets faster and
//! busier the further you go. Lanes, jumping, sliding and lives follow
//! ozzyocak's Ratty Runner (MIT); the road, the stretches and the rest are
//! this game's own.

use crate::audio::{Audio, Sound};
use crate::rng::Rng;
use crate::track::{ItemKind, Item, SEG_LEN, STRETCH_SEGS, STRETCHES, Track};
use std::path::PathBuf;

pub const JUMP_SECS: f32 = 0.62;
pub const SLIDE_SECS: f32 = 0.6;
const LANE_SECS: f32 = 0.12;
const START_SPEED: f32 = 2600.0;
const TOP_SPEED: f32 = 6500.0;
/// how far ahead obstacles are laid down, in world units
const LAY_AHEAD: f32 = 220.0 * SEG_LEN;
pub const LIVES: u32 = 3;
/// A run starts this far along, so the camera, a little behind the mouse,
/// is already on the first stretch
const START_Z: f32 = 6.0 * SEG_LEN;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Motion {
    Run,
    /// in the air, seconds so far
    Jump(f32),
    /// low to the ground, seconds so far
    Slide(f32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Title,
    Running,
    Paused,
    Over,
}

pub struct Game {
    pub track: Track,
    /// world units travelled since the start of the run (never wraps)
    pub travelled: f32,
    pub speed: f32,
    pub lane: usize,
    /// where the mouse is across the road, smoothly, in lane units (-1 to 1)
    pub x: f32,
    pub motion: Motion,
    pub lives: u32,
    pub cheese: u32,
    pub hurt: f32,
    pub phase: Phase,
    pub best: u32,
    pub time: f32,
    /// the stretch the mouse is in, and when it got there
    pub stretch: usize,
    pub stretch_since: f32,
    /// the next stretch of road to lay obstacles on, in world units travelled
    laid_to: f32,
    rng: Rng,
    pub audio: Audio,
    /// the segment the mouse was on last frame, for collisions
    last_seg: f32,
    pub new_best: bool,
    /// the computer runs (for the preview and watching)
    pub autopilot: bool,
    /// the stretch a run starts in (for trying them out)
    pub from: usize,
}

fn best_path() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = env("XDG_DATA_HOME")
        .or_else(|| if cfg!(windows) { env("APPDATA") } else { None })
        .or_else(|| env("HOME").map(|h| h.join(".local/share")))?;
    Some(base.join("rattys-runner").join("best"))
}

impl Game {
    pub fn new(seed: u64, audio: Audio) -> Game {
        let mut rng = Rng::new(seed);
        let track = Track::build(&mut rng);
        let best = best_path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        Game {
            track,
            travelled: START_Z,
            speed: 0.0,
            lane: 1,
            x: 0.0,
            motion: Motion::Run,
            lives: LIVES,
            cheese: 0,
            hurt: 0.0,
            phase: Phase::Title,
            best,
            time: 0.0,
            stretch: 0,
            stretch_since: 0.0,
            laid_to: 30.0 * SEG_LEN,
            rng,
            audio,
            last_seg: 0.0,
            new_best: false,
            autopilot: false,
            from: 0,
        }
    }

    /// Where a run starts.
    fn start_z(&self) -> f32 {
        START_Z + (self.from * STRETCH_SEGS) as f32 * SEG_LEN
    }

    /// The computer's run: change lane away from what is coming when the
    /// next lane is clear for a while, else jump or slide in time; drift
    /// toward cheese.
    fn autopilot(&mut self) {
        let n = self.track.segs.len();
        let here = (self.travelled / SEG_LEN).floor() as usize;
        let lane_now = (self.x + 1.0).round().clamp(0.0, 2.0) as usize;
        let ahead = |lane: usize, from: usize, to: usize| -> Option<(usize, ItemKind)> {
            (from..to).find_map(|d| {
                self.track.segs[(here + d) % n].items.iter().find(|it| !it.done && it.lane == lane && it.kind != ItemKind::Cheese).map(|it| (d, it.kind))
            })
        };
        let cheese = |lane: usize| (1..12).filter(|d| self.track.segs[(here + d) % n].items.iter().any(|it| !it.done && it.lane == lane && it.kind == ItemKind::Cheese)).count();
        let look = (self.speed / SEG_LEN * 0.5).ceil() as usize + 2;
        match ahead(lane_now, 0, look + 6) {
            Some((d, kind)) => {
                let clear: Vec<usize> = [lane_now.wrapping_sub(1), lane_now + 1].into_iter().filter(|&l| l < 3 && ahead(l, 0, look + 8).is_none()).collect();
                if let Some(&l) = clear.iter().max_by_key(|&&l| cheese(l)) {
                    if l < lane_now { self.left() } else { self.right() }
                } else {
                    let secs = (d as f32 * SEG_LEN - self.travelled % SEG_LEN) / self.speed.max(1.0);
                    match kind {
                        ItemKind::High if secs < 0.25 => self.slide(),
                        ItemKind::Low | ItemKind::Gap if secs < 0.22 && self.motion == Motion::Run => self.jump(),
                        _ => {}
                    }
                }
            }
            None => {
                // nothing coming: go where the cheese is, if that lane is clear
                for l in [lane_now.wrapping_sub(1), lane_now + 1] {
                    if l < 3 && cheese(l) > cheese(lane_now) && ahead(l, 0, look + 8).is_none() {
                        if l < lane_now { self.left() } else { self.right() }
                        break;
                    }
                }
            }
        }
    }

    pub fn metres(&self) -> u32 {
        ((self.travelled - self.start_z()).max(0.0) / 100.0) as u32
    }

    /// The position on the looping track.
    pub fn z(&self) -> f32 {
        self.travelled.rem_euclid(self.track.len())
    }

    pub fn start(&mut self) {
        log::info!("run starts (best {} m)", self.best);
        for s in &mut self.track.segs {
            s.items.clear();
        }
        self.travelled = self.start_z();
        self.speed = START_SPEED;
        self.lane = 1;
        self.x = 0.0;
        self.motion = Motion::Run;
        self.lives = LIVES;
        self.cheese = 0;
        self.hurt = 0.0;
        self.stretch = self.from;
        self.stretch_since = self.time;
        self.laid_to = self.travelled + 30.0 * SEG_LEN;
        self.last_seg = 0.0;
        self.new_best = false;
        self.phase = Phase::Running;
        self.audio.play(Sound::Start);
    }

    pub fn left(&mut self) {
        if self.phase == Phase::Running && self.lane > 0 {
            self.lane -= 1;
            self.audio.play(Sound::Lane);
        }
    }

    pub fn right(&mut self) {
        if self.phase == Phase::Running && self.lane < 2 {
            self.lane += 1;
            self.audio.play(Sound::Lane);
        }
    }

    pub fn jump(&mut self) {
        if self.phase == Phase::Running && !matches!(self.motion, Motion::Jump(_)) {
            self.motion = Motion::Jump(0.0);
            self.audio.play(Sound::Jump);
        }
    }

    pub fn slide(&mut self) {
        if self.phase == Phase::Running && !matches!(self.motion, Motion::Slide(_)) {
            // a slide from the air drops you down at once
            self.motion = Motion::Slide(0.0);
            self.audio.play(Sound::Slide);
        }
    }

    pub fn pause(&mut self) {
        self.phase = match self.phase {
            Phase::Running => Phase::Paused,
            Phase::Paused => Phase::Running,
            p => p,
        };
    }

    /// How high the mouse is, 0 on the ground to 1 at the top of a jump.
    pub fn height(&self) -> f32 {
        match self.motion {
            Motion::Jump(t) => (t / JUMP_SECS * std::f32::consts::PI).sin().max(0.0),
            _ => 0.0,
        }
    }

    fn clears(&self, kind: ItemKind) -> bool {
        match kind {
            ItemKind::Low | ItemKind::Gap => self.height() > 0.25,
            ItemKind::High => matches!(self.motion, Motion::Slide(_)),
            ItemKind::Cheese => true,
        }
    }

    /// How busy the road is: the gap between groups, in segments.
    fn spacing(&self) -> f32 {
        (26.0 - self.metres() as f32 / 120.0).max(9.0)
    }

    /// Obstacles and cheese for the road ahead.
    fn lay(&mut self) {
        while self.laid_to < self.travelled + LAY_AHEAD {
            let seg = self.track.seg_at(self.laid_to.rem_euclid(self.track.len()));
            let lane = (self.rng.next() % 3) as usize;
            let kinds = [ItemKind::Low, ItemKind::High, ItemKind::Gap];
            let kind = kinds[(self.rng.next() % 3) as usize];
            let n = self.track.segs.len();
            match self.rng.next() % 8 {
                // a line of cheese
                0 | 1 => {
                    for i in 0..5 {
                        self.track.segs[(seg + i * 2) % n].items.push(Item { kind: ItemKind::Cheese, lane, done: false });
                    }
                }
                // one obstacle, with cheese over or beside it
                2 | 3 | 4 => {
                    self.track.segs[seg].items.push(Item { kind, lane, done: false });
                    let other = (lane + 1 + (self.rng.next() % 2) as usize) % 3;
                    self.track.segs[seg].items.push(Item { kind: ItemKind::Cheese, lane: other, done: false });
                }
                // two lanes blocked, one way through (further on only)
                _ if self.metres() > 150 => {
                    let open = (self.rng.next() % 3) as usize;
                    for l in 0..3 {
                        if l != open {
                            let k = kinds[(self.rng.next() % 3) as usize];
                            self.track.segs[seg].items.push(Item { kind: k, lane: l, done: false });
                        }
                    }
                }
                _ => self.track.segs[seg].items.push(Item { kind, lane, done: false }),
            }
            self.laid_to += self.spacing() * SEG_LEN;
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.time += dt;
        if self.phase != Phase::Running {
            return;
        }
        // faster the further you go
        let target = (START_SPEED + self.metres() as f32 * 1.6).min(TOP_SPEED);
        self.speed += (target - self.speed) * (dt * 0.5).min(1.0);
        let before = self.travelled;
        self.travelled += self.speed * dt;
        self.hurt = (self.hurt - dt).max(0.0);
        // slide across toward the chosen lane
        let want = self.lane as f32 - 1.0;
        let step = dt / LANE_SECS;
        self.x += (want - self.x).clamp(-step, step);
        self.motion = match self.motion {
            Motion::Jump(t) if t + dt < JUMP_SECS => Motion::Jump(t + dt),
            Motion::Slide(t) if t + dt < SLIDE_SECS => Motion::Slide(t + dt),
            Motion::Run => Motion::Run,
            _ => Motion::Run,
        };
        // a new stretch
        let st = self.track.segs[self.track.seg_at(self.z())].stretch;
        if st != self.stretch {
            self.stretch = st;
            self.stretch_since = self.time;
            log::info!("into {}", STRETCHES[st].name);
            self.audio.play(Sound::Stretch);
        }
        self.lay();
        if self.autopilot {
            self.autopilot();
        }
        // everything the mouse passed this frame
        let lane_now = (self.x + 1.0).round().clamp(0.0, 2.0) as usize;
        let (from, to) = ((before / SEG_LEN).floor(), (self.travelled / SEG_LEN).floor());
        let n = self.track.segs.len() as isize;
        let mut s = from;
        while s <= to {
            let i = (s as isize).rem_euclid(n) as usize;
            for k in 0..self.track.segs[i].items.len() {
                let it = self.track.segs[i].items[k];
                if it.done || it.lane != lane_now {
                    continue;
                }
                self.track.segs[i].items[k].done = true;
                if it.kind == ItemKind::Cheese {
                    self.cheese += 1;
                    self.audio.play(Sound::Cheese);
                } else if self.clears(it.kind) || self.hurt > 0.0 {
                    log::debug!("cleared {:?} in lane {lane_now}", it.kind);
                } else {
                    self.lives -= 1;
                    self.hurt = 1.4;
                    log::info!("hit a {:?} in lane {lane_now} at {} m, {} lives left", it.kind, self.metres(), self.lives);
                    self.audio.play(Sound::Hit);
                    if self.lives == 0 {
                        self.over();
                        return;
                    }
                }
            }
            s += 1.0;
        }
        // clear what is behind, so the loop comes round fresh
        let behind = ((self.travelled / SEG_LEN).floor() as isize - 3).rem_euclid(n) as usize;
        self.track.segs[behind].items.clear();
        self.last_seg = to;
    }

    fn over(&mut self) {
        self.phase = Phase::Over;
        let m = self.metres() + self.cheese * 5;
        log::info!("run over: {} m and {} cheese, score {m} (best {})", self.metres(), self.cheese, self.best);
        if m > self.best {
            self.best = m;
            self.new_best = true;
            if let Some(p) = best_path() {
                if let Some(d) = p.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let _ = std::fs::write(p, m.to_string());
            }
        }
        self.audio.play(Sound::Over);
    }

    pub fn score(&self) -> u32 {
        self.metres() + self.cheese * 5
    }

    pub fn snapshot(&self) -> String {
        format!(
            "phase {:?} metres {} speed {:.0} lane {} x {:.2} motion {:?} lives {} cheese {} stretch {} hurt {:.2}",
            self.phase,
            self.metres(),
            self.speed,
            self.lane,
            self.x,
            self.motion,
            self.lives,
            self.cheese,
            STRETCHES[self.stretch].name,
            self.hurt
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        let mut g = Game::new(7, Audio::silent());
        g.start();
        g
    }

    #[test]
    fn standing_still_in_front_of_a_log_hurts_and_jumping_does_not() {
        for jump in [false, true] {
            let mut g = game();
            for s in &mut g.track.segs {
                s.items.clear();
            }
            g.laid_to = f32::MAX;
            let ahead = g.track.seg_at(g.z()) + 6;
            g.track.segs[ahead].items.push(Item { kind: ItemKind::Low, lane: 1, done: false });
            for i in 0..200 {
                if jump && i == 18 {
                    g.jump();
                }
                g.step(1.0 / 60.0);
            }
            assert_eq!(g.lives, if jump { LIVES } else { LIVES - 1 }, "jump {jump}");
        }
    }

    #[test]
    fn sliding_goes_under_and_cheese_counts() {
        let mut g = game();
        for s in &mut g.track.segs {
            s.items.clear();
        }
        g.laid_to = f32::MAX;
        let ahead = g.track.seg_at(g.z()) + 6;
        g.track.segs[ahead].items.push(Item { kind: ItemKind::High, lane: 1, done: false });
        g.track.segs[ahead + 3].items.push(Item { kind: ItemKind::Cheese, lane: 1, done: false });
        for i in 0..200 {
            if i == 20 {
                g.slide();
            }
            g.step(1.0 / 60.0);
        }
        assert_eq!(g.lives, LIVES);
        assert_eq!(g.cheese, 1);
    }

    #[test]
    fn the_autopilot_gets_a_good_way() {
        let mut g = Game::new(11, Audio::silent());
        g.autopilot = true;
        g.start();
        for _ in 0..60 * 90 {
            g.step(1.0 / 60.0);
            if g.phase == Phase::Over {
                break;
            }
        }
        assert!(g.metres() > 1500, "the autopilot only got {} m", g.metres());
    }

    #[test]
    fn three_hits_end_the_run() {
        let mut g = game();
        for _ in 0..60 * 120 {
            g.step(1.0 / 60.0);
            if g.phase == Phase::Over {
                break;
            }
        }
        assert_eq!(g.phase, Phase::Over, "after {} m", g.metres());
        assert!(g.metres() > 50);
    }
}
