# Ratty's Runner

A lane runner in the terminal: the Xfce mouse on a curving, hilly road,
drawn as clean lines on black (the default, after the original's look) or
painted in half blocks (V switches). Rust + Ratatui + rodio. Started 2026-11-03 (David: "then
this", after it sat on the slate). Name on purpose after Ratty, like
Ratty's Cube.

## Where it comes from

- ozzyocak's Ratty Runner (github.com/ozzyocak/ratty-runner, MIT, made
  for the Ratty terminal, its 3D mouse only shown there): three lanes,
  jump, slide, coins, low barriers, high gates, pits, three lives. This
  game keeps those rules and is otherwise new code; their notice is in
  `LICENSE-ratty-runner`. Licence MIT, following where it came from
  (David's rule from Ratty's Cube).
- The Xfce mouse: the Xfce logo is LGPL by the Xfce Team (Wikimedia
  Commons, and the Xfce list in 2013). Drawn here from shapes, from behind
  and a little to its right: big ears, round black body with a rim of
  light, long swishing tail, the white eye and worried brow at the side
  of the head, whiskers; it bobs running, stretches jumping, flattens
  sliding with its ears back, blinks when hurt.

## Layout

| File | What |
|---|---|
| `src/track.rs` | the loop of 200-unit segments with curves and heights (eased), four stretches of 300 segments (Meadow Path, Kitchen Counter, Night Lane, Moonlit Drain) with colours, scenery and obstacle names, roadside scenery |
| `src/game.rs` | the run: lanes, jump (0.62 s), slide (0.6 s), obstacles laid ahead as it gets busier, collisions as segments pass, cheese, lives, speed 2600 to 6500 units/s, best score in `~/.local/share/rattys-runner/best`, the autopilot (`--demo`) |
| `src/view.rs` | the road near to far with hills hiding what is behind, sprites far to near clipped by the road, sky, far hills drifting on the bends, stars and moon at night, lamp glow, the mouse |
| `src/lines.rs` | the line look's Braille dot canvas (lines, dashes, hatches, outlined and hidden-line ellipses), blitted with an optional half-block layer over it |
| `src/canvas.rs` | the half-block pixel canvas (the painted look) |
| `src/audio.rs` | synthesised sound (start, lane, jump, slide, cheese, hit, a new stretch, run over) |

- Two looks (0.2.0, David: "the original had a bit more sophistication
  with the clean lines on black"): **lines** (default), after ozzyocak's
  original: the road's edges, lane lines and ties as thin Braille lines on
  near-black with a dim field of dots, tinted per stretch and fading with
  distance; obstacles as crisp shapes in the original's colours (red
  hatched blocks to jump, magenta gates to slide under, blue dashed holes,
  yellow cheese wedges); quiet roadside outlines; the mouse as one
  silhouette (0.2.1, David: the first line-art mouse "looks like a
  hieroglyph"): body, head, ears, feet and tail built up in a dot mask
  (`lines::Mask`) and drawn by their outer edge with a faint texture
  inside, then the inner ear curves and the white eye with its brow
  (`line_mouse`; `MOUSE_PPM=out.ppm cargo test --release mouse_picture --
  --ignored` draws its poses to an image). **Painted**
  (`--painted`, or V): the filled look of 0.1.0, its mouse redrawn in
  0.2.2 (David: "look over the mouse graphics in half-blocks again"; it
  was one dark blob) from the line mouse's shapes, as in the Xfce logo: a
  black silhouette with light lines, body and head outlined apart
  (`Mask::paint`, with a sheen inside the top edge), grey inner ears from
  16 pixels, the white eye with its pupil (one pixel when small), lines
  softer when small; 25% larger than before (`PAINTED_PPM=out.ppm cargo
  test --release painted_mouse_picture -- --ignored` draws it at 10, 16
  and 22 pixels). Both under bars in the
  original's style: label and value pairs above, the keys below, thin
  rules between.
- Score: metres plus 5 per cheese.
- `--from N` starts in stretch N, for trying them out.
- Session logging (`RUST_LOG=rattys_runner=debug`): keys, hits, stretches,
  runs, a snapshot every 500 ms.
- 7 tests (one for the line look): the loop closes level, jumping a log, sliding under and cheese,
  three hits end a run, the autopilot gets past 1,500 m, every stretch
  draws.

## Release

- Tags `vX.Y.Z`; `.github/workflows/release.yml` copied from Ratty's
  Cube's (glibc Linux needing libasound2, macOS, Windows; archives carry
  README.md, LICENSE, LICENSE-ratty-runner).
- Preview `asciiverse/rattys-runner.cast` by `asciiverse/record-preview.sh`:
  the autopilot from the meadow into the kitchen, 40 s at 15 frames a
  second (`--fps`), lines, painted from 13 s, lines again from 27 s
  (6.9 MB); still at 6 s, the line look. Copy it to `hub/site/casts/` after
  re-recording.

## Next

- Pickups (a shield, a cheese magnet), forks in the road
- Music
