use std::collections::HashMap;
use std::sync::Arc;

use super::address::Where;
use super::picture::{self, Picture};
use crate::graphics::codec::Pic;
use crate::graphics::draw::{Path, Rgba};
use crate::graphics::font;
use crate::graphics::pen::{mix, Pen, BACK, DARK, FULL, LINE, SOFT, TEXT};
use crate::graphics::{Point, Rect};
use crate::words::say;

pub const WIDEST: f64 = 920.0;
pub const MARGIN: f64 = 24.0;
pub const TOP: f64 = 62.0;
const GAP: f64 = 12.0;
const ROW: f64 = 62.0;
const BUTTON: f64 = 34.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Befriend(u64),
    Unfriend(u64),
    Accept(u64),
    Decline(u64),
    Follow(u64),
    Unfollow(u64),
    JoinGroup(u64),
    LeaveGroup(u64),
}

impl Deed {
    pub fn asks_twice(&self) -> bool {
        matches!(self, Deed::Unfriend(_) | Deed::LeaveGroup(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Go(Where),
    Browser(String),
    Join(String),
    Do(Deed),
    More(usize),
    Back,
    Again,
    SignIn,
    SignOut,
    Focus(usize),
    MakePrivateServer(u64),
}

#[derive(Clone, Debug)]
pub struct Field {
    pub slot: usize,
    pub label: String,
    pub hint: String,
    pub text: String,
    pub secret: bool,
}

#[derive(Clone, Debug)]
pub struct Button {
    pub label: String,
    pub strong: bool,
    pub action: Action,
}

impl Button {
    pub fn strong(label: String, action: Action) -> Button {
        Button {
            label,
            strong: true,
            action,
        }
    }

    pub fn quiet(label: String, action: Action) -> Button {
        Button {
            label,
            strong: false,
            action,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Head {
    pub picture: Option<Picture>,
    pub shape: Shape,
    pub title: String,
    pub under: String,
    pub about: String,
    pub numbers: Vec<(String, String, Option<Action>)>,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shape {
    #[default]
    Square,
    Round,
    Wide,
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub picture: Option<Picture>,
    pub round: bool,
    pub title: String,
    pub about: String,
    pub open: Option<Action>,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Debug)]
pub struct Tile {
    pub picture: Picture,
    pub title: String,
    pub about: String,
    pub action: Action,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tiles {
    People,
    Games,
    Things,
}

impl Tiles {
    fn narrowest(self) -> f64 {
        match self {
            Tiles::People => 104.0,
            Tiles::Games => 142.0,
            Tiles::Things => 122.0,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Block {
    Head(Head),
    Choices(Vec<(String, Action, bool)>),
    Title(String, Option<Button>),
    Text(String),
    Note(String),
    Field(Field),
    Row(Row),
    Grid(Tiles, Vec<Tile>),
}

fn tidy(text: &mut String) {
    let can_be_shown =
        |letter: &char| letter.is_whitespace() || font::can_draw("sans-serif", *letter);
    if text.is_ascii() {
        return;
    }
    let lines = text.lines().map(|line| {
        let shown: String = line.chars().filter(can_be_shown).collect();
        if shown == line {
            shown
        } else {
            without_gaps(&shown)
        }
    });
    let new = lines.collect::<Vec<_>>().join("\n");
    if !new.trim().is_empty() {
        *text = new;
    }
}

fn without_gaps(line: &str) -> String {
    let mut line = line.replace("[]", "").replace("()", "");
    for (gap, small) in [("  ", " "), (" ,", ","), (" .", "."), (" !", "!")] {
        while line.contains(gap) {
            line = line.replace(gap, small);
        }
    }
    line.trim().to_string()
}

impl Block {
    pub fn tidy(&mut self) {
        match self {
            Block::Head(head) => {
                for text in [&mut head.title, &mut head.under, &mut head.about] {
                    tidy(text);
                }
            }
            Block::Text(text) => tidy(text),
            Block::Row(row) => {
                tidy(&mut row.title);
                tidy(&mut row.about);
            }
            Block::Grid(_, tiles) => {
                for tile in tiles {
                    tidy(&mut tile.title);
                    tidy(&mut tile.about);
                }
            }
            Block::Choices(_) | Block::Title(..) | Block::Note(_) | Block::Field(_) => {}
        }
    }
}

pub type Scaled = HashMap<(Picture, i32, i32), Arc<Pic>>;

pub struct Painter<'a, 'b> {
    pub pen: &'a mut Pen<'b>,
    pub scaled: &'a mut Scaled,
    pub mouse: Option<(f64, f64)>,
    pub pressed: Option<Action>,
    pub sure: Option<Deed>,
    pub left: f64,
    pub wide: f64,
    pub high: f64,
    pub y: f64,
    pub focus: usize,
    pub spots: Vec<(Rect, Action)>,
    pub missing: Vec<Picture>,
}

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}

pub fn is_inside(place: Rect, (x, y): (f64, f64)) -> bool {
    place.has(Point { x, y })
}

pub fn column(width: f64) -> (f64, f64) {
    let wide = (width - 2.0 * MARGIN).clamp(0.0, WIDEST);
    ((width - wide) / 2.0, wide)
}

impl Painter<'_, '_> {
    fn is_seen(&self, high: f64) -> bool {
        self.y < self.high && self.y + high > 0.0
    }

    fn is_near(&self, high: f64) -> bool {
        self.y < 2.0 * self.high && self.y + high > -self.high
    }

    fn is_over(&self, place: Rect) -> bool {
        self.mouse.is_some_and(|at| is_inside(place, at))
    }

    fn spot(&mut self, place: Rect, action: &Action) -> (bool, bool) {
        self.spots.push((place, action.clone()));
        let over = self.is_over(place);
        (over, over && self.pressed.as_ref() == Some(action))
    }

    pub fn button(&mut self, place: Rect, button: &Button) {
        let (over, held) = self.spot(place, &button.action);
        let (back, text) = match (button.strong, over) {
            (true, _) if held => (mix(FULL, BACK, 0.4), BACK),
            (true, true) => (mix(FULL, BACK, 0.15), BACK),
            (true, false) => (FULL, BACK),
            (false, _) if held => (mix(LINE, FULL, 0.3), FULL),
            (false, true) => (mix(LINE, FULL, 0.15), FULL),
            (false, false) => (LINE, TEXT),
        };
        self.pen.fill(place, place.h / 2.0, back);
        let label = self.label(button);
        let (x, y) = (place.x + place.w / 2.0, place.y + place.h / 2.0 + 5.0);
        self.pen.text(x, y, 0.5, 13.0, true, &label, text);
    }

    fn label(&self, button: &Button) -> String {
        match (&button.action, &self.sure) {
            (Action::Do(deed), Some(sure)) if deed == sure => say!("Click again to confirm"),
            _ => button.label.clone(),
        }
    }

    pub fn button_width(&self, button: &Button) -> f64 {
        let label = self.label(button);
        (self.pen.width(13.0, true, &label) + 32.0).max(78.0)
    }

    fn face(&mut self, picture: Picture, place: Rect, round: f64) {
        let size = (self.pen.pixels(place.w), self.pen.pixels(place.h));
        let key = (picture, size.0, size.1);
        if let Some(pixels) = self.scaled.get(&key) {
            let pixels = pixels.clone();
            return self.pen.picture(place, round, &pixels);
        }
        self.pen.fill(place, round, mix(DARK, FULL, 0.05));
        match picture::find(picture) {
            Some(whole) => {
                let fit = (size.0 as f64 / whole.w as f64).min(size.1 as f64 / whole.h as f64);
                let fitting = |length: i32| ((length as f64 * fit).round() as i32).max(1);
                let pixels = Arc::new(whole.resized(fitting(whole.w), fitting(whole.h)));
                self.pen.picture(place, round, &pixels);
                self.scaled.insert(key, pixels);
            }
            None => self.missing.push(picture),
        }
    }

    fn face_if_near(&mut self, picture: Picture, place: Rect, round: f64) {
        if self.is_seen(place.y - self.y + place.h) {
            self.face(picture, place, round);
        } else if picture::find(picture).is_none() {
            self.missing.push(picture);
        }
    }

    pub fn block(&mut self, block: &Block) {
        match block {
            Block::Head(head) => self.head(head),
            Block::Choices(choices) => self.choices(choices),
            Block::Title(title, button) => self.title(title, button.as_ref()),
            Block::Text(text) => self.paragraphs(text, 13.5, 20.0, TEXT),
            Block::Note(text) => self.paragraphs(text, 13.0, 19.0, SOFT),
            Block::Field(field) => self.field(field),
            Block::Row(row) => self.row(row),
            Block::Grid(kind, tiles) => self.grid(*kind, tiles),
        }
    }

    fn head(&mut self, head: &Head) {
        let top = self.y;
        let (mut wide, mut high) = match head.shape {
            Shape::Wide => (352.0, 198.0),
            _ => (112.0, 112.0),
        };
        let is_stacked = self.wide < wide + 300.0;
        if is_stacked && head.shape == Shape::Wide {
            wide = self.wide.min(480.0);
            high = wide * 9.0 / 16.0;
        }
        let mut text_left = self.left;
        if let Some(picture) = head.picture {
            let round = match head.shape {
                Shape::Round => high / 2.0,
                _ => 14.0,
            };
            self.face_if_near(picture, rect(self.left, top, wide, high), round);
            if is_stacked && head.shape == Shape::Wide {
                self.y += high + 16.0;
            } else {
                text_left += wide + 24.0;
            }
        }
        let (left, full) = (self.left, self.wide);
        (self.left, self.wide) = (text_left, left + full - text_left);
        self.y += 4.0;
        for line in self.pen.lines(23.0, true, &head.title, self.wide) {
            self.pen
                .text(self.left, self.y + 22.0, 0.0, 23.0, true, &line, FULL);
            self.y += 29.0;
        }
        for (text, color) in [(&head.under, SOFT), (&head.about, TEXT)] {
            if !text.is_empty() {
                let text = self.pen.fitted(13.5, false, text, self.wide);
                self.pen
                    .text(self.left, self.y + 15.0, 0.0, 13.5, false, &text, color);
                self.y += 21.0;
            }
        }
        if !head.numbers.is_empty() {
            self.y += 5.0;
            self.numbers(&head.numbers);
        }
        if !head.buttons.is_empty() {
            self.y += 12.0;
            self.buttons(&head.buttons);
        }
        (self.left, self.wide) = (left, full);
        self.y = self.y.max(top + high) + 22.0;
    }

    fn numbers(&mut self, numbers: &[(String, String, Option<Action>)]) {
        let mut x = self.left;
        for (number, label, action) in numbers {
            let number_width = self.pen.width(14.0, true, number);
            let label_width = self.pen.width(13.0, false, label);
            let wide = number_width + 5.0 + label_width;
            if x > self.left && x + wide > self.left + self.wide {
                x = self.left;
                self.y += 22.0;
            }
            let place = rect(x - 4.0, self.y, wide + 8.0, 22.0);
            let over = match action {
                Some(action) => self.spot(place, action).0,
                None => false,
            };
            let y = self.y + 16.0;
            let (number_at, label_at) = if label.ends_with(':') {
                (x + label_width + 5.0, x)
            } else {
                (x, x + number_width + 5.0)
            };
            self.pen.text(number_at, y, 0.0, 14.0, true, number, FULL);
            let color = if over { FULL } else { SOFT };
            self.pen.text(label_at, y, 0.0, 13.0, false, label, color);
            x += wide + 22.0;
        }
        self.y += 24.0;
    }

    fn buttons(&mut self, buttons: &[Button]) {
        let mut x = self.left;
        for button in buttons {
            let wide = self.button_width(button);
            if x > self.left && x + wide > self.left + self.wide {
                x = self.left;
                self.y += BUTTON + 8.0;
            }
            let place = rect(x, self.y, wide, BUTTON);
            self.button(place, button);
            x += wide + 8.0;
        }
        self.y += BUTTON;
    }

    fn choices(&mut self, choices: &[(String, Action, bool)]) {
        const HIGH: f64 = 32.0;
        let mut x = self.left;
        for (label, action, is_chosen) in choices {
            let wide = self.pen.width(13.0, *is_chosen, label) + 28.0;
            if x > self.left && x + wide > self.left + self.wide {
                x = self.left;
                self.y += HIGH + 7.0;
            }
            let place = rect(x, self.y, wide, HIGH);
            let (over, _) = self.spot(place, action);
            let (back, text) = match (*is_chosen, over) {
                (true, _) => (FULL, BACK),
                (false, true) => (mix(DARK, FULL, 0.15), FULL),
                (false, false) => (DARK, TEXT),
            };
            self.pen.fill(place, HIGH / 2.0, back);
            let middle = (x + wide / 2.0, self.y + 21.0);
            self.pen
                .text(middle.0, middle.1, 0.5, 13.0, *is_chosen, label, text);
            x += wide + 7.0;
        }
        self.y += HIGH + 20.0;
    }

    fn title(&mut self, title: &str, button: Option<&Button>) {
        self.y += 8.0;
        let mut wide = self.wide;
        if let Some(button) = button {
            let label = self.pen.width(13.0, false, &button.label);
            let place = rect(
                self.left + self.wide - label - 8.0,
                self.y,
                label + 8.0,
                26.0,
            );
            let (over, _) = self.spot(place, &button.action);
            let color = if over { FULL } else { SOFT };
            self.pen.text(
                place.x + 4.0,
                self.y + 18.0,
                0.0,
                13.0,
                false,
                &button.label,
                color,
            );
            wide -= label + 20.0;
        }
        let title = self.pen.fitted(16.0, true, title, wide);
        self.pen
            .text(self.left, self.y + 18.0, 0.0, 16.0, true, &title, TEXT);
        self.y += 36.0;
    }

    fn paragraphs(&mut self, text: &str, size: f64, line_height: f64, color: Rgba) {
        for paragraph in text.lines() {
            let paragraph = paragraph.trim_end();
            if paragraph.is_empty() {
                self.y += line_height / 2.0;
                continue;
            }
            for line in self.pen.wrapped(size, paragraph, self.wide) {
                if self.is_seen(line_height) {
                    let y = self.y + line_height * 0.72;
                    self.pen.text(self.left, y, 0.0, size, false, &line, color);
                }
                self.y += line_height;
            }
        }
        self.y += 14.0;
    }

    fn field(&mut self, field: &Field) {
        if !field.label.is_empty() {
            let label = self.pen.fitted(12.0, true, &field.label, self.wide);
            self.pen
                .text(self.left, self.y + 13.0, 0.0, 12.0, true, &label, SOFT);
            self.y += 18.0;
        }
        let place = rect(self.left, self.y, self.wide.min(420.0), 42.0);
        self.spot(place, &Action::Focus(field.slot));
        let focused = field.slot == self.focus;
        self.pen.fill(place, 12.0, DARK);
        let edge = if focused { FULL } else { LINE };
        self.pen.ring(place.inset(0.5, 0.5), 11.5, 1.0, edge);
        let room = place.w - 34.0;
        let whole = if field.secret {
            "*".repeat(field.text.chars().count())
        } else {
            field.text.clone()
        };
        let mut shown = whole;
        while self.pen.width(14.0, false, &shown) > room && !shown.is_empty() {
            shown.remove(0);
        }
        let (x, y) = (place.x + 16.0, place.y + 26.0);
        if field.text.is_empty() {
            let hint = self.pen.fitted(14.0, false, &field.hint, room);
            self.pen.text(x, y, 0.0, 14.0, false, &hint, SOFT);
        } else {
            self.pen.text(x, y, 0.0, 14.0, false, &shown, FULL);
        }
        if focused {
            let end = x + self.pen.width(14.0, false, &shown) + 1.5;
            let top = place.y + 13.0;
            self.pen.fill(rect(end, top, 1.5, 17.0), 0.0, FULL);
        }
        self.y += 42.0 + 14.0;
    }

    fn row(&mut self, row: &Row) {
        if self.is_near(ROW) {
            let place = rect(self.left, self.y, self.wide, ROW);
            let over = match &row.open {
                Some(action) => self.spot(place, action).0,
                None => false,
            };
            if self.is_seen(ROW) {
                let back = if over { mix(DARK, FULL, 0.06) } else { DARK };
                self.pen.fill(place, 12.0, back);
            }
            let mut left = self.left + 18.0;
            if let Some(picture) = row.picture {
                let face = rect(self.left + 10.0, self.y + 9.0, 44.0, 44.0);
                self.face_if_near(picture, face, if row.round { 22.0 } else { 9.0 });
                left = face.x + face.w + 14.0;
            }
            let mut right = self.left + self.wide - 14.0;
            for button in row.buttons.iter().rev() {
                let wide = self.button_width(button);
                right -= wide;
                self.button(rect(right, self.y + 14.0, wide, BUTTON), button);
                right -= 8.0;
            }
            if self.is_seen(ROW) {
                let room = right - left - 8.0;
                let title = self.pen.fitted(15.0, true, &row.title, room);
                let about = self.pen.fitted(13.0, false, &row.about, room);
                let title_y = if about.is_empty() { 36.0 } else { 27.0 };
                self.pen
                    .text(left, self.y + title_y, 0.0, 15.0, true, &title, TEXT);
                self.pen
                    .text(left, self.y + 46.0, 0.0, 13.0, false, &about, SOFT);
            }
        }
        self.y += ROW + 8.0;
    }

    fn grid(&mut self, kind: Tiles, tiles: &[Tile]) {
        let narrowest = kind.narrowest();
        let count = ((self.wide + GAP) / (narrowest + GAP)).floor().max(1.0);
        let wide = (self.wide - GAP * (count - 1.0)) / count;
        let (face, words) = match kind {
            Tiles::People => (76.0, 46.0),
            Tiles::Games => (wide, 48.0),
            Tiles::Things => (wide, 46.0),
        };
        let high = face + words;
        for line in tiles.chunks(count as usize) {
            if self.is_near(high) {
                for (place, tile) in line.iter().enumerate() {
                    let left = self.left + place as f64 * (wide + GAP);
                    self.tile(kind, rect(left, self.y, wide, high), face, tile);
                }
            }
            self.y += high + GAP;
        }
        self.y += 6.0;
    }

    fn tile(&mut self, kind: Tiles, place: Rect, face: f64, tile: &Tile) {
        let (over, _) = self.spot(place, &tile.action);
        let is_person = kind == Tiles::People;
        let left = place.x + (place.w - face) / 2.0;
        let round = if is_person { face / 2.0 } else { 12.0 };
        let picture = rect(left, place.y, face, face);
        self.face_if_near(tile.picture, picture, round);
        if !self.is_seen(place.h) {
            return;
        }
        if over {
            self.pen
                .ring(picture.inset(-2.0, -2.0), round + 2.0, 2.0, FULL);
        }
        let title = self.pen.fitted(13.0, true, &tile.title, place.w);
        let about = self.pen.fitted(12.0, false, &tile.about, place.w);
        let (x, at) = if is_person {
            (place.x + place.w / 2.0, 0.5)
        } else {
            (place.x, 0.0)
        };
        let y = place.y + face;
        self.pen.text(x, y + 19.0, at, 13.0, true, &title, TEXT);
        self.pen.text(x, y + 35.0, at, 12.0, false, &about, SOFT);
    }

    pub fn more(&mut self, part: usize) {
        let button = Button::quiet(say!("Show more"), Action::More(part));
        let wide = self.button_width(&button);
        let left = self.left + (self.wide - wide) / 2.0;
        self.button(rect(left, self.y, wide, BUTTON), &button);
        self.y += BUTTON + 20.0;
    }

    pub fn clip_below_the_top(&mut self) {
        let place = rect(0.0, TOP, self.left * 2.0 + self.wide, self.high - TOP);
        self.pen.clip(&Path::rect(place));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_of_missing_letters_are_closed() {
        for (line, wanted) in [
            ("[] Adopt a cat!", "Adopt a cat!"),
            ("Adopt and raise , trade", "Adopt and raise, trade"),
            ("Be FIRST  To see it  !", "Be FIRST To see it!"),
            (" () ", ""),
        ] {
            assert_eq!(without_gaps(line), wanted);
        }
    }
}
