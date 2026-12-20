<p align="center"><a href="https://asciiverse.sh"><img src="https://asciiverse.sh/img/logo.png" alt="Asciiverse: where text comes alive" width="396"></a></p>

> Part of [Asciiverse](https://asciiverse.sh), a free collection of over 400 terminal games and programs, old and new, installed and launched by one small client, [av](https://asciiverse.sh/get-av.html). To play this one: `av install rattys-runner`

# Ratty's Runner

The Xfce mouse runs a curving, hilly road in your terminal, drawn in
clean lines on black or painted in colour (V switches): over the
meadow path, along the kitchen counter, down the night lane and into the
moonlit drain. Three lanes, and the road only gets faster.

- **Jump** the low things (logs, mousetraps, crates, pipes) and the holes
  (puddles, the sink, potholes, channels)
- **Slide** under the high ones (branches, rolling pins, barriers, pipes)
- **Take the cheese**: each piece is worth 5 metres on your score
- Three lives; your best score is kept

## Keys

- **Left / Right** (A D): change lane
- **Up / Space** (W): jump; **Down** (S): slide
- **P** pause, **M** sound, **V** the look, **R** run again, **Q** or **Esc** quit

`--demo` lets the computer run; `--mute` starts with the sound off;
`--painted` starts in the painted look.

```bash
cargo run --release
RUST_LOG=rattys_runner=debug cargo run --release 2>rattys-runner.log
```

## Credits

- Started from ozzyocak's Ratty Runner (https://github.com/ozzyocak/ratty-runner,
  MIT), made for Orhun Parmaksız's Ratty terminal: its lanes, jumping,
  sliding and lives. Notice in `LICENSE-ratty-runner`.
- The mouse is the Xfce mouse, the Xfce project's mascot (its logo is
  LGPL, by the Xfce Team), drawn here in half blocks.
- The line look follows the original's clean lines on black.
- The road is drawn the old arcade way, as in Jake Gordon's write-ups.
- MIT (`LICENSE`).
