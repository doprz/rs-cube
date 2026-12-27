# Architecture

How `rs-cube` v2 draws the cube, and how that differs from v1.

## Overview

```
Angles ──► Renderer ──► Frame ──► Encoder ──► Screen ──► terminal
           (faces)     (cells)   (changes)   (one write)
```

| File | Role |
|---|---|
| `src/main.rs` | Arguments, main loop, frame pacing, `--debug` stats |
| `src/render.rs` | Rotation, projection and drawing of the cube |
| `src/frame.rs` | `Cell` and `Frame`, the grid that is drawn into |
| `src/encode.rs` | Turns the difference between two frames into bytes |
| `src/term.rs` | Terminal size and modes, signals, sleeping |
| `src/ansi.rs`, `src/color.rs` | Escape sequences and colors |

Rendering and encoding do no I/O, so tests and benchmarks can run them without
a terminal.

## Rendering

### v1: point splatting

v1 filled all six faces with a grid of points at startup, spaced `3 / width`
apart. For every frame it rotated and projected each point, then used a
z-buffer to keep the nearest point in each cell.

- The number of points grows with the square of the width: 26,934 at 200×60.
- At least three of the six faces are always hidden, but were still processed.
- Many points landed in the same cell, and all but one were wasted.
- The rotation coefficients were computed again for every point.

### v2: scan conversion

v2 goes the other way: it starts from the cells and works out what each shows.
The work depends on the cells covered, not on a number of points.

**1. Skip hidden faces.** With the cube's center at distance `D` and half its
edge length `h`, a face with unit normal `n` is visible only if
`h + D * n.z < 0`. At most three faces pass. A cube is convex, so its visible
faces never overlap, and no z-buffer is needed.

**2. Turn positions into linear functions.** The ray through a cell has
direction `d = (x, y, 1)`. For a face with edges along `u` and `v`:

```
plane  = h + D * n.z
depth  = n / plane                 depth · d = 1 / (depth of the hit)
across = u - depth * (D * u.z)     position along u = (across · d) / (depth · d)
down   = v - depth * (D * v.z)     position along v = (down · d)   / (depth · d)
```

`depth · d`, `across · d` and `down · d` are all linear in `x`. Along a row,
each is just `start + step * column`.

**3. Find the span of each row.** A cell is on the face if both positions are
within `±h`. Multiplying by `depth · d`, which is positive, gives four linear
inequalities. Solving them yields the first and last column directly, so no
cell outside the face is visited. Only rows between the face's projected
corners are considered. A tolerance of 0.001 cells stops rounding from opening
gaps where faces meet.

**4. Fill the span.** Grid lines are centered on `±1/6` along each edge. That
test is also multiplied through by `depth · d`, so there is no division per
cell. The loop picks one of two precomputed cells, sticker or line, without
needing a branch, which gives the compiler a chance to vectorize it.

Lighting is constant across a face, so it is computed once per face.

### Size and proportions

v1 scaled the cube by terminal width only, so it could be cut off at the top
and bottom, and it looked stretched because cells are taller than wide.

v2 fits the sphere through the cube's corners into 90% of the limiting
dimension, so no rotation can be cut off. It corrects for the cell's aspect
ratio, using the terminal's pixel size if reported and 2:1 otherwise. In small
terminals, grid lines are widened towards one row so that they don't flicker,
up to twice their normal width.

## Frames

v1 kept a 4-byte `char`, a 16-byte `&str` color and a 4-byte depth per cell.
v2 packs a cell into a `u16`: the ASCII glyph in the low byte and the color's
SGR code in the high byte.

- Comparing cells is an integer comparison instead of a string comparison.
- Whole rows and blocks can be compared in bulk.
- Colors need no lookup, as the code is already in the cell.

## Encoding

Both versions send only the cells that changed. v1 moved the cursor to each one
with an absolute position, at 6 or more bytes per cell. v2 reduces both bytes
and time:

- **Skipping:** equal rows are skipped whole, and other rows in blocks of 16.
- **Runs:** printing advances the cursor, so adjacent cells need no movement.
- **Gaps:** up to 4 unchanged cells are printed again if they need no color
  change, as moving over them would take at least as many bytes. Longer gaps
  use a relative movement.
- **Colors:** a color is sent only when it changes. The last one is remembered
  between frames, and blanks never need one.
- **Formatting:** bytes go straight into a reused buffer, without `write!`.

Each frame is a single write, wrapped in synchronized output (`?2026`) so that
terminals that support it never show a partial frame.

## Main loop

| | v1 | v2 |
|---|---|---|
| Order | Render, sleep, write | Render, write, sleep |
| Pacing | Sleep for the rest of the frame | Sleep until a fixed schedule, so errors don't add up |
| Resize | Ignored | Rebuilds everything and redraws |
| Exit | Restores on SIGINT only | Restores on SIGINT, SIGTERM, SIGHUP, SIGQUIT and panic |
| `--debug` | Stores every frame time | Keeps running totals |
| Large terminals | `u16` overflow above 65,535 cells | Sizes computed as `usize` |

Signal handlers only set flags, which the loop checks once per frame. Signals
also interrupt the sleep, so exiting is quick even at low frame rates. The
panic hook restores the terminal because release builds use `panic = "abort"`,
under which destructors don't run.

## Results

Averages over 2,000 frames, v1 → v2:

| Terminal | Render | Encode | Bytes/frame |
|---|---|---|---|
| 80×24 | 27 → 1.3 µs | 8.5 → 1.9 µs | 1,258 → 561 |
| 100×50 | 42 → 3.1 µs | 17 → 6.0 µs | 1,998 → 1,954 |
| 200×60 | 152 → 4.3 µs | 51 → 10 µs | 7,271 → 2,638 |
| 240×100 | 223 → 9.5 µs | 89 → 21 µs | 11,143 → 5,900 |
| 400×200 | 593 → 30 µs | 261 → 63 µs | 30,239 → 17,032 |

The two versions draw cubes of different sizes, so this is not a like-for-like
comparison. v2's cube covers more cells at most sizes, which hides part of the
gain. With the cube size held equal, the new encoder alone cut bytes by 2–4.5×.
The 400×200 "before" figures were measured with v1's overflow fixed.

These come from one machine. Run `cargo bench` for figures from yours.

The release profile (LTO, one codegen unit, `panic = "abort"`, stripping)
shrinks the binary from 1.2 MB to 685 KB, with no measurable change in speed.

### Not done

- **SIMD intrinsics and threads:** at 200×60 a whole frame takes about 30 µs,
  including the write, of the 16.7 ms available at 60 fps.
- **GPU:** the output is text, and there is too little work to offload.

## Tests

- **Ray tracer:** every cell is compared with an independent `f64` ray tracer
  that intersects all six faces, except for cells too close to an edge to call.
- **Border:** the cube never touches the edge of the frame.
- **Terminal emulator:** the encoder's output is replayed and must reproduce
  each frame, for both the animation and random changes.
- **Snapshots:** `tests/snapshots` holds rendered frames as text.
