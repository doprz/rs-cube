//! Draws the cube by scan converting its visible faces.
//!
//! The camera sits at the origin looking along +z, with the cube's center at
//! `DISTANCE`. Each cell is a ray from the camera. A cube is convex, so the
//! faces turned towards the camera never overlap and no z-buffer is needed.
use crate::color;
use crate::frame::Frame;
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, TAU};
use std::ops::{Add, Mul, Neg};

/// Half the edge length of the cube.
const HALF: f32 = 0.5;
/// Distance from the camera to the center of the cube.
const DISTANCE: f32 = 10.0;
/// Share of the terminal's limiting dimension that the cube may span.
const FILL: f32 = 0.9;

/// Grid lines run at this distance either side of a face's center.
const GRID_OFFSET: f32 = 1.0 / 6.0;
const GRID_HALF_WIDTH: f32 = 0.04;
/// Widest that grid lines may get to stay visible in small terminals.
const GRID_HALF_WIDTH_MAX: f32 = 0.08;
const GRID_COLOR: &str = color::BLACK;

/// Glyphs from darkest to brightest.
const SHADES: &[u8; 12] = b".,-~:;=!*#$@";
/// Unit vector towards the light: above and behind the camera.
const LIGHT: Vec3 = Vec3(0.0, FRAC_1_SQRT_2, -FRAC_1_SQRT_2);

/// Tolerance, in cells, that stops rounding from opening gaps between faces.
const EDGE_EPSILON: f32 = 1e-3;

#[derive(Clone, Copy, Debug)]
struct Vec3(f32, f32, f32);

impl Vec3 {
    fn dot(self, v: Vec3) -> f32 {
        self.0 * v.0 + self.1 * v.1 + self.2 * v.2
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3(-self.0, -self.1, -self.2)
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, v: Vec3) -> Vec3 {
        Vec3(self.0 + v.0, self.1 + v.1, self.2 + v.2)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Vec3;
    fn mul(self, s: f32) -> Vec3 {
        Vec3(self.0 * s, self.1 * s, self.2 * s)
    }
}

/// Orientation of the cube, in radians.
#[derive(Clone, Copy, Debug)]
pub struct Angles {
    /// Axis facing the screen (z-axis)
    pub a: f32,
    /// Up / Down axis (y-axis)
    pub b: f32,
    /// Left / Right axis (x-axis)
    pub c: f32,
}

impl Default for Angles {
    fn default() -> Self {
        Self {
            a: -FRAC_PI_2,
            b: -FRAC_PI_2,
            c: FRAC_PI_2 + FRAC_PI_4,
        }
    }
}

impl Angles {
    /// Rotate by one animation step.
    pub fn advance(&mut self) {
        // Wrapping keeps the steps from being lost to rounding in long runs.
        self.a = (self.a + 0.03) % TAU;
        self.b = (self.b + 0.02) % TAU;
        self.c = (self.c + 0.01) % TAU;
    }

    /// The cube's own x, y and z axes after rotation.
    fn axes(&self) -> [Vec3; 3] {
        let (sin_a, cos_a) = self.a.sin_cos();
        let (sin_b, cos_b) = self.b.sin_cos();
        let (sin_c, cos_c) = self.c.sin_cos();
        [
            Vec3(cos_a * cos_b, sin_a * cos_b, -sin_b),
            Vec3(
                cos_a * sin_b * sin_c - sin_a * cos_c,
                sin_a * sin_b * sin_c + cos_a * cos_c,
                cos_b * sin_c,
            ),
            Vec3(
                cos_a * sin_b * cos_c + sin_a * sin_c,
                sin_a * sin_b * cos_c - cos_a * sin_c,
                cos_b * cos_c,
            ),
        ]
    }
}

/// A value that varies linearly across the screen, as `v · (x, y, 1)`.
/// Within a row that is `start + step * column`.
#[derive(Clone, Copy)]
struct Linear {
    start: f32,
    step: f32,
}

/// Columns in which every one of `edges` is at least zero.
fn inside(edges: [Linear; 4], width: u16) -> std::ops::Range<usize> {
    let (mut low, mut high) = (0.0_f32, width as f32 - 1.0);
    for Linear { start, step } in edges {
        if step > 0.0 {
            low = low.max(-start / step - EDGE_EPSILON);
        } else if step < 0.0 {
            high = high.min(-start / step + EDGE_EPSILON);
        } else if start < 0.0 {
            return 0..0;
        }
    }
    if low > high {
        return 0..0;
    }
    low.ceil() as usize..high.floor() as usize + 1
}

#[derive(Clone, Copy, Debug)]
pub struct Renderer {
    width: u16,
    height: u16,
    /// Columns and rows per unit of x/z and y/z.
    scale_x: f32,
    scale_y: f32,
    grid_half_width: f32,
}

impl Renderer {
    /// `cell_aspect` is the height of a terminal cell divided by its width.
    pub fn new(width: u16, height: u16, cell_aspect: f32) -> Self {
        // Fit the sphere through the cube's corners, so no rotation clips.
        let radius = HALF * 3.0_f32.sqrt();
        let extent = radius / (DISTANCE * DISTANCE - radius * radius).sqrt();
        let half_rows = (height as f32).min(width as f32 / cell_aspect) / 2.0;
        let scale_y = FILL * half_rows / extent;

        // A line thinner than a row would flicker as it moves between rows.
        let half_row = 0.5 * DISTANCE / scale_y;
        Self {
            width,
            height,
            scale_x: scale_y * cell_aspect,
            scale_y,
            grid_half_width: half_row.clamp(GRID_HALF_WIDTH, GRID_HALF_WIDTH_MAX),
        }
    }

    /// Draw the cube into `frame`, replacing its contents.
    ///
    /// Panics if `frame` is not the size this renderer was made for.
    pub fn render(&self, angles: &Angles, frame: &mut Frame) {
        assert!((frame.width, frame.height) == (self.width, self.height));
        frame.clear();

        let [x, y, z] = angles.axes();
        self.face(z, x, y, color::YELLOW, frame);
        self.face(-z, x, y, color::WHITE, frame);
        self.face(y, z, x, color::GREEN, frame);
        self.face(-y, z, x, color::BLUE, frame);
        self.face(x, y, z, color::BOLD_RED, frame);
        self.face(-x, y, z, color::RED, frame);
    }

    /// Draw the face with the given normal, whose edges run along `u` and `v`.
    fn face(&self, normal: Vec3, u: Vec3, v: Vec3, color: &'static str, frame: &mut Frame) {
        // Distance from the camera to the face's plane; negative if it faces us.
        let plane = HALF + DISTANCE * normal.2;
        if plane >= 0.0 {
            return;
        }

        let luminance = normal.dot(LIGHT).clamp(0.0, 1.0);
        let glyph = SHADES[(luminance * 11.0) as usize] as char;

        // A ray `d` meets the plane at depth `1 / (depth · d)`, where its
        // position along `u` is `(across · d) / (depth · d)`, likewise for `v`.
        let depth = normal * (1.0 / plane);
        let across = u + depth * (-DISTANCE * u.2);
        let down = v + depth * (-DISTANCE * v.2);

        for row in self.rows(normal, u, v) {
            let ray_y = (self.height as f32 / 2.0 - (row as f32 + 0.5)) / self.scale_y;
            let ray_x = (0.5 - self.width as f32 / 2.0) / self.scale_x;
            let along_row = |v: Vec3| Linear {
                start: v.dot(Vec3(ray_x, ray_y, 1.0)),
                step: v.0 / self.scale_x,
            };

            let columns = inside(
                [
                    along_row(depth * HALF + across),
                    along_row(depth * HALF + -across),
                    along_row(depth * HALF + down),
                    along_row(depth * HALF + -down),
                ],
                self.width,
            );

            let (depth, across, down) = (along_row(depth), along_row(across), along_row(down));
            let first = columns.start;
            let start = row * self.width as usize;
            let cells = start + first..start + columns.end;
            frame.glyphs[cells.clone()].fill(glyph);
            for (i, cell) in frame.colors[cells].iter_mut().enumerate() {
                let column = (first + i) as f32;
                let at = |l: Linear| l.start + l.step * column;
                // Compare positions scaled by `depth` to avoid dividing.
                let offset = GRID_OFFSET * at(depth);
                let width = self.grid_half_width * at(depth);
                let on_grid = ((at(across).abs() - offset).abs() < width)
                    | ((at(down).abs() - offset).abs() < width);
                *cell = if on_grid { GRID_COLOR } else { color };
            }
        }
    }

    /// Rows that a face may touch, from the projection of its corners.
    fn rows(&self, normal: Vec3, u: Vec3, v: Vec3) -> std::ops::Range<usize> {
        let (mut top, mut bottom) = (f32::MAX, f32::MIN);
        for (su, sv) in [(HALF, HALF), (HALF, -HALF), (-HALF, HALF), (-HALF, -HALF)] {
            let corner = normal * HALF + u * su + v * sv;
            let y = self.height as f32 / 2.0 - self.scale_y * corner.1 / (corner.2 + DISTANCE);
            top = top.min(y);
            bottom = bottom.max(y);
        }
        // Float to integer casts saturate, so `top` cannot wrap below zero.
        top as usize..(bottom.ceil() as usize).min(self.height as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(u16, u16, f32); 7] = [
        (80, 24, 2.0),
        (200, 60, 2.0),
        (30, 90, 2.1),
        (101, 51, 1.0),
        (400, 200, 1.8),
        (7, 3, 2.0),
        (1, 1, 2.0),
    ];

    /// Face hit by the ray through a cell, found by intersecting all planes in
    /// `f64`, or `None` if it is too close to an edge or grid line to call.
    fn trace(r: &Renderer, axes: &[Vec3; 3], column: u16, row: u16) -> Option<&'static str> {
        let colors = [
            [color::RED, color::BOLD_RED],
            [color::BLUE, color::GREEN],
            [color::WHITE, color::YELLOW],
        ];
        let d = [
            (column as f64 + 0.5 - r.width as f64 / 2.0) / r.scale_x as f64,
            (r.height as f64 / 2.0 - row as f64 - 0.5) / r.scale_y as f64,
            1.0,
        ];
        // Ray origin and direction in the cube's own coordinates.
        let dir = axes.map(|a| a.0 as f64 * d[0] + a.1 as f64 * d[1] + a.2 as f64);
        let origin = axes.map(|a| -(DISTANCE as f64) * a.2 as f64);

        let mut nearest = (f64::MAX, color::RESET);
        for axis in 0..3 {
            for side in 0..2 {
                let t = (side as f64 - 0.5 - origin[axis]) / dir[axis];
                let [p, q] =
                    [(axis + 1) % 3, (axis + 2) % 3].map(|i| (origin[i] + t * dir[i]).abs());
                let edge = p.max(q) - 0.5;
                let grid = [p, q].map(|p| (p - 1.0 / 6.0).abs() - r.grid_half_width as f64);
                if edge.abs() < 1e-3 {
                    return None;
                }
                if edge < 0.0 && t < nearest.0 {
                    let line = grid[0].min(grid[1]);
                    if line.abs() < 1e-3 {
                        return None;
                    }
                    nearest = (
                        t,
                        if line < 0.0 {
                            GRID_COLOR
                        } else {
                            colors[axis][side]
                        },
                    );
                }
            }
        }
        Some(nearest.1)
    }

    #[test]
    fn matches_ray_tracer() {
        for (width, height, aspect) in SIZES {
            let renderer = Renderer::new(width, height, aspect);
            let mut frame = Frame::new(width, height);
            let mut angles = Angles::default();
            let (mut checked, mut skipped) = (0, 0);
            for _ in 0..20 {
                (0..31).for_each(|_| angles.advance());
                renderer.render(&angles, &mut frame);
                let axes = angles.axes();
                for (i, actual) in frame.colors.iter().enumerate() {
                    let row = (i / width as usize) as u16;
                    let column = (i % width as usize) as u16;
                    match trace(&renderer, &axes, column, row) {
                        Some(expected) => {
                            checked += 1;
                            assert_eq!(*actual, expected, "{column},{row} {angles:?}");
                        }
                        None => skipped += 1,
                    }
                }
            }
            assert!(skipped * 20 < checked, "{skipped} of {checked} skipped");
        }
    }

    #[test]
    fn never_reaches_the_border() {
        for (width, height, aspect) in SIZES.into_iter().filter(|s| s.1 > 20) {
            let renderer = Renderer::new(width, height, aspect);
            let mut frame = Frame::new(width, height);
            let mut angles = Angles::default();
            for _ in 0..2_000 {
                angles.advance();
                renderer.render(&angles, &mut frame);
                let mut rows = frame.glyphs.chunks(width as usize);
                assert!(rows.next().unwrap().iter().all(|&c| c == ' '));
                assert!(rows.next_back().unwrap().iter().all(|&c| c == ' '));
                assert!(rows.all(|r| r[0] == ' ' && r[r.len() - 1] == ' '));
            }
        }
    }
}
