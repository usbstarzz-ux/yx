use super::paint::Painter;
use super::{rect, Spot};
use crate::graphics::pen::{mix, BACK, DARK, FULL, LINE, SOFT, TEXT};
use crate::graphics::Rect;
use crate::launcher::history::Session;
use crate::words::say;

const MOST_COLUMNS: usize = 12;
const COLUMN: f64 = 14.0;
const HIGH: f64 = 92.0;
const ROUND: f64 = 4.0;
const SMALL: f64 = 12.0;

fn newest(games: &[Session]) -> &[Session] {
    &games[games.len().saturating_sub(MOST_COLUMNS)..]
}

fn column(painter: &mut Painter, place: Rect, low: f64, bright: bool) {
    let share = if bright { 1.0 } else { 0.62 };
    let base = mix(BACK, DARK, 0.62);
    let (strong, weak) = (mix(base, FULL, share), mix(base, FULL, share * 0.38));
    painter.pen.fill(place, ROUND.min(place.h / 2.0), weak);
    let foot = place.h.min(ROUND);
    let square = |place: Rect| rect(place.x, place.y + place.h - foot, place.w, foot);
    painter.pen.fill(square(place), 0.0, weak);
    if low < 2.0 || low + 2.0 > place.h {
        return;
    }
    let bottom = place.y + place.h;
    let gap = rect(place.x, bottom - low - 2.0, place.w, 2.0);
    painter.pen.fill(gap, 0.0, base);
    painter
        .pen
        .fill(rect(place.x, bottom - low, place.w, low), 0.0, strong);
}

pub fn draw(painter: &mut Painter, games: &[Session], place: Rect) {
    let (x, wide) = (place.x + 18.0, place.w - 36.0);
    let title = say!("Your last games");
    let games = newest(games);
    let room = if games.is_empty() {
        wide
    } else {
        draw_keys(painter, x + wide, place.y) - x
    };
    let title = painter.pen.fitted(13.0, false, &title, room);
    painter
        .pen
        .text(x, place.y + 28.0, 0.0, 13.0, false, &title, SOFT);
    if games.is_empty() {
        let text = say!("After your next game you see here how fast it ran.");
        for (line, text) in painter.pen.wrapped(13.0, &text, wide).iter().enumerate() {
            let y = place.y + 54.0 + 18.0 * line as f64;
            painter.pen.text(x, y, 0.0, 13.0, false, text, TEXT);
        }
        draw_what_will_be(painter, x, wide, place.y + 184.0);
        return;
    }

    let highest = games.iter().map(|game| game.pictures).fold(1.0, f64::max);
    let top = place.y + 56.0;
    let bottom = top + HIGH;
    let label = format!("{highest:.0}");
    let room = painter.pen.width(SMALL, false, &label) + 8.0;
    painter
        .pen
        .text(x, top + 4.0, 0.0, SMALL, false, &label, SOFT);
    let line = rect(x + room, top - 0.5, wide - room, 1.0);
    painter.pen.fill(line, 0.0, LINE);

    let step = (wide - room) / MOST_COLUMNS as f64;
    let last = games.len() - 1;
    let hovered = (0..games.len()).find(|index| painter.is_hovered(Spot::Game(*index)));
    let shown = hovered.unwrap_or(last);
    for (index, game) in games.iter().enumerate() {
        let left = x + room + step * index as f64;
        let high = (game.pictures / highest * HIGH).max(3.0);
        let bar = rect(left + (step - COLUMN) / 2.0, bottom - high, COLUMN, high);
        let low = (game.low / highest * HIGH).min(high);
        column(painter, bar, low, index == shown);
        painter.place(Spot::Game(index), rect(left, top, step, HIGH + 6.0));
    }
    painter
        .pen
        .fill(rect(x + room, bottom, wide - room, 1.0), 0.0, SOFT);

    let game = &games[shown];
    let name = if game.name.is_empty() {
        say!("A game")
    } else {
        game.name.clone()
    };
    let name = painter.pen.fitted(13.0, false, &name, wide);
    painter
        .pen
        .text(x, bottom + 24.0, 0.0, 13.0, false, &name, TEXT);
    let numbers = say!(
        "{} fps on average, 1% low {}, {} minutes",
        format!("{:.0}", game.pictures),
        format!("{:.0}", game.low),
        format!("{:.0}", game.minutes)
    );
    let numbers = painter.pen.fitted(SMALL, false, &numbers, wide);
    painter
        .pen
        .text(x, bottom + 42.0, 0.0, SMALL, false, &numbers, SOFT);
}

fn draw_what_will_be(painter: &mut Painter, x: f64, wide: f64, bottom: f64) {
    const HEIGHTS: [f64; MOST_COLUMNS] = [
        26.0, 34.0, 30.0, 42.0, 38.0, 50.0, 46.0, 58.0, 52.0, 66.0, 62.0, 74.0,
    ];
    let step = wide / MOST_COLUMNS as f64;
    let color = mix(BACK, LINE, 0.6);
    for (index, high) in HEIGHTS.into_iter().enumerate() {
        let left = x + step * index as f64 + (step - COLUMN) / 2.0;
        let bar = rect(left, bottom - high, COLUMN, high);
        painter.pen.fill(bar, ROUND, color);
    }
    let line = rect(x, bottom + 4.0, wide, 1.0);
    painter.pen.fill(line, 0.0, mix(LINE, SOFT, 0.25));
}

fn draw_keys(painter: &mut Painter, mut right: f64, top: f64) -> f64 {
    for (text, strength) in [(say!("average"), 0.38 * 0.62), (say!("1% low"), 0.62)] {
        right -= painter.pen.width(11.0, false, &text);
        painter
            .pen
            .text(right, top + 28.0, 0.0, 11.0, false, &text, SOFT);
        right -= 13.0;
        let key = rect(right, top + 20.0, 8.0, 8.0);
        painter.pen.fill(key, 2.0, mix(BACK, FULL, strength));
        right -= 12.0;
    }
    right
}
