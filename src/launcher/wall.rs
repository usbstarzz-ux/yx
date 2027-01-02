use super::art::{bounce, ease};
#[cfg(test)]
use super::art::{NAME, THICK};

pub const STEP: f64 = 5.0;

type Vector = [f64; 3];

pub const HEAP: [[f64; 3]; 10] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0],
    [2.0, 0.0, 0.0],
    [0.0, 0.0, 2.0],
    [1.0, 0.0, 1.0],
    [0.0, 1.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 1.0],
    [0.0, 2.0, 0.0],
];

fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn mul(a: Vector, by: f64) -> Vector {
    a.map(|value| value * by)
}

fn sum(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn turned(vector: Vector, i: usize, j: usize, by: f64) -> Vector {
    let (sin, cos) = by.sin_cos();
    let mut result = vector;
    result[i] = vector[i] * cos - vector[j] * sin;
    result[j] = vector[i] * sin + vector[j] * cos;
    result
}

struct Block {
    at: Vector,
    axes: [Vector; 3],
    half: f64,
    shine: f64,
}

#[derive(Clone, Copy, Default)]
pub struct Mood {
    pub time: f64,
    pub x: f64,
    pub y: f64,
    pub open: f64,
    pub spin: f64,
}

pub struct Wall {
    pub width: usize,
    pub height: usize,
    pub lamps: Vec<f32>,
    blocks: Vec<Block>,
    near: Vec<f32>,
    light: Vec<f32>,
}

impl Wall {
    pub fn new(width: usize, height: usize) -> Wall {
        Wall {
            width,
            height,
            lamps: vec![0.0; width * height],
            blocks: Vec::with_capacity(HEAP.len() + 9),
            near: vec![0.0; width * height * 4],
            light: vec![0.0; width * height * 4],
        }
    }

    fn raster(&mut self, eye: [Vector; 3], mid: (f64, f64), zoom: f64) {
        const SUN: Vector = [-0.52, 0.74, -0.43];
        for block in &self.blocks {
            let center = eye.map(|ray| dot(block.at, ray));
            let ray = eye.map(|ray| {
                [
                    dot(ray, block.axes[0]),
                    dot(ray, block.axes[1]),
                    dot(ray, block.axes[2]),
                ]
            });
            let far = block.half * 1.7321;
            let face: [f64; 3] = std::array::from_fn(|i| {
                let normal = mul(block.axes[i], -ray[2][i].signum());
                (dot(
                    [
                        dot(normal, eye[0]),
                        dot(normal, eye[1]),
                        dot(normal, eye[2]),
                    ],
                    SUN,
                ))
                .max(0.0)
                .powf(1.5)
                    * 0.97
                    + 0.05
            });
            let span = |at: f64, size: usize| {
                (
                    (at - far * zoom).floor().max(0.0) as usize,
                    ((at + far * zoom).ceil() + 1.0).clamp(0.0, size as f64) as usize,
                )
            };
            let (x, y) = (mid.0 + center[0] * zoom, mid.1 - center[1] * zoom);
            let ((x0, x1), (y0, y1)) = (span(x, self.width), span(y, self.height));
            for row in y0..y1 {
                for col in x0..x1 {
                    for sample in 0..4 {
                        let (dx, dy) = (
                            (col as f64 + (sample % 2) as f64 * 0.5 + 0.25 - x) / zoom,
                            (y - row as f64 - (sample / 2) as f64 * 0.5 - 0.25) / zoom,
                        );
                        let start = sum(mul(ray[0], dx), mul(ray[1], dy));
                        let (mut enter, mut leave, mut side) = (f64::MIN, f64::MAX, 0);
                        for i in 0..3 {
                            if ray[2][i].abs() < 1e-9 {
                                if start[i].abs() > block.half {
                                    leave = f64::MIN;
                                }
                                continue;
                            }
                            let (near, far) = (
                                (-block.half * ray[2][i].signum() - start[i]) / ray[2][i],
                                (block.half * ray[2][i].signum() - start[i]) / ray[2][i],
                            );
                            if near > enter {
                                (enter, side) = (near, i);
                            }
                            leave = leave.min(far);
                        }
                        let i = (row * self.width + col) * 4 + sample;
                        let far = (center[2] + enter) as f32;
                        if enter > leave || far >= self.near[i] {
                            continue;
                        }
                        self.near[i] = far;

                        let point = sum(start, mul(ray[2], enter));
                        let edge = (0..3)
                            .filter(|i| *i != side)
                            .map(|i| block.half - point[i].abs())
                            .fold(1.0, f64::min);
                        self.light[i] = (face[side] * block.shine * (edge / 0.07).min(1.0)) as f32;
                    }
                }
            }
        }
    }

    pub fn draw(&mut self, mood: &Mood, at: (f64, f64), zoom: f64) {
        self.near.fill(f32::MAX);
        self.light.fill(0.0);
        let one = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        self.blocks.clear();
        let (yaw, pitch) = (
            std::f64::consts::FRAC_PI_4
                + mood.x * 0.45
                + (mood.time * 0.35).sin() * 0.12
                + mood.spin,
            0.6 + mood.y * 0.16,
        );
        let eye = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
            .map(|axis| turned(turned(axis, 1, 2, pitch), 0, 2, yaw));

        const MID: Vector = [0.55, 0.75, 0.55];
        for (i, place) in HEAP.iter().enumerate() {
            let time = (mood.time - i as f64 * 0.045) / 0.5;
            if time <= 0.0 {
                continue;
            }
            let height = (1.0 - bounce(time)) * 7.0;
            let away = sum(*place, mul(MID, -1.0));
            let away = [away[0], away[1], -away[2]];
            let float = (mood.time * 1.7 + i as f64 * 1.9).sin() * 0.1 * mood.open;
            let angle = i as f64 * 2.4;
            let axes = one.map(|axis| {
                turned(
                    turned(axis, 0, 1, mood.open * 0.35 * angle.sin()),
                    0,
                    2,
                    mood.open * 0.5 * angle.cos(),
                )
            });
            self.blocks.push(Block {
                at: sum(
                    mul(away, 1.0 + mood.open * 0.62),
                    [0.0, height + float, 0.0],
                ),
                axes,
                half: 0.5,
                shine: 1.0,
            });
        }

        for i in 0..9 {
            let seed = i as f64;
            let (angle, radius) = (seed * 2.399 + 0.6, 3.1 + (seed * 0.77).sin().abs() * 2.2);
            let fall = (mood.time * (0.10 + 0.012 * (i % 4) as f64) + seed * 0.37).fract();
            let axes = one.map(|axis| {
                turned(
                    turned(axis, 0, 1, mood.time * 0.5 + seed),
                    1,
                    2,
                    mood.time * 0.37 + seed * 2.0,
                )
            });
            let seen =
                ease(mood.time / 1.2) * (fall * 6.0).min(1.0) * ((1.0 - fall) * 6.0).min(1.0);
            self.blocks.push(Block {
                at: sum(
                    [
                        radius * angle.cos(),
                        5.5 - 11.0 * fall,
                        radius * angle.sin(),
                    ],
                    mul(eye[2], 20.0),
                ),
                axes,
                half: 0.17 + 0.05 * (i % 3) as f64,
                shine: 0.5 * seen,
            });
        }
        self.raster(eye, at, zoom);
        for (lamp, samples) in self.lamps.iter_mut().zip(self.light.chunks_exact(4)) {
            *lamp = samples.iter().sum::<f32>() / 4.0;
        }
    }

    #[cfg(test)]
    pub fn name(&mut self, x: f64, y: f64, size: f64, on: f64) {
        for row in 0..self.height {
            for col in 0..self.width {
                let point = ((col as f64 + 0.5 - x) / size, (row as f64 + 0.5 - y) / size);
                if !(-0.3..2.5).contains(&point.0) || !(-0.3..1.8).contains(&point.1) {
                    continue;
                }
                let distance = NAME
                    .iter()
                    .map(|[x0, y0, x1, y1]| {
                        let (dx, dy) = (x1 - x0, y1 - y0);
                        let along = (((point.0 - x0) * dx + (point.1 - y0) * dy)
                            / (dx * dx + dy * dy))
                            .clamp(0.0, 1.0);
                        (point.0 - x0 - dx * along).hypot(point.1 - y0 - dy * along)
                    })
                    .fold(f64::MAX, f64::min);
                let light = ((THICK / 2.0 - distance) * size + 0.5).clamp(0.0, 1.0)
                    * ((on - point.0 * size) / 3.0).clamp(0.0, 1.0);
                let lamp = &mut self.lamps[row * self.width + col];
                *lamp = lamp.max(light as f32);
            }
        }
    }

    pub fn write(&mut self, x: i32, y: i32, text: &str) {
        for (i, digit) in text.chars().enumerate() {
            for (line, bits) in letter(digit).iter().enumerate() {
                for bit in 0..5 {
                    let (column, row) = (i as i32 * 7 + bit, y + line as i32);
                    if bits >> (4 - bit) & 1 != 0
                        && (0..self.width as i32).contains(&(x + column))
                        && (0..self.height as i32).contains(&row)
                    {
                        self.lamps[row as usize * self.width + (x + column) as usize] = 1.0;
                    }
                }
            }
        }
    }
}

pub fn letter(letter: char) -> [u8; 7] {
    match letter {
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [31, 2, 4, 2, 1, 17, 14],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        '%' => [24, 25, 2, 4, 8, 19, 3],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heap_and_letters() {
        let mut wall = Wall::new(80, 86);
        let lit = |wall: &Wall, rows: std::ops::Range<usize>| {
            wall.lamps[rows.start * 80..rows.end * 80]
                .iter()
                .filter(|lamp| **lamp > 0.5)
                .count()
        };
        let mut mood = Mood::default();
        wall.draw(&mood, (40.0, 45.0), 13.0);
        assert_eq!(lit(&wall, 0..86), 0);

        mood.time = 2.0;
        wall.draw(&mood, (40.0, 45.0), 13.0);
        let count = lit(&wall, 15..70);
        assert!(
            count > 300 && lit(&wall, 0..10) == 0 && lit(&wall, 75..86) == 0,
            "{count}"
        );
        let before = wall.lamps.clone();
        mood.open = 1.0;
        wall.draw(&mood, (40.0, 45.0), 13.0);
        assert_ne!(before, wall.lamps);
        wall.lamps.fill(0.0);
        wall.write(-3, 80, "0%");
        let count = lit(&wall, 80..86);
        assert!(count > 5);
        wall.write(79, 0, "8");
        wall.lamps.fill(0.0);
        wall.name(20.0, 20.0, 12.0, -1.0);
        assert_eq!(lit(&wall, 0..86), 0);
        wall.name(20.0, 20.0, 12.0, 99.0);
        let count = lit(&wall, 18..40);
        assert!(
            count > 90 && count < 260 && lit(&wall, 0..18) == 0 && lit(&wall, 40..86) == 0,
            "{count}"
        );
        assert!("0123456789%FPSLOWGU"
            .chars()
            .all(|digit| letter(digit) != [0; 7]));
    }
}
