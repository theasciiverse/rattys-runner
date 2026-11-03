//! Sounds, all made here from square, triangle and noise waves: no sound
//! files. (The synthesis follows 1D-Pong's, by way of Ratty's Cube.)

use rodio::buffer::SamplesBuffer;
use rodio::{MixerDeviceSink, Source};
use std::num::NonZero;

const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug)]
pub enum Sound {
    Start,
    Lane,
    Jump,
    Slide,
    Cheese,
    Hit,
    /// into a new stretch of road
    Stretch,
    Over,
    Toggle,
}

pub struct Audio {
    sink: Option<MixerDeviceSink>,
    pub muted: bool,
}

#[derive(Clone, Copy)]
enum Wave {
    Square,
    Triangle,
    Noise,
}

/// One note: frequency sweeps from `f0` to `f1` over `secs`, with a short
/// attack and a linear decay.
fn note(out: &mut Vec<f32>, wave: Wave, f0: f32, f1: f32, secs: f32, vol: f32) {
    let n = (secs * RATE as f32) as usize;
    let mut phase = 0.0f32;
    let mut seed = 0x9e37_79b9u32;
    for i in 0..n {
        let k = i as f32 / n as f32;
        let f = f0 + (f1 - f0) * k;
        phase = (phase + f / RATE as f32).fract();
        let s = match wave {
            Wave::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Wave::Triangle => 4.0 * (phase - 0.5).abs() - 1.0,
            Wave::Noise => {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
            }
        };
        let attack = (i as f32 / (RATE as f32 * 0.003)).min(1.0);
        out.push(s * vol * attack * (1.0 - k));
    }
}

impl Audio {
    pub fn new(muted: bool) -> Audio {
        let sink = match rodio::DeviceSinkBuilder::open_default_sink() {
            Ok(mut s) => {
                s.log_on_drop(false);
                Some(s)
            }
            Err(e) => {
                log::warn!("no audio: {e}");
                None
            }
        };
        Audio { sink, muted }
    }

    /// No device at all, for tests.
    #[cfg(test)]
    pub fn silent() -> Audio {
        Audio { sink: None, muted: true }
    }

    pub fn available(&self) -> bool {
        self.sink.is_some()
    }

    pub fn play(&self, s: Sound) {
        if self.muted {
            return;
        }
        let Some(sink) = &self.sink else { return };
        let mut v = Vec::new();
        match s {
            Sound::Start => {
                for f in [392.0, 523.0, 659.0] {
                    note(&mut v, Wave::Square, f, f, 0.07, 0.14);
                }
            }
            Sound::Lane => note(&mut v, Wave::Noise, 0.0, 0.0, 0.03, 0.06),
            Sound::Jump => note(&mut v, Wave::Square, 330.0, 880.0, 0.14, 0.13),
            Sound::Slide => note(&mut v, Wave::Noise, 0.0, 0.0, 0.18, 0.08),
            Sound::Cheese => {
                note(&mut v, Wave::Square, 988.0, 988.0, 0.04, 0.12);
                note(&mut v, Wave::Square, 1319.0, 1319.0, 0.08, 0.12);
            }
            Sound::Hit => {
                note(&mut v, Wave::Noise, 0.0, 0.0, 0.08, 0.25);
                note(&mut v, Wave::Triangle, 160.0, 70.0, 0.25, 0.35);
            }
            Sound::Stretch => {
                for f in [523.0, 784.0, 1047.0] {
                    note(&mut v, Wave::Triangle, f, f, 0.1, 0.25);
                }
            }
            Sound::Over => {
                for f in [392.0, 330.0, 262.0] {
                    note(&mut v, Wave::Triangle, f, f, 0.16, 0.3);
                }
                note(&mut v, Wave::Triangle, 196.0, 150.0, 0.5, 0.3);
            }
            Sound::Toggle => note(&mut v, Wave::Square, 880.0, 880.0, 0.03, 0.1),
        }
        let buf = SamplesBuffer::new(NonZero::new(1).unwrap(), NonZero::new(RATE).unwrap(), v);
        sink.mixer().add(buf.amplify(0.8));
    }
}
