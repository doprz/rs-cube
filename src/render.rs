use crate::frame::Frame;
use crate::{color, init};

const CUBE_SIZE: f32 = 1.0;
const GRID_LINE_COLOR: &str = color::BLACK;
const K2: f32 = 10.0;

enum Axes {
    AFront,
    ABack,
    BFront,
    BBack,
    CFront,
    CBack,
}

#[derive(Clone, Copy)]
struct Vector3f {
    x: f32,
    y: f32,
    z: f32,
}

impl Vector3f {
    fn mag(&self) -> f32 {
        let x: f32 = self.x;
        let y: f32 = self.y;
        let z: f32 = self.z;

        (x * x + y * y + z * z).sqrt()
    }

    fn norm(&mut self) {
        let x: f32 = self.x;
        let y: f32 = self.y;
        let z: f32 = self.z;

        let mag: f32 = self.mag();
        let oomag: f32 = 1.0 / mag;

        if mag > 0.0 {
            self.x = x * oomag;
            self.y = y * oomag;
            self.z = z * oomag;
        }
    }

    fn dot(&self, vec: &Vector3f) -> f32 {
        self.x * vec.x + self.y * vec.y + self.z * vec.z
    }

    fn rot(&mut self, trig_values: &[f32]) {
        let trig_values = &trig_values[..6];
        let (sin_a, sin_b, sin_c) = (&trig_values[0], &trig_values[2], &trig_values[4]);
        let (cos_a, cos_b, cos_c) = (&trig_values[1], &trig_values[3], &trig_values[5]);

        let x_arg1 = cos_a * sin_b * sin_c - sin_a * cos_c;
        let x_arg2 = cos_a * sin_b * cos_c + sin_a * sin_c;
        let y_arg1 = sin_a * sin_b * sin_c + cos_a * cos_c;
        let y_arg2 = sin_a * sin_b * cos_c - cos_a * sin_c;

        let prev = self.clone();

        self.x = cos_a * cos_b * prev.x + (x_arg1) * prev.y + (x_arg2) * prev.z;
        self.y = sin_a * cos_b * prev.x + (y_arg1) * prev.y + (y_arg2) * prev.z;
        self.z = -prev.x * sin_b + prev.y * cos_b * sin_c + prev.z * cos_b * cos_c;
    }
}

struct AxesLuminance {
    a: (f32, f32),
    b: (f32, f32),
    c: (f32, f32),
}

fn update_buffers(
    i: f32,
    j: f32,
    k: f32,
    width: u16,
    height: u16,
    buffer: &mut [char],
    zbuffer: &mut [f32],
    cbuffer: &mut [&str],
    trig_values: &[f32],
    char_color: bool,
    axes: Axes,
    luminance: f32,
) {
    assert!(zbuffer.len() == buffer.len() && cbuffer.len() == buffer.len() && luminance <= 1.0);
    let trig_values = &trig_values[..6];

    let (sin_a, sin_b, sin_c) = (trig_values[0], trig_values[2], trig_values[4]);
    let (cos_a, cos_b, cos_c) = (trig_values[1], trig_values[3], trig_values[5]);

    let cos_a_sin_b = cos_a * sin_b;
    let sin_a_sin_b = sin_a * sin_b;

    let x: f32 = cos_a * cos_b * j
        + (cos_a_sin_b * sin_c - sin_a * cos_c) * i
        + (cos_a_sin_b * cos_c + sin_a * sin_c) * k;
    let y: f32 = sin_a * cos_b * j
        + (sin_a_sin_b * sin_c + cos_a * cos_c) * i
        + (sin_a_sin_b * cos_c - cos_a * sin_c) * k;
    let z: f32 = -j * sin_b + i * cos_b * sin_c + k * cos_b * cos_c + K2;

    let ooz: f32 = 1.0 / z; // "One over z"

    let k1: f32 = ((width as f32) * K2 * 3.0) / (8.0 * ((3.0_f32).sqrt() * CUBE_SIZE));
    let xp: u32 = (((width as f32) / (2.0)) + (k1 * ooz * x)) as u32;
    let yp: u32 = (((height as f32) / (2.0)) - (k1 * ooz * y)) as u32;

    let index: usize = (xp + yp * width as u32).try_into().unwrap();
    let index_limit: usize = buffer.len();
    let luminance_index: usize = (luminance * 11.0) as usize;

    // Luminance ranges from -1 to +1 for the dot product of the plane normal and light source normalized 3D unit vectors
    // If the luminance > 0, then the plane is facing towards the light source
    // else if luminance < 0, then the plane is facing away from the light source
    // else if luminance = 0, then the plane and the light source are perpendicular
    if index < index_limit && ooz > zbuffer[index] {
        zbuffer[index] = ooz;
        cbuffer[index] = if char_color {
            match axes {
                Axes::AFront => color::YELLOW,
                Axes::ABack => color::WHITE,
                Axes::BFront => color::GREEN,
                Axes::BBack => color::BLUE,
                Axes::CFront => color::BOLD_RED,
                Axes::CBack => color::RED,
            }
        } else {
            GRID_LINE_COLOR
        };
        buffer[index] =
            ".,-~:;=!*#$@".as_bytes()[if luminance > 0.0 { luminance_index } else { 0 }] as char;
    }
}

fn get_axes_luminance(rotated_light_source: &Vector3f, trig_values: &[f32]) -> AxesLuminance {
    // Axis A
    let mut a_surface_normal_front = Vector3f {
        x: 0.0,
        y: 0.0,
        z: CUBE_SIZE,
    };
    let mut a_surface_normal_back = Vector3f {
        x: 0.0,
        y: 0.0,
        z: -CUBE_SIZE,
    };

    a_surface_normal_front.rot(trig_values);
    a_surface_normal_back.rot(trig_values);
    a_surface_normal_front.norm();
    a_surface_normal_back.norm();

    // Axis B
    let mut b_surface_normal_front = Vector3f {
        x: 0.0,
        y: CUBE_SIZE,
        z: 0.0,
    };
    let mut b_surface_normal_back = Vector3f {
        x: 0.0,
        y: -CUBE_SIZE,
        z: 0.0,
    };

    b_surface_normal_front.rot(trig_values);
    b_surface_normal_back.rot(trig_values);
    b_surface_normal_front.norm();
    b_surface_normal_back.norm();

    // Axis C
    let mut c_surface_normal_front = Vector3f {
        x: CUBE_SIZE,
        y: 0.0,
        z: 0.0,
    };
    let mut c_surface_normal_back = Vector3f {
        x: -CUBE_SIZE,
        y: 0.0,
        z: 0.0,
    };

    c_surface_normal_front.rot(trig_values);
    c_surface_normal_back.rot(trig_values);
    c_surface_normal_front.norm();
    c_surface_normal_back.norm();

    AxesLuminance {
        a: (
            a_surface_normal_front.dot(rotated_light_source),
            a_surface_normal_back.dot(rotated_light_source),
        ),
        b: (
            b_surface_normal_front.dot(rotated_light_source),
            b_surface_normal_back.dot(rotated_light_source),
        ),
        c: (
            c_surface_normal_front.dot(rotated_light_source),
            c_surface_normal_back.dot(rotated_light_source),
        ),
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
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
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
        self.a += 0.03;
        self.b += 0.02;
        self.c += 0.01;
    }
}

pub struct Renderer {
    width: u16,
    height: u16,
    points: Vec<init::Point3D>,
    points_color: Vec<bool>,
    points_axis_range: init::PointsAxisRange,
    zbuffer: Vec<f32>,
    light: Vector3f,
}

impl Renderer {
    pub fn new(width: u16, height: u16) -> Self {
        let mut points = Vec::new();
        let mut points_color = Vec::new();
        let mut points_axis_range = init::PointsAxisRange { a: 0, b: 0, c: 0 };
        init::init(
            &mut points,
            &mut points_color,
            &mut points_axis_range,
            3.0 / width as f32,
        );

        let mut light = Vector3f {
            x: 0.0,
            y: 1.0,
            z: -1.0,
        };
        light.norm();

        Self {
            width,
            height,
            points,
            points_color,
            points_axis_range,
            zbuffer: vec![0.0; width as usize * height as usize],
            light,
        }
    }

    /// Draw the cube into `frame`, replacing its contents.
    pub fn render(&mut self, angles: &Angles, frame: &mut Frame) {
        frame.clear();
        self.zbuffer.fill(0.0);

        let (sin_a, cos_a) = angles.a.sin_cos();
        let (sin_b, cos_b) = angles.b.sin_cos();
        let (sin_c, cos_c) = angles.c.sin_cos();
        let trig_values = [sin_a, cos_a, sin_b, cos_b, sin_c, cos_c];
        let axes_luminance = get_axes_luminance(&self.light, &trig_values);

        for index in 0..self.points.len() {
            let point = &self.points[index];
            let color = self.points_color[index];
            let (axes, luminance) = if index < self.points_axis_range.a {
                if index & 1 == 0 {
                    (Axes::AFront, axes_luminance.a.0)
                } else {
                    (Axes::ABack, axes_luminance.a.1)
                }
            } else if index < self.points_axis_range.b {
                if index & 1 == 0 {
                    (Axes::BFront, axes_luminance.b.0)
                } else {
                    (Axes::BBack, axes_luminance.b.1)
                }
            } else {
                if index & 1 == 0 {
                    (Axes::CFront, axes_luminance.c.0)
                } else {
                    (Axes::CBack, axes_luminance.c.1)
                }
            };
            update_buffers(
                point.x,
                point.y,
                point.z,
                self.width,
                self.height,
                &mut frame.glyphs,
                &mut self.zbuffer,
                &mut frame.colors,
                &trig_values,
                color,
                axes,
                luminance,
            );
        }
    }
}
