mod audio;
mod canvas;
mod game;
mod rng;
mod track;
mod view;

use canvas::Canvas;
use game::{Game, LIVES, Phase};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::supports_keyboard_enhancement;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use std::io;
use std::time::{Duration, Instant, SystemTime};
use track::STRETCHES;

const SNAPSHOT_EVERY: Duration = Duration::from_millis(500);
const AMBER: Color = Color::Rgb(255, 176, 0);
const WHITE: Color = Color::Rgb(245, 245, 245);

const HELP: &str = "rattys-runner [--mute] [--seed N] [--demo] [--from N]

Ratty's Runner: the Xfce mouse runs a curving, hilly road, from the meadow
over the kitchen counter and down the night lane into the drain. Jump the
low things and the holes, slide under the high ones, take the cheese.

  Left / Right (A D)   change lane
  Up / Space (W)       jump
  Down (S)             slide
  P pause   M sound   R run again   Q or Esc quit

  --mute     start with the sound off
  --seed N   fixed random seed (the road and what is on it)
  --demo     the computer runs
  --from N   start in stretch N (0 meadow, 1 kitchen, 2 night, 3 drain)
  --fps N    frames a second (default 30)

Logging: RUST_LOG=rattys_runner=debug rattys-runner 2>rattys-runner.log
";

fn main() -> io::Result<()> {
    env_logger::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let after = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    if has("--help") || has("-h") {
        print!("{HELP}");
        return Ok(());
    }
    if has("--version") || has("-V") {
        println!("rattys-runner {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let seed = after("--seed")
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64));
    // open audio before the alternate screen, so any ALSA chatter lands above it
    let audio = audio::Audio::new(has("--mute"));
    let mut game = Game::new(seed, audio);
    game.autopilot = has("--demo");
    game.from = after("--from").and_then(|v| v.parse::<usize>().ok()).map_or(0, |v| v.min(STRETCHES.len() - 1));
    if game.autopilot {
        game.start();
    }
    log::info!("start version {} seed {seed} best {} audio {}", env!("CARGO_PKG_VERSION"), game.best, game.audio.available());

    let mut terminal = ratatui::init();
    let kitty = supports_keyboard_enhancement().unwrap_or(false);
    if kitty {
        let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES | KeyboardEnhancementFlags::REPORT_EVENT_TYPES;
        execute!(io::stdout(), PushKeyboardEnhancementFlags(flags))?;
    }
    let size = terminal.size()?;
    log::info!("terminal {}x{} kitty_keyboard {kitty}", size.width, size.height);
    // frames a second (lower makes smaller recordings)
    let fps: f32 = after("--fps").and_then(|v| v.parse().ok()).unwrap_or(30.0f32).clamp(5.0, 60.0);
    let result = run(&mut terminal, &mut game, Duration::from_secs_f32(1.0 / fps));
    if kitty {
        let _ = execute!(io::stdout(), PopKeyboardEnhancementFlags);
    }
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, game: &mut Game, frame: Duration) -> io::Result<()> {
    let mut view = view::View::new();
    let mut canvas = Canvas::new(1, 2);
    let mut last = Instant::now();
    let mut snapshot = Instant::now();
    loop {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;
        game.step(dt);
        terminal.draw(|f| {
            let area = f.area();
            let (w, h) = (area.width as usize, area.height as usize * 2);
            if canvas.w != w || canvas.h != h {
                canvas = Canvas::new(w.max(1), h.max(2));
            }
            view.draw(&mut canvas, game, dt);
            canvas.blit(f.buffer_mut(), area);
            hud(game, area, f.buffer_mut());
        })?;
        let deadline = now + frame;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            if !event::poll(left)? {
                break;
            }
            if let Event::Key(k) = event::read()?
                && key(game, k)
            {
                log::info!("quit");
                return Ok(());
            }
        }
        if snapshot.elapsed() >= SNAPSHOT_EVERY {
            snapshot = Instant::now();
            log::debug!("snapshot {}", game.snapshot());
        }
    }
}

/// True to quit.
fn key(g: &mut Game, k: KeyEvent) -> bool {
    log::debug!("key {:?} {:?} {:?}", k.code, k.kind, k.modifiers);
    if k.kind == KeyEventKind::Release {
        return false;
    }
    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
        return true;
    }
    let ch = match k.code {
        KeyCode::Char(c) => Some(c.to_ascii_lowercase()),
        _ => None,
    };
    match (k.code, ch) {
        (KeyCode::Esc, _) | (_, Some('q')) => return true,
        (_, Some('m')) => {
            g.audio.muted = !g.audio.muted;
            log::info!("sound {}", if g.audio.muted { "off" } else { "on" });
            g.audio.play(audio::Sound::Toggle);
        }
        (_, Some('p')) => g.pause(),
        (_, Some('r')) if g.phase != Phase::Title => g.start(),
        _ => {}
    }
    match g.phase {
        Phase::Title | Phase::Over => {
            if matches!(k.code, KeyCode::Enter) || ch == Some(' ') {
                g.start();
            }
        }
        Phase::Running => match (k.code, ch) {
            (KeyCode::Left, _) | (_, Some('a')) => g.left(),
            (KeyCode::Right, _) | (_, Some('d')) => g.right(),
            (KeyCode::Up, _) | (_, Some('w')) | (_, Some(' ')) => g.jump(),
            (KeyCode::Down, _) | (_, Some('s')) => g.slide(),
            _ => {}
        },
        Phase::Paused => {}
    }
    false
}

fn centre(buf: &mut Buffer, area: Rect, y: u16, s: &str, style: Style) {
    let w = s.chars().count() as u16;
    if y < area.y + area.height && w <= area.width {
        buf.set_string(area.x + (area.width - w) / 2, y, s, style);
    }
}

fn hud(g: &Game, area: Rect, buf: &mut Buffer) {
    let bold = Style::default().add_modifier(Modifier::BOLD);
    let shadow = |s: Style| s.bg(Color::Rgb(0, 0, 0));
    match g.phase {
        Phase::Title => {
            let y = area.y + area.height / 5;
            centre(buf, area, y, " RATTY'S RUNNER ", shadow(bold.fg(AMBER)));
            centre(buf, area, y + 2, " Jump the low, slide under the high, take the cheese ", shadow(Style::default().fg(WHITE)));
            centre(buf, area, y + 3, " Left Right lanes   Up jump   Down slide ", shadow(Style::default().fg(WHITE)));
            if g.best > 0 {
                centre(buf, area, y + 5, &format!(" best {} ", g.best), shadow(Style::default().fg(AMBER)));
            }
            if (g.time * 2.0) as i32 % 2 == 0 {
                centre(buf, area, y + 7, " Space to run ", shadow(bold.fg(WHITE)));
            }
        }
        _ => {
            let hearts: String = (0..LIVES).map(|i| if i < g.lives { '♥' } else { '·' }).collect();
            let line = format!(" {hearts}  cheese {}  {} m  best {} ", g.cheese, g.metres(), g.best);
            buf.set_string(area.x + 1, area.y, &line, shadow(bold.fg(WHITE)));
            if g.phase == Phase::Running && g.time - g.stretch_since < 2.5 {
                centre(buf, area, area.y + 2, &format!(" {} ", STRETCHES[g.stretch].name), shadow(bold.fg(AMBER)));
            }
            if g.phase == Phase::Paused {
                centre(buf, area, area.y + area.height / 3, " PAUSED  P to go on ", shadow(bold.fg(AMBER)));
            }
            if g.phase == Phase::Over {
                let y = area.y + area.height / 4;
                centre(buf, area, y, " THE RUN IS OVER ", shadow(bold.fg(AMBER)));
                centre(buf, area, y + 2, &format!(" {} m and {} cheese: {} ", g.metres(), g.cheese, g.score()), shadow(Style::default().fg(WHITE)));
                if g.new_best {
                    centre(buf, area, y + 3, " A NEW BEST! ", shadow(bold.fg(AMBER)));
                }
                centre(buf, area, y + 5, " Space to run again   Q to quit ", shadow(Style::default().fg(WHITE)));
            }
        }
    }
}
