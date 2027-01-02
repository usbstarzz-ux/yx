mod graph;
mod pages;
mod paint;
#[cfg(test)]
mod pictures;

use std::f64::consts::TAU;
use std::fmt::Write as _;

use self::pages::Shown;
use self::paint::{spot_at, Painter, TOP_BAR};
use super::art::{draw_heap, draw_name};
use super::board::{Act, Board, View};
use super::system::{pane, state};
use super::tips::State;
use super::wall::{Mood, Wall, STEP};
use crate::graphics::draw::{Canvas, Path};
use crate::graphics::pen::{mix, Pen, BACK, DARK, FULL, LINE, SOFT, TEXT};
use crate::graphics::{Point, Rect};
use crate::words::say;

const WIDTH: f64 = 920.0;
const HEIGHT: f64 = 580.0;
const RAIL: f64 = 190.0;
const WIDEST_PAGE: f64 = 700.0;
const MARGIN: f64 = 36.0;
const TOP: f64 = 24.0;
const WALL_HEIGHT: f64 = 290.0;
const LOGO: f64 = if cfg!(target_os = "macos") {
    36.0
} else {
    16.0
};

const SECONDS_UNTIL_REST: f64 = 4.0;
const ON_MACOS: bool = cfg!(target_os = "macos");

mod key {
    pub const RETURN: u16 = 0x24;
    pub const TAB: u16 = 0x30;
    pub const SPACE: u16 = 0x31;
    pub const ESCAPE: u16 = 0x35;
    pub const ENTER: u16 = 0x4c;
    pub const HOME: u16 = 0x73;
    pub const PAGE_UP: u16 = 0x74;
    pub const END: u16 = 0x77;
    pub const PAGE_DOWN: u16 = 0x79;
    pub const LEFT: u16 = 0x7b;
    pub const RIGHT: u16 = 0x7c;
    pub const DOWN: u16 = 0x7d;
    pub const UP: u16 = 0x7e;
    pub const NUMBERS: [u16; 5] = [0x12, 0x13, 0x14, 0x15, 0x17];
}

pub enum Input {
    Close,
    Redraw,
    Leave,
    Move(f64, f64),
    Button(bool, f64, f64),
    Wheel(f64),
    Key(u16, bool),
    #[cfg(target_os = "macos")]
    Link(String),
}

#[derive(Clone, Copy)]
pub struct Size {
    pub wide: i32,
    pub high: i32,
    pub scale: f64,
}

impl Size {
    fn in_points(self) -> (f64, f64) {
        (self.wide as f64 / self.scale, self.high as f64 / self.scale)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Play,
    Graphics,
    Speed,
    Online,
    System,
}

const TABS: [Tab; 5] = [
    Tab::Play,
    Tab::Graphics,
    Tab::Speed,
    Tab::Online,
    Tab::System,
];

impl Tab {
    fn index(self) -> usize {
        TABS.iter().position(|tab| *tab == self).unwrap_or(0)
    }

    fn label(self) -> String {
        match self {
            Tab::Play => say!("Play"),
            Tab::Graphics => say!("Graphics"),
            Tab::Speed => say!("Speed"),
            Tab::Online => say!("Online"),
            Tab::System => say!("System"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Tab(Tab),
    Do(Act),
    Game(usize),
    Close,
}

impl Spot {
    pub const PLAY: Spot = Spot::Do(Act::Play);
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}

fn grown(r: Rect, by: f64) -> Rect {
    rect(r.x - by, r.y - by, r.w + 2.0 * by, r.h + 2.0 * by)
}

fn contains(r: Rect, x: f64, y: f64) -> bool {
    x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h
}

fn grey(level: f64) -> u32 {
    0xff00_0000 | (level * 255.0).round() as u32 * 0x01_0101
}

fn page_place(width: f64) -> (f64, f64) {
    let room = width - RAIL;
    let wide = (room - 2.0 * MARGIN).clamp(200.0, WIDEST_PAGE);
    (RAIL + ((room - wide) / 2.0).max(MARGIN), wide)
}

fn cross_place(width: f64) -> Rect {
    rect(width - 46.0, 14.0, 32.0, 32.0)
}

struct Window {
    board: &'static Board,
    shown: Shown,
    state: State,
    tab: Tab,
    places: Vec<(Spot, Rect)>,
    page_places: Vec<(Spot, Rect)>,
    hovered: Option<Spot>,
    pressed: Option<Spot>,
    focused: Option<Spot>,
    mouse: Option<(f64, f64)>,
    last_input: f64,

    still: bool,
    mood: Mood,
    pace: f64,
    push: f64,
    turn: f64,
    marker: f64,
    entered: f64,
    scroll: f64,
    scrolled: f64,
    longest_scroll: f64,
    last_frame: f64,
    next_frame: f64,

    dirty: bool,
    pixels: Vec<u32>,
    wall: Wall,
    lit: Vec<u8>,
    shares: Vec<f64>,
    shares_width: f64,
    percent: String,
}

impl Window {
    fn new(board: &'static Board) -> Window {
        let now = pane::now();
        let state = state::look();
        Window {
            board,
            shown: Shown::of(board, &state),
            state,
            tab: Tab::Play,
            places: vec![],
            page_places: vec![],
            hovered: None,
            pressed: None,
            focused: None,
            mouse: None,
            last_input: now,
            still: std::env::var_os("YX_STILL").is_some(),
            mood: Mood::default(),
            pace: 1.0,
            push: 0.0,
            turn: 0.0,
            marker: 0.0,
            entered: 1.0,
            scroll: 0.0,
            scrolled: 0.0,
            longest_scroll: 0.0,
            last_frame: now,
            next_frame: now,
            dirty: true,
            pixels: vec![],
            wall: Wall::new(0, 0),
            lit: vec![],
            shares: vec![],
            shares_width: 0.0,
            percent: String::new(),
        }
    }

    fn refresh(&mut self) {
        self.shown = Shown::of(self.board, &self.state);
        self.dirty = true;
    }

    fn awake(&self) -> bool {
        let quiet = pane::now() - self.last_input;
        let playing = self.shown.view == View::Playing;
        self.shown.is_busy() || !playing && quiet < SECONDS_UNTIL_REST
    }

    fn animating(&self) -> bool {
        self.marker != self.tab.index() as f64 || self.entered < 1.0 || self.scrolled != self.scroll
    }

    fn moves(&self) -> bool {
        if self.still {
            return false;
        }
        if self.animating() {
            return true;
        }
        let quiet = pane::now() - self.last_input;
        self.tab == Tab::Play && (self.awake() || self.pace > 0.004 || quiet < 2.0)
    }

    fn slide(&mut self, passed: f64) {
        let mut slides = false;
        let still = self.still;
        let mut approach = |value: &mut f64, goal: f64, speed: f64, close: f64| {
            if *value == goal {
                return;
            }
            *value += (goal - *value) * (1.0 - (-passed * speed).exp());
            if still || (goal - *value).abs() < close {
                *value = goal;
            }
            slides = true;
        };
        approach(&mut self.marker, self.tab.index() as f64, 18.0, 0.004);
        approach(&mut self.entered, 1.0, 16.0, 0.01);
        self.scroll = self.scroll.clamp(0.0, self.longest_scroll);
        approach(&mut self.scrolled, self.scroll, 20.0, 0.4);
        self.dirty |= slides;
    }

    fn animate(&mut self, width: f64, height: f64) {
        let now = pane::now();
        let passed = (now - self.last_frame).clamp(0.0, 0.05);
        self.last_frame = now;
        self.slide(passed);
        if self.still {
            self.mood.time = 9.0;
            return;
        }
        if self.tab != Tab::Play {
            return;
        }
        let approach = |value: &mut f64, goal: f64, speed: f64| {
            *value += (goal - *value) * (1.0 - (-passed * speed).exp());
        };

        let (busy, awake) = (self.shown.is_busy(), self.awake());
        let mood = &mut self.mood;
        approach(&mut self.pace, if awake { 1.0 } else { 0.0 }, 3.0);
        mood.time += passed * self.pace;

        let (x, y) = self.mouse.map_or((0.0, 0.0), |(x, y)| {
            (x / width * 2.0 - 1.0, y / height * 2.0 - 1.0)
        });
        approach(&mut mood.x, x, 5.0);
        approach(&mut mood.y, y, 5.0);

        let play = Some(Spot::PLAY);
        let open = if busy {
            0.75
        } else if self.pressed == play {
            -0.08
        } else if self.hovered == play || self.focused == play {
            0.5
        } else {
            0.0
        };
        self.push += ((open - mood.open) * 190.0 - self.push * 16.0) * passed;
        mood.open += self.push * passed;

        approach(&mut self.turn, if busy { 2.6 } else { 0.0 }, 2.0);
        mood.spin += self.turn * passed;
        if !busy {
            let upright = (mood.spin / TAU).round() * TAU;
            approach(&mut mood.spin, upright, 2.5);
        }
    }

    fn draw(&mut self) -> bool {
        let Some(size) = pane::size().filter(|size| size.wide > 0 && size.high > 0) else {
            self.last_frame = pane::now();
            return true;
        };
        let (width, height) = size.in_points();
        let changed = std::mem::take(&mut self.dirty);
        self.animate(width, height);
        let whole = changed || std::mem::take(&mut self.dirty);
        self.paint(size, whole);
        if let Some(spot) = self.focused {
            if !self.places.iter().any(|(found, _)| *found == spot) {
                self.focused = None;
            }
        }
        let hovered = self.mouse.and_then(|(x, y)| spot_at(&self.places, x, y));
        if hovered != self.hovered {
            self.hovered = hovered;
            pane::show_hand(hovered.is_some_and(|spot| !matches!(spot, Spot::Game(_))));
            self.dirty = true;
        }
        let shown = pane::show(&self.pixels, size);
        self.dirty |= !shown;
        shown
    }

    fn paint(&mut self, size: Size, whole: bool) {
        let (width, height) = size.in_points();
        let (wide, high) = (size.wide, size.high);
        let columns = ((width - RAIL) / STEP).ceil().max(1.0) as usize;
        let rows = (WALL_HEIGHT / STEP) as usize;
        if self.wall.width != columns {
            self.wall = Wall::new(columns, rows);
        }

        let mut pixels = std::mem::take(&mut self.pixels);
        let count = (wide * high) as usize;
        if whole || pixels.len() != count {
            pixels.clear();
            pixels.resize(count, grey(BACK[0]));
            self.lit.clear();
            self.lit.resize(columns * rows, 255);
            let canvas = Canvas::on_pixels(&mut pixels, wide, high);
            let mut pen = Pen::new(&canvas, size.scale);
            self.draw_page(&mut pen, width, height);
            drop(pen);
            drop(canvas);
            self.fade_in(&mut pixels, size);
            let canvas = Canvas::on_pixels(&mut pixels, wide, high);
            let mut pen = Pen::new(&canvas, size.scale);
            self.draw_rail(&mut pen, width, height);
        }
        if self.tab == Tab::Play {
            self.draw_wall(&mut pixels, (wide as usize, high as usize), size.scale);
        }
        self.pixels = pixels;
    }

    fn fade_in(&self, pixels: &mut [u32], size: Size) {
        if self.entered >= 1.0 {
            return;
        }
        let back = (BACK[0] * 255.0).round();
        let shades: [u32; 256] = std::array::from_fn(|level| {
            let level = back + (level as f64 - back) * self.entered;
            0xff00_0000 | level.round() as u32 * 0x01_0101
        });
        for pixel in pixels.iter_mut().take((size.wide * size.high) as usize) {
            *pixel = shades[(*pixel & 255) as usize];
        }
    }

    fn painter<'pen, 'canvas>(
        &self,
        pen: &'pen mut Pen<'canvas>,
        x: f64,
        wide: f64,
        seen: Rect,
        places: Vec<(Spot, Rect)>,
    ) -> Painter<'pen, 'canvas> {
        Painter {
            pen,
            x,
            y: 0.0,
            wide,
            seen,
            places,
            hovered: self.hovered,
            pressed: self.pressed,
            focused: self.focused,
        }
    }

    fn draw_page(&mut self, pen: &mut Pen, width: f64, height: f64) {
        let (x, wide) = page_place(width);
        let seen = rect(RAIL, 0.0, width - RAIL, height);
        pen.clip(&Path::rect(seen));
        let mut places = std::mem::take(&mut self.page_places);
        places.clear();
        let mut painter = self.painter(pen, x, wide, seen, places);
        let start = TOP - self.scrolled + (1.0 - self.entered) * 16.0;
        painter.y = start;
        pages::draw(self.tab, &mut painter, &self.shown);
        let end = painter.y - start + TOP + 14.0;
        let under_the_bar = ((self.scrolled - 34.0) / 20.0).clamp(0.0, 1.0);
        if under_the_bar > 0.0 && self.tab != Tab::Play {
            painter.top_bar(&self.tab.label(), under_the_bar);
            for (_, place) in &mut painter.places {
                let hidden = (TOP_BAR - place.y).clamp(0.0, place.h);
                place.y += hidden;
                place.h -= hidden;
            }
        }
        self.page_places = std::mem::take(&mut painter.places);
        self.longest_scroll = (end - height).max(0.0);
        if self.longest_scroll > 0.0 {
            let track = height - 28.0;
            let part = (height / end * track).max(36.0).min(track.max(1.0));
            let share = (self.scrolled / self.longest_scroll).clamp(0.0, 1.0);
            let at = 14.0 + (track - part) * share;
            pen.fill(
                rect(width - 10.0, 14.0, 3.0, track),
                1.5,
                mix(BACK, LINE, 0.45),
            );
            let bar = rect(width - 11.0, at, 5.0, part);
            pen.fill(bar, 2.5, mix(LINE, SOFT, 0.42));
        }
    }

    fn draw_rail(&mut self, pen: &mut Pen, width: f64, height: f64) {
        let rail = rect(0.0, 0.0, RAIL, height);
        pen.fill(rail, 0.0, mix(BACK, DARK, 0.42));
        pen.fill(
            rect(RAIL - 1.0, 0.0, 1.0, height),
            0.0,
            mix(BACK, LINE, 0.8),
        );
        draw_heap(pen, Point { x: 14.0, y: LOGO }, 0.78);
        draw_name(
            pen,
            Point {
                x: 76.0,
                y: LOGO + 16.0,
            },
            18.0,
        );

        let mut places = std::mem::take(&mut self.places);
        places.clear();
        let mut painter = self.painter(pen, 14.0, RAIL - 28.0, rail, places);
        let tab_place = |index: f64| rect(14.0, LOGO + 82.0 + index * 42.0, RAIL - 28.0, 36.0);
        let marker = tab_place(self.marker);
        painter.pen.fill(marker, 10.0, mix(DARK, FULL, 0.1));
        painter.pen.fill(
            rect(marker.x + 4.0, marker.y + 11.0, 3.0, marker.h - 22.0),
            1.5,
            FULL,
        );
        for (index, tab) in TABS.into_iter().enumerate() {
            let place = tab_place(index as f64);
            let spot = Spot::Tab(tab);
            let chosen = tab == self.tab;
            let hovered = painter.is_hovered(spot);
            let pressed = painter.pressed == Some(spot);
            if pressed {
                painter.pen.fill(place, 10.0, mix(DARK, FULL, 0.16));
            } else if hovered && !chosen {
                painter.pen.fill(place, 10.0, mix(DARK, FULL, 0.045));
            }
            painter.place(spot, place);
            let bright = chosen || hovered || pressed;
            let color = if bright { FULL } else { mix(SOFT, TEXT, 0.25) };
            draw_sign(painter.pen, tab, place.x + 12.0, place.y + 10.0, color);
            let label = painter
                .pen
                .fitted(14.0, chosen, &tab.label(), place.w - 48.0);
            painter.pen.text(
                place.x + 40.0,
                place.y + 23.0,
                0.0,
                14.0,
                chosen,
                &label,
                color,
            );
            painter.ring_if_focused(spot, place, 10.0);
        }
        if self.tab != Tab::Play {
            let place = rect(14.0, height - 86.0, RAIL - 28.0, 42.0);
            let (label, busy) = (self.shown.play_label(), self.shown.play_progress());
            painter.main_button(place, &label, busy, 14.0);
        }
        let version = concat!("yx ", env!("CARGO_PKG_VERSION"));
        painter
            .pen
            .text(16.0, height - 18.0, 0.0, 11.5, false, version, SOFT);
        if !ON_MACOS {
            painter.cross(cross_place(width));
        }
        let mut places = std::mem::take(&mut painter.places);
        places.append(&mut self.page_places);
        self.places = places;
    }

    fn draw_wall(&mut self, pixels: &mut [u32], size: (usize, usize), scale: f64) {
        let fade = self.entered * (1.0 - (self.scrolled / 12.0).clamp(0.0, 1.0));
        if fade <= 0.0 {
            return;
        }
        let width = size.0 as f64 / scale;
        let columns = self.wall.width;
        let (page, wide) = page_place(width);
        let middle = page + wide * 0.76 - RAIL;
        let heap = (middle / STEP, 29.0);
        self.wall.draw(&self.mood, heap, 11.0);

        let cross = cross_place(width);
        let mut shares = std::mem::take(&mut self.shares);
        if self.shares_width != width || shares.len() != self.wall.width * self.wall.height {
            shares.resize(self.wall.width * self.wall.height, 0.0);
            for (index, share) in shares.iter_mut().enumerate() {
                let x = RAIL + ((index % columns) as f64 + 0.5) * STEP;
                let y = ((index / columns) as f64 + 0.5) * STEP;
                let beside_the_text = (x - page - 318.0) / 70.0;
                let above_the_boxes = (WALL_HEIGHT - y) / 60.0;
                let (dx, dy) = (x - cross.x - 16.0, y - cross.y - 16.0);
                let around_the_cross = if ON_MACOS {
                    1.0
                } else {
                    (dx.hypot(dy) - 20.0) / 16.0
                };
                *share = beside_the_text.clamp(0.0, 1.0)
                    * above_the_boxes.clamp(0.0, 1.0)
                    * around_the_cross.clamp(0.0, 1.0);
            }
            self.shares_width = width;
        }
        let mouse = self.mouse;
        for (index, (lamp, share)) in self.wall.lamps.iter_mut().zip(&shares).enumerate() {
            if *share == 0.0 {
                *lamp = 0.0;
                continue;
            }
            let glow = mouse.map_or(0.0, |(x, y)| {
                let dx = (index % columns) as f64 + 0.5 - (x - RAIL) / STEP;
                let dy = (index / columns) as f64 + 0.5 - y / STEP;
                (1.0 - (dx * dx + dy * dy) / 260.0).max(0.0).powi(2) * 0.1
            });
            *lamp = ((*lamp as f64 + glow) * share) as f32;
        }
        let part = match &self.shown.view {
            View::Busy(_, Some(part)) => Some(*part),
            _ => None,
        };
        if let Some(part) = part {
            self.percent.clear();
            let _ = write!(self.percent, "{}%", (part * 100.0) as u32);
            let letters = self.percent.len() as i32 * 7;
            let left = ((page + wide - RAIL) / STEP) as i32 - letters;
            self.wall.write(left, 47, &self.percent);
        }

        let step = STEP * scale;
        let origin = RAIL * scale;
        for (index, (lamp, lit)) in self.wall.lamps.iter().zip(&mut self.lit).enumerate() {
            let share = shares[index] * fade;
            let level = (lamp.min(1.0) as f64 * fade * 200.0).round() as u8;
            if *lit == level {
                continue;
            }
            let first = *lit == 255;
            *lit = level;
            if first && level == 0 && share == 0.0 {
                continue;
            }
            let power = level as f64 / 200.0;
            let light = 0.13 * share + 0.87 * power.powf(0.58);
            let radius = (0.15 + 0.34 * power.sqrt()) * step;
            let place = (index % columns, index / columns);
            draw_lamp(pixels, size, (origin, step), place, radius, light);
        }
        self.shares = shares;
    }

    fn handle(&mut self, input: Input) {
        match input {
            Input::Close => std::process::exit(0),
            Input::Redraw => self.dirty = true,
            Input::Leave => {
                self.hover(None);
            }
            Input::Move(x, y) => {
                self.hover(Some((x, y)));
            }
            Input::Button(down, x, y) => self.click(down, x, y),
            Input::Wheel(by) => self.scroll_by(by),
            Input::Key(code, shift) => self.press(code, shift),
            #[cfg(target_os = "macos")]
            Input::Link(link) => self.board.follow(link),
        }
    }

    fn scroll_by(&mut self, by: f64) {
        self.last_input = pane::now();
        let scroll = (self.scroll + by).clamp(0.0, self.longest_scroll);
        if scroll != self.scroll {
            self.scroll = scroll;
            self.dirty = true;
        }
    }

    fn hover(&mut self, mouse: Option<(f64, f64)>) -> Option<Spot> {
        self.mouse = mouse;
        self.last_input = pane::now();
        let spot = mouse.and_then(|(x, y)| spot_at(&self.places, x, y));
        if spot != self.hovered {
            self.hovered = spot;
            self.dirty = true;
            pane::show_hand(spot.is_some_and(|spot| !matches!(spot, Spot::Game(_))));
        }
        spot
    }

    fn click(&mut self, down: bool, x: f64, y: f64) {
        let spot = self.hover(Some((x, y)));
        self.dirty = true;
        if down {
            self.pressed = spot;
            self.focused = None;
            if spot.is_none() {
                pane::start_move();
            }
        } else if let Some(pressed) = self.pressed.take() {
            if spot == Some(pressed) {
                self.activate(pressed);
            }
        }
    }

    fn press(&mut self, code: u16, shift: bool) {
        const A_LINE: f64 = 60.0;
        const A_PAGE: f64 = 460.0;
        self.last_input = pane::now();
        if let Some(index) = key::NUMBERS.iter().position(|number| *number == code) {
            return self.open(TABS[index]);
        }
        match code {
            key::RETURN | key::ENTER | key::SPACE => {
                self.activate(self.focused.unwrap_or(Spot::PLAY));
            }
            key::ESCAPE => std::process::exit(0),
            key::TAB => self.focus_next(shift),
            key::PAGE_UP => self.scroll_by(-A_PAGE),
            key::PAGE_DOWN => self.scroll_by(A_PAGE),
            key::HOME => self.scroll_by(f64::MIN),
            key::END => self.scroll_by(f64::MAX),
            key::UP | key::DOWN | key::LEFT | key::RIGHT => {
                let toward = match code {
                    key::UP => (0.0, -1.0),
                    key::DOWN => (0.0, 1.0),
                    key::LEFT => (-1.0, 0.0),
                    _ => (1.0, 0.0),
                };
                if !self.focus_toward(toward) {
                    self.scroll_by(toward.1 * A_LINE);
                }
            }
            _ => {}
        }
    }

    fn stops(&self) -> Vec<(Spot, Rect)> {
        let stops = self.places.iter().copied();
        stops
            .filter(|(spot, _)| !matches!(spot, Spot::Game(_) | Spot::Close))
            .collect()
    }

    fn focus(&mut self, spot: Spot, place: Rect) {
        const AIR: f64 = 24.0;
        self.focused = Some(spot);
        self.dirty = true;
        let height = pane::size().map_or(HEIGHT, |size| size.in_points().1);
        if place.x >= RAIL {
            let above = place.y - AIR - TOP_BAR;
            let below = place.y + place.h + AIR - height;
            if below > 0.0 {
                self.scroll_by(below);
            } else if above < 0.0 {
                self.scroll_by(above);
            }
        }
    }

    fn focus_next(&mut self, back: bool) {
        let stops = self.stops();
        let count = stops.len();
        if count == 0 {
            return;
        }
        let now = stops
            .iter()
            .position(|(spot, _)| Some(*spot) == self.focused);
        let next = match (now, back) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(index), false) => (index + 1) % count,
            (Some(index), true) => (index + count - 1) % count,
        };
        let (spot, place) = stops[next];
        self.focus(spot, place);
    }

    fn focus_toward(&mut self, (right, down): (f64, f64)) -> bool {
        let stops = self.stops();
        let from = self.focused.unwrap_or(Spot::Tab(self.tab));
        let middle = |place: Rect| (place.x + place.w / 2.0, place.y + place.h / 2.0);
        let Some((_, start)) = stops.iter().find(|(spot, _)| *spot == from) else {
            return false;
        };
        let (x, y) = middle(*start);
        let distance = |place: Rect| {
            let (dx, dy) = (middle(place).0 - x, middle(place).1 - y);
            let ahead = dx * right + dy * down;
            let aside = (dx * down).abs() + (dy * right).abs();
            (ahead > 3.0).then_some(ahead + 2.2 * aside)
        };
        let nearest = stops
            .iter()
            .filter(|(spot, _)| *spot != from)
            .filter_map(|(spot, place)| Some((distance(*place)?, *spot, *place)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, spot, place)) = nearest {
            self.focus(spot, place);
            if let Spot::Tab(tab) = spot {
                if matches!(from, Spot::Tab(_)) {
                    self.open(tab);
                }
            }
        }
        nearest.is_some()
    }

    fn open(&mut self, tab: Tab) {
        if self.focused.is_some() {
            self.focused = Some(Spot::Tab(tab));
        }
        if tab == self.tab {
            return;
        }
        if self.tab == Tab::Play {
            self.pace = 0.0;
        }
        self.tab = tab;
        self.entered = 0.0;
        (self.scroll, self.scrolled) = (0.0, 0.0);
        self.state = state::look();
        self.refresh();
    }

    fn activate(&mut self, spot: Spot) {
        self.dirty = true;
        match spot {
            Spot::Tab(tab) => self.open(tab),
            Spot::Close => std::process::exit(0),
            Spot::Game(_) => {}
            Spot::Do(Act::Play | Act::LastGame) if self.shown.is_busy() => {}
            Spot::Do(act) => {
                self.board.act(act);
                if let (Some(_), Some(now)) = (self.focused, toggled(act)) {
                    self.focused = Some(Spot::Do(now));
                }
                self.refresh();
            }
        }
    }
}

fn toggled(act: Act) -> Option<Act> {
    match act {
        Act::Counter(on) => Some(Act::Counter(!on)),
        Act::SavesBattery(on) => Some(Act::SavesBattery(!on)),
        Act::OwnUpdates(on) => Some(Act::OwnUpdates(!on)),
        Act::Links(on) => Some(Act::Links(!on)),
        Act::LowMemory(on) => Some(Act::LowMemory(!on)),
        _ => None,
    }
}

fn draw_sign(pen: &mut Pen, tab: Tab, x: f64, y: f64, color: [f64; 4]) {
    let at = |dx: f64, dy: f64| Point {
        x: x + dx,
        y: y + dy,
    };
    match tab {
        Tab::Play => {
            use crate::graphics::draw::Step::{Close, Line, Move};
            let triangle = vec![
                Move(at(4.0, 2.0)),
                Line(at(14.0, 8.0)),
                Line(at(4.0, 14.0)),
                Close,
            ];
            pen.shape(&Path(triangle), color);
        }
        Tab::Graphics => {
            pen.ring(rect(x + 1.0, y + 2.0, 14.0, 12.0), 3.0, 1.5, color);
            pen.line(at(3.0, 12.0), at(7.0, 7.5), 1.5, color);
            pen.line(at(7.0, 7.5), at(10.5, 12.5), 1.5, color);
            pen.fill(rect(x + 10.0, y + 4.8, 2.6, 2.6), 1.3, color);
        }
        Tab::Speed => {
            for (index, high) in [5.0, 9.0, 13.0].into_iter().enumerate() {
                let left = x + 2.0 + 5.0 * index as f64;
                pen.fill(rect(left, y + 14.5 - high, 3.0, high), 1.0, color);
            }
        }
        Tab::Online => {
            pen.ring(rect(x + 1.0, y + 1.0, 14.0, 14.0), 7.0, 1.4, color);
            pen.ring(rect(x + 5.0, y + 1.0, 6.0, 14.0), 3.0, 1.2, color);
            pen.line(at(1.5, 8.0), at(14.5, 8.0), 1.2, color);
        }
        Tab::System => {
            for (index, knob) in [10.0, 4.0].into_iter().enumerate() {
                let line = 4.5 + 7.0 * index as f64;
                pen.line(at(1.0, line), at(15.0, line), 1.5, color);
                pen.fill(rect(x + knob - 2.6, y + line - 2.6, 5.2, 5.2), 2.6, color);
            }
        }
    }
}

fn draw_lamp(
    pixels: &mut [u32],
    (wide, high): (usize, usize),
    (origin, step): (f64, f64),
    (column, row): (usize, usize),
    radius: f64,
    light: f64,
) {
    let left = origin + column as f64 * step;
    let top = row as f64 * step;
    let (x, y) = (left + 0.5 * step, top + 0.5 * step);
    let light = (light.min(1.0) - BACK[0]).max(0.0);
    let edge = |at: f64, end: usize| (at as usize).min(end);
    for py in edge(top, high)..edge(top + step, high) {
        for px in edge(left, wide)..edge(left + step, wide) {
            let (dx, dy) = (px as f64 + 0.5 - x, py as f64 + 0.5 - y);
            let cover = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            pixels[py * wide + px] = grey(BACK[0] + light * cover);
        }
    }
}

const FOREVER: i32 = -1;
const UNTIL_THE_NEXT_LOOK: i32 = 250;

pub fn run(board: &'static Board) -> bool {
    if !pane::open("yx", WIDTH as i32, HEIGHT as i32) {
        return false;
    }
    let mut window = Window::new(board);
    loop {
        for input in pane::inputs() {
            window.handle(input);
        }
        if board.changed() {
            window.refresh();
        }

        let now = pane::now();
        let paced = !window.dirty && window.moves() && now >= window.next_frame;
        let due = window.dirty || paced;
        if due && pane::ready() {
            window.draw();
            let done = pane::now();
            if paced {
                let next = window.next_frame + pane::FRAME_TIME;
                window.next_frame = if done - window.next_frame > 0.5 {
                    done + pane::FRAME_TIME
                } else if next < done {
                    done
                } else {
                    next
                };
            } else {
                window.next_frame = window.last_frame + pane::FRAME_TIME;
            }
        }
        let moves = window.moves();
        let wait = if !moves && !window.dirty {
            FOREVER
        } else if !pane::ready() {
            UNTIL_THE_NEXT_LOOK
        } else {
            let left = window.next_frame - pane::now();
            (left * 1000.0).ceil().max(1.0) as i32
        };
        pane::wait(&board.bell, wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_launcher_paints_in_grey() {
        for color in [BACK, DARK, LINE, SOFT, TEXT, FULL, mix(BACK, TEXT, 0.42)] {
            assert_eq!(color[0], color[1]);
            assert_eq!(color[1], color[2]);
        }
        let mut pixels = vec![grey(BACK[0]); 32 * 32];
        draw_lamp(&mut pixels, (32, 32), (0.0, 8.0), (1, 1), 6.0, 0.8);
        for pixel in pixels {
            let (red, green, blue) = (pixel >> 16 & 255, pixel >> 8 & 255, pixel & 255);
            assert!(red == green && green == blue, "{pixel:08x}");
        }
    }
}
