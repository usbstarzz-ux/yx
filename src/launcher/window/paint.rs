use super::{contains, grown, rect, Spot};
use crate::graphics::draw::Path;
use crate::graphics::pen::{mix, Pen, BACK, DARK, FULL, LINE, SOFT, TEXT};
use crate::graphics::{Point, Rect};

pub const TOP_BAR: f64 = 52.0;

const TITLE: f64 = 24.0;
const SECTION: f64 = 15.0;
const PLAIN: f64 = 14.0;
const SMALL: f64 = 12.5;
const LINE_OF_SMALL_TEXT: f64 = 17.0;
const GAP: f64 = 10.0;
const ROUND: f64 = 12.0;
const MARGIN: f64 = 15.0;

pub struct Card {
    pub spot: Spot,
    pub title: String,
    pub about: String,
    pub chosen: bool,
}

pub struct Choice {
    pub spot: Spot,
    pub label: String,
    pub chosen: bool,
}

pub struct Painter<'pen, 'canvas> {
    pub pen: &'pen mut Pen<'canvas>,
    pub x: f64,
    pub y: f64,
    pub wide: f64,
    pub seen: Rect,
    pub places: Vec<(Spot, Rect)>,
    pub hovered: Option<Spot>,
    pub pressed: Option<Spot>,
    pub focused: Option<Spot>,
}

impl Painter<'_, '_> {
    fn is_seen(&self, place: Rect) -> bool {
        place.y < self.seen.y + self.seen.h && place.y + place.h > self.seen.y
    }

    pub fn place(&mut self, spot: Spot, place: Rect) {
        self.places.push((spot, place));
    }

    pub fn is_hovered(&self, spot: Spot) -> bool {
        self.hovered == Some(spot)
    }

    pub fn ring_if_focused(&mut self, spot: Spot, place: Rect, round: f64) {
        if self.focused == Some(spot) {
            self.pen.ring(grown(place, 3.0), round + 3.0, 1.5, FULL);
        }
    }

    pub fn squeezed(&self, size: f64, bold: bool, text: &str, room: f64) -> (f64, String) {
        const SMALLEST: f64 = 0.8;
        let share = room / self.pen.width(size, bold, text).max(1.0);
        let size = size * share.clamp(SMALLEST, 1.0);
        (size, self.pen.fitted(size, bold, text, room + 0.5))
    }

    pub fn small_text(&mut self, x: f64, text: &str, wide: f64) {
        for line in self.pen.wrapped(SMALL, text, wide) {
            self.y += LINE_OF_SMALL_TEXT;
            self.pen
                .text(x, self.y - 4.0, 0.0, SMALL, false, &line, SOFT);
        }
    }

    pub fn title(&mut self, title: &str, about: &str) {
        self.y += 30.0;
        self.pen.text(self.x, self.y, 0.0, TITLE, true, title, FULL);
        self.y += 9.0;
        let (x, wide) = (self.x, self.wide - 50.0);
        self.small_text(x, about, wide);
        self.y += 20.0;
    }

    pub fn section(&mut self, title: &str) {
        self.y += 18.0;
        self.pen
            .text(self.x, self.y, 0.0, SECTION, true, title, TEXT);
        self.y += 12.0;
    }

    pub fn meter(&mut self, place: Rect, level: u32) {
        const BLOCKS: u32 = 10;
        const AIR: f64 = 3.0;
        let wide = (place.w + AIR) / BLOCKS as f64 - AIR;
        for block in 0..BLOCKS {
            let color = if block < level {
                mix(SOFT, FULL, (block + 1) as f64 / level as f64)
            } else {
                mix(DARK, LINE, 0.8)
            };
            let left = place.x + (wide + AIR) * block as f64;
            self.pen
                .fill(rect(left, place.y, wide, place.h), 2.0, color);
        }
    }

    pub fn wide_card(&mut self, card: &Card, now: &str, level: u32) {
        const METER: f64 = 150.0;
        let inside = self.wide - 2.0 * MARGIN;
        let lines = self.pen.wrapped(SMALL, &card.about, inside);
        let now = if now.is_empty() {
            vec![]
        } else {
            self.pen.wrapped(SMALL, now, inside)
        };
        let count = (lines.len() + now.len()) as f64;
        let air = if now.is_empty() { 0.0 } else { 5.0 };
        let high = 44.0 + LINE_OF_SMALL_TEXT * count + air;
        let place = rect(self.x, self.y, self.wide, high);
        self.y += high + GAP;
        self.place(card.spot, place);
        if !self.is_seen(place) {
            return;
        }
        self.card_back(card, place, inside - METER - 30.0);
        if card.chosen && level > 0 {
            let right = place.x + place.w - MARGIN - 28.0;
            self.meter(rect(right - METER, place.y + 18.0, METER, 7.0), level);
        }
        let mut y = place.y + 46.0;
        let left = place.x + MARGIN;
        for text in &lines {
            self.pen.text(left, y, 0.0, SMALL, false, text, SOFT);
            y += LINE_OF_SMALL_TEXT;
        }
        y += air;
        for text in &now {
            self.pen.text(left, y, 0.0, SMALL, false, text, TEXT);
            y += LINE_OF_SMALL_TEXT;
        }
        self.ring_if_focused(card.spot, place, ROUND);
    }

    fn card_back(&mut self, card: &Card, place: Rect, room: f64) {
        let hovered = self.is_hovered(card.spot);
        let pressed = self.pressed == Some(card.spot);
        let back = match (card.chosen, hovered, pressed) {
            (true, _, true) => mix(DARK, FULL, 0.12),
            (true, _, false) => mix(DARK, FULL, 0.07),
            (false, true, true) => mix(DARK, FULL, 0.07),
            (false, true, false) => mix(DARK, FULL, 0.03),
            _ => mix(BACK, DARK, 0.62),
        };
        self.pen.fill(place, ROUND, back);
        let (edge, width) = if card.chosen {
            (FULL, 1.5)
        } else if hovered || pressed {
            (mix(LINE, SOFT, 0.55), 1.0)
        } else {
            (mix(LINE, SOFT, 0.15), 1.0)
        };
        let edge_place = grown(place, -width / 2.0);
        self.pen.ring(edge_place, ROUND - width / 2.0, width, edge);
        let right = place.x + place.w;
        let dot = rect(right - MARGIN - 13.0, place.y + 15.0, 13.0, 13.0);
        if card.chosen {
            self.pen.fill(dot, 6.5, FULL);
            self.pen.fill(grown(dot, -4.0), 2.5, BACK);
        } else {
            let color = mix(LINE, SOFT, if hovered { 0.7 } else { 0.5 });
            self.pen.ring(grown(dot, -0.6), 5.9, 1.2, color);
        }
        let color = if card.chosen || hovered || pressed {
            FULL
        } else {
            TEXT
        };
        let (size, title) = self.squeezed(PLAIN, card.chosen, &card.title, room);
        let (x, y) = (place.x + MARGIN, place.y + 26.0);
        self.pen.text(x, y, 0.0, size, card.chosen, &title, color);
    }

    pub fn cards(&mut self, columns: usize, cards: &[Card]) {
        let wide = (self.wide - GAP * (columns - 1) as f64) / columns as f64;
        let inside = wide - 2.0 * MARGIN;
        for row in cards.chunks(columns) {
            let texts: Vec<_> = row
                .iter()
                .map(|card| self.pen.wrapped(SMALL, &card.about, inside))
                .collect();
            let lines = texts.iter().map(Vec::len).max().unwrap_or(0) as f64;
            let high = 50.0 + LINE_OF_SMALL_TEXT * lines;
            for (column, (card, lines)) in row.iter().zip(texts).enumerate() {
                let x = self.x + (wide + GAP) * column as f64;
                let place = rect(x, self.y, wide, high);
                self.place(card.spot, place);
                if !self.is_seen(place) {
                    continue;
                }
                self.card_back(card, place, inside - 20.0);
                let left = place.x + MARGIN;
                for (line, text) in lines.iter().enumerate() {
                    let y = place.y + 46.0 + LINE_OF_SMALL_TEXT * line as f64;
                    self.pen.text(left, y, 0.0, SMALL, false, text, SOFT);
                }
                self.ring_if_focused(card.spot, place, ROUND);
            }
            self.y += high + GAP;
        }
        self.y += 8.0;
    }

    pub fn remark(&mut self, text: &str) {
        self.y -= 8.0;
        let (x, wide) = (self.x, self.wide);
        self.small_text(x, text, wide);
        self.y += 18.0;
    }

    fn line_above(&mut self) {
        let line = rect(self.x, self.y, self.wide, 1.0);
        self.pen.fill(line, 0.0, mix(BACK, LINE, 0.7));
    }

    pub fn choices(&mut self, title: &str, about: &str, choices: &[Choice]) {
        const HIGH: f64 = 30.0;
        self.line_above();
        self.y += 27.0;
        self.pen
            .text(self.x, self.y, 0.0, PLAIN, false, title, TEXT);
        self.y += 5.0;
        let (x, wide) = (self.x, self.wide);
        self.small_text(x, about, wide);
        self.y += 11.0;
        let mut x = self.x;
        for choice in choices {
            let wide = (self.pen.width(13.0, true, &choice.label) + 26.0).max(48.0);
            if x + wide > self.x + self.wide && x > self.x {
                x = self.x;
                self.y += HIGH + 7.0;
            }
            let place = rect(x, self.y, wide, HIGH);
            x += wide + 7.0;
            self.place(choice.spot, place);
            if !self.is_seen(place) {
                continue;
            }
            self.pill(choice, place);
        }
        self.y += HIGH + 17.0;
    }

    fn pill(&mut self, choice: &Choice, place: Rect) {
        let round = place.h / 2.0;
        let hovered = self.is_hovered(choice.spot);
        let pressed = self.pressed == Some(choice.spot);
        let color = if choice.chosen {
            let fill = if pressed { mix(FULL, TEXT, 0.78) } else { FULL };
            self.pen.fill(place, round, fill);
            BACK
        } else {
            let back = if pressed {
                mix(LINE, SOFT, 0.45)
            } else if hovered {
                LINE
            } else {
                mix(BACK, DARK, 0.9)
            };
            self.pen.fill(place, round, back);
            let edge = if hovered || pressed {
                mix(LINE, SOFT, 0.45)
            } else {
                mix(BACK, LINE, 0.7)
            };
            self.pen.ring(grown(place, -0.5), round - 0.5, 1.0, edge);
            if hovered || pressed {
                FULL
            } else {
                mix(SOFT, TEXT, 0.35)
            }
        };
        let middle = place.x + place.w / 2.0;
        self.pen.text(
            middle,
            place.y + 20.0,
            0.5,
            13.0,
            choice.chosen,
            &choice.label,
            color,
        );
        self.ring_if_focused(choice.spot, place, round);
    }

    pub fn switch(&mut self, title: &str, about: &str, spot: Spot, on: bool) {
        self.line_above();
        let top = self.y;
        self.y += 27.0;
        self.pen
            .text(self.x, self.y, 0.0, PLAIN, false, title, TEXT);
        self.y += 5.0;
        let (x, wide) = (self.x, self.wide - 76.0);
        self.small_text(x, about, wide);
        self.y += 15.0;
        let row = rect(self.x, top, self.wide, self.y - top);
        self.place(spot, row);

        let place = rect(self.x + self.wide - 46.0, top + 16.0, 46.0, 26.0);
        let hovered = self.is_hovered(spot);
        let pressed = self.pressed == Some(spot);
        let color = match (on, pressed, hovered) {
            (true, true, _) => mix(FULL, TEXT, 0.82),
            (true, _, _) => FULL,
            (false, true, _) => mix(LINE, SOFT, 0.55),
            (false, _, true) => mix(LINE, SOFT, 0.4),
            _ => mix(LINE, SOFT, 0.12),
        };
        self.pen.fill(place, 13.0, color);
        let (x, color) = if on {
            (23.0, BACK)
        } else if hovered || pressed {
            (3.0, TEXT)
        } else {
            (3.0, SOFT)
        };
        self.pen
            .fill(rect(place.x + x, place.y + 3.0, 20.0, 20.0), 10.0, color);
        self.ring_if_focused(spot, place, 13.0);
    }

    pub fn facts(&mut self, facts: &[(String, String)]) {
        let widths = facts
            .iter()
            .map(|(name, _)| self.pen.width(13.0, false, name));
        let names = widths.fold(100.0, f64::max).min(0.4 * self.wide) + 16.0;
        for (name, value) in facts {
            self.y += 23.0;
            let name = self.pen.fitted(13.0, false, name, names - 12.0);
            self.pen.text(self.x, self.y, 0.0, 13.0, false, &name, SOFT);
            let lines = self.pen.wrapped(13.0, value, self.wide - names);
            for (index, line) in lines.iter().enumerate() {
                self.y += if index > 0 { 18.0 } else { 0.0 };
                self.pen
                    .text(self.x + names, self.y, 0.0, 13.0, false, line, TEXT);
            }
        }
        self.y += 18.0;
    }

    pub fn button(&mut self, spot: Spot, label: &str, usable: bool) {
        let wide = self.pen.width(13.0, false, label) + 34.0;
        let place = rect(self.x, self.y, wide, 34.0);
        self.outlined(spot, place, label, usable);
        self.y += 34.0 + 18.0;
    }

    pub fn outlined(&mut self, spot: Spot, place: Rect, label: &str, usable: bool) {
        let round = place.h / 2.0;
        let hovered = usable && self.is_hovered(spot);
        let pressed = usable && self.pressed == Some(spot);
        if usable {
            self.place(spot, place);
        }
        if pressed {
            self.pen.fill(place, round, mix(DARK, FULL, 0.07));
        } else if hovered {
            self.pen.fill(place, round, DARK);
        }
        let edge = if !usable {
            mix(BACK, LINE, 0.55)
        } else if hovered || pressed {
            mix(LINE, SOFT, 0.65)
        } else {
            mix(LINE, SOFT, 0.3)
        };
        self.pen.ring(grown(place, -0.5), round - 0.5, 1.0, edge);
        let color = match (usable, hovered || pressed) {
            (false, _) => SOFT,
            (true, true) => FULL,
            _ => TEXT,
        };
        let label = self.pen.fitted(13.0, false, label, place.w - 24.0);
        let (x, y) = (place.x + place.w / 2.0, place.y + round + 5.0);
        self.pen.text(x, y, 0.5, 13.0, false, &label, color);
        self.ring_if_focused(spot, place, round);
    }

    pub fn buttons(&mut self, items: &[(String, Spot)]) {
        let mut x = self.x;
        let mut y = self.y;
        for (label, spot) in items {
            let wide = (self.pen.width(13.0, false, label) + 34.0).min(self.wide);
            if x > self.x && x + wide > self.x + self.wide {
                x = self.x;
                y += 44.0;
            }
            let place = rect(x, y, wide, 34.0);
            self.outlined(*spot, place, label, true);
            x += wide + 8.0;
        }
        self.y = y + 34.0 + 18.0;
    }

    pub fn short_tip(&mut self, spot: Spot, place: Rect, tip: &str) {
        self.place(spot, place);
        let color = if self.is_hovered(spot) { FULL } else { SOFT };
        let dot = rect(place.x + 3.0, place.y + 11.0, 6.0, 6.0);
        self.pen.fill(dot, 3.0, color);
        let tip = self.pen.fitted(SMALL, false, tip, place.w - 22.0);
        let (x, y) = (place.x + 18.0, place.y + 18.5);
        self.pen.text(x, y, 0.0, SMALL, false, &tip, color);
    }

    pub fn tips(&mut self, tips: &[String]) {
        const LEFT: f64 = 22.0;
        for tip in tips {
            let dot = rect(self.x + 3.0, self.y + 7.5, 6.0, 6.0);
            self.pen.fill(dot, 3.0, FULL);
            let (x, wide) = (self.x + LEFT, self.wide - LEFT);
            for line in self.pen.wrapped(13.0, tip, wide) {
                self.y += 18.0;
                self.pen
                    .text(x, self.y - 3.5, 0.0, 13.0, false, &line, TEXT);
            }
            self.y += 8.0;
        }
        self.y += 10.0;
    }

    pub fn main_button(&mut self, place: Rect, label: &str, busy: Option<Option<f64>>, size: f64) {
        let round = place.h / 2.0;
        let room = place.w - 24.0;
        let (size, label) = self.squeezed(size, true, label, room);
        let (x, y) = (place.x + place.w / 2.0, place.y + round + size * 0.35);
        if let Some(part) = busy {
            self.pen.fill(place, round, DARK);
            self.pen.text(x, y, 0.5, size, true, &label, TEXT);
            if let Some(part) = part {
                let done = place.w * part.clamp(0.0, 1.0);
                let state = self.pen.state.clone();
                self.pen.clip(&Path::rounded(place, round));
                self.pen
                    .clip(&Path::rect(rect(place.x, place.y, done, place.h)));
                self.pen.fill(place, 0.0, FULL);
                self.pen.text(x, y, 0.5, size, true, &label, BACK);
                self.pen.state = state;
            }
            return;
        }
        self.place(Spot::PLAY, place);
        let hovered = self.is_hovered(Spot::PLAY);
        if hovered && self.pressed == Some(Spot::PLAY) {
            self.pen.fill(place, round, mix(FULL, BACK, 0.3));
        } else {
            self.pen.fill(place, round, FULL);
            if hovered {
                self.pen.ring(grown(place, 4.0), round + 4.0, 1.5, FULL);
            }
        }
        self.pen.text(x, y, 0.5, size, true, &label, BACK);
        self.ring_if_focused(Spot::PLAY, place, round);
    }

    pub fn box_with(&mut self, spot: Option<Spot>, place: Rect) {
        let hovered = spot.is_some_and(|spot| self.is_hovered(spot));
        let pressed = spot.is_some_and(|spot| self.pressed == Some(spot));
        let back = if pressed {
            mix(DARK, FULL, 0.06)
        } else if hovered {
            DARK
        } else {
            mix(BACK, DARK, 0.62)
        };
        self.pen.fill(place, ROUND, back);
        let edge = if hovered || pressed {
            mix(LINE, SOFT, 0.55)
        } else {
            LINE
        };
        self.pen.ring(grown(place, -0.5), ROUND - 0.5, 1.0, edge);
        if let Some(spot) = spot {
            self.place(spot, place);
            self.ring_if_focused(spot, place, ROUND);
        }
    }

    pub fn top_bar(&mut self, title: &str, share: f64) {
        let bar = rect(self.seen.x, 0.0, self.seen.w, TOP_BAR);
        let color = |from: [f64; 4]| {
            let mut color = from;
            color[3] *= share;
            color
        };
        self.pen.fill(bar, 0.0, color(BACK));
        let line = rect(bar.x, TOP_BAR - 1.0, bar.w, 1.0);
        self.pen.fill(line, 0.0, color(LINE));
        self.pen.text(
            self.x,
            TOP_BAR / 2.0 + 5.0,
            0.0,
            PLAIN,
            true,
            title,
            color(FULL),
        );
    }

    pub fn cross(&mut self, place: Rect) {
        let hovered = self.is_hovered(Spot::Close);
        let pressed = self.pressed == Some(Spot::Close);
        self.place(Spot::Close, place);
        let back = if pressed {
            mix(LINE, SOFT, 0.4)
        } else if hovered {
            LINE
        } else {
            BACK
        };
        self.pen.fill(place, place.h / 2.0, back);
        let color = if hovered || pressed { FULL } else { SOFT };
        let (x, y) = (place.x + place.w / 2.0, place.y + place.h / 2.0);
        for rise in [-5.0, 5.0] {
            let from = Point {
                x: x - 5.0,
                y: y - rise,
            };
            let to = Point {
                x: x + 5.0,
                y: y + rise,
            };
            self.pen.line(from, to, 1.6, color);
        }
        self.ring_if_focused(Spot::Close, place, place.h / 2.0);
    }
}

pub fn spot_at(places: &[(Spot, Rect)], x: f64, y: f64) -> Option<Spot> {
    let found = places
        .iter()
        .rev()
        .find(|(_, place)| contains(*place, x, y));
    found.map(|(spot, _)| *spot)
}
