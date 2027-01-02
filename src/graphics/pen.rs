use std::sync::OnceLock;

use super::codec::Pic;
use super::draw::{Canvas, Path, Rgba, State, Step};
use super::{font, Matrix, Point, Rect};

pub const BACK: Rgba = gray(0.0);
pub const DARK: Rgba = gray(0.055);
pub const LINE: Rgba = gray(0.16);
pub const SOFT: Rgba = gray(0.58);
pub const TEXT: Rgba = gray(0.94);
pub const FULL: Rgba = gray(1.0);

pub const fn gray(level: f64) -> Rgba {
    [level, level, level, 1.0]
}

pub fn mix(from: Rgba, to: Rgba, part: f64) -> Rgba {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part)
}

const FONT: &str = "sans-serif";
const SAMPLE: &str = "Open Play links from the website";
const PLAIN_SAMPLE_WIDTH: f64 = 14.62;
const BOLD_SAMPLE_WIDTH: f64 = 15.73;

fn shrink_wide_letters(bold: bool) -> f64 {
    static SHARES: [OnceLock<f64>; 2] = [OnceLock::new(), OnceLock::new()];
    *SHARES[bold as usize].get_or_init(|| {
        let size = 100.0;
        let planned = if bold {
            BOLD_SAMPLE_WIDTH
        } else {
            PLAIN_SAMPLE_WIDTH
        } * size;
        let width = font::width(FONT, bold, size, SAMPLE);
        if width > planned {
            planned / width
        } else {
            1.0
        }
    })
}

pub struct Pen<'a> {
    canvas: &'a Canvas,
    pub state: State,
    scale: f64,
    corner: Point,
}

impl<'a> Pen<'a> {
    pub fn new(canvas: &'a Canvas, scale: f64) -> Pen<'a> {
        Pen::inside(canvas, State::default(), scale, Point { x: 0.0, y: 0.0 })
    }

    pub fn inside(canvas: &'a Canvas, mut state: State, scale: f64, corner: Point) -> Pen<'a> {
        state.matrix = Matrix {
            x: corner.x,
            y: corner.y,
            ..Matrix::scaled(scale, scale)
        };
        Pen {
            canvas,
            state,
            scale,
            corner,
        }
    }

    pub fn fill(&mut self, rect: Rect, round: f64, color: Rgba) {
        self.state.fill = color;
        self.state.fill(self.canvas, &Path::rounded(rect, round));
    }

    pub fn shape(&mut self, path: &Path, color: Rgba) {
        self.state.fill = color;
        self.state.fill(self.canvas, path);
    }

    pub fn ring(&mut self, rect: Rect, round: f64, width: f64, color: Rgba) {
        self.state.stroke = color;
        self.state.width = width;
        self.state.stroke(self.canvas, &Path::rounded(rect, round));
    }

    pub fn line(&mut self, from: Point, to: Point, width: f64, color: Rgba) {
        self.state.stroke = color;
        self.state.width = width;
        self.state
            .stroke(self.canvas, &Path(vec![Step::Move(from), Step::Line(to)]));
    }

    pub fn clip(&mut self, path: &Path) {
        let canvas = self.canvas;
        self.state.clip(canvas, path);
    }

    pub fn pixels(&self, length: f64) -> i32 {
        (length * self.scale).round().max(1.0) as i32
    }

    pub fn picture(&mut self, place: Rect, round: f64, picture: &Pic) {
        let before = self.state.clip.clone();
        self.clip(&Path::rounded(place, round));
        let (wide, high) = (picture.w, picture.h);
        self.state
            .image(self.canvas, &picture.pixels, wide, high, place, false);
        self.state.clip = before;
    }

    fn letters(&self, size: f64, bold: bool) -> f64 {
        size * self.scale * shrink_wide_letters(bold)
    }

    pub fn width(&self, size: f64, bold: bool, text: &str) -> f64 {
        font::width(FONT, bold, self.letters(size, bold), text) / self.scale
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(&self, x: f64, y: f64, at: f64, size: f64, bold: bool, text: &str, color: Rgba) {
        let x = x - self.width(size, bold, text) * at;
        font::draw(
            &self.state,
            self.canvas,
            FONT,
            bold,
            self.letters(size, bold),
            text,
            self.corner.x + x * self.scale,
            self.corner.y + y * self.scale,
            color,
        );
    }

    pub fn fitted(&self, size: f64, bold: bool, text: &str, most: f64) -> String {
        if self.width(size, bold, text) <= most {
            return text.into();
        }
        let mut letters: Vec<char> = text.chars().collect();
        while !letters.is_empty() {
            letters.pop();
            let shorter = letters.iter().collect::<String>().trim_end().to_string() + "…";
            if self.width(size, bold, &shorter) <= most {
                return shorter;
            }
        }
        String::new()
    }

    pub fn wrapped(&self, size: f64, text: &str, most: f64) -> Vec<String> {
        self.lines(size, false, text, most)
    }

    pub fn lines(&self, size: f64, bold: bool, text: &str, most: f64) -> Vec<String> {
        let size = self.letters(size, bold);
        font::wrap(FONT, bold, size, text, most * self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_never_wider_than_planned() {
        for (bold, planned) in [(false, PLAIN_SAMPLE_WIDTH), (true, BOLD_SAMPLE_WIDTH)] {
            let size = 100.0 * shrink_wide_letters(bold);
            let width = font::width(FONT, bold, size, SAMPLE);
            assert!(width <= planned * 100.0 + 1.0, "{width}");
        }
    }
}
