use std::fs::{File, OpenOptions};
use std::io::{PipeReader, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::sync::OnceLock;

use super::wait_for;
use crate::launcher::window::{Input, Size};
use crate::mac::appkit::ui::{self, Cursor, Raw, Wish};
use crate::mac::appkit::{event, screen, wl};

pub use crate::mac::appkit::ui::now;

pub const FRAME_TIME: f64 = 1.0 / 60.0;

const WINDOW: usize = 1;
const HAND: u32 = 4;
const SHIFT: usize = 0x20000;
const A_NOTCH: f64 = 70.0;
const MAY_REPEAT: std::ops::RangeInclusive<u16> = 0x79..=0x7e;

fn fitting((width, height): (i32, i32), screens: &[(i32, i32, f64, f64)]) -> (i32, i32) {
    const BESIDE: i32 = 16;
    const ABOVE_AND_BELOW: i32 = 48;
    const SMALLEST: (i32, i32) = (640, 400);
    let (mut fit_width, mut fit_height) = (width, height);
    for (wide, high, scale, _) in screens {
        let [wide, high] = [wide, high].map(|side| (*side as f64 / scale.max(0.5)) as i32);
        fit_width = fit_width.min(wide - BESIDE);
        fit_height = fit_height.min(high - ABOVE_AND_BELOW);
    }
    (fit_width.max(SMALLEST.0), fit_height.max(SMALLEST.1))
}

pub fn open(title: &str, width: i32, height: i32) -> bool {
    let (width, height) = fitting((width, height), &screen::all());
    let opened = ui::open(Wish {
        key: WINDOW,
        title,
        w: width,
        h: height,
        min: (width, height),
        max: (width, height),
        parent: 0,
        full: false,
        borderless: true,
    });
    if opened {
        ui::with(|ui| ui.set_icon(WINDOW, "yx"));
    }
    opened
}

pub fn size() -> Option<Size> {
    ui::with(|ui| {
        let area = &ui.win(WINDOW)?.area;
        let (wide, high) = area.size();
        Some(Size {
            wide: wide as i32,
            high: high as i32,
            scale: area.scale(),
        })
    })
}

pub fn ready() -> bool {
    ui::with(|ui| ui.win(WINDOW).is_some_and(|window| window.ready))
}

pub fn show(pixels: &[u32], size: Size) -> bool {
    ui::show(WINDOW, pixels, size.wide, size.high)
}

pub fn show_hand(hand: bool) {
    ui::with(|ui| {
        ui.cursor = if hand {
            Cursor::Shape(HAND)
        } else {
            Cursor::Arrow
        };
        ui.update_cursor();
    });
}

pub fn start_move() {
    ui::with(|ui| ui.start_move(WINDOW));
}

pub fn inputs() -> Vec<Input> {
    let raw = ui::with(|ui| std::mem::take(&mut ui.out));
    raw.into_iter().filter_map(translate).collect()
}

fn translate(raw: Raw) -> Option<Input> {
    Some(match raw {
        Raw::Close { .. } => Input::Close,
        Raw::Draw { .. } | Raw::Resized { .. } | Raw::Scale { .. } => Input::Redraw,
        Raw::Leave { .. } => Input::Leave,
        Raw::Enter { x, y, .. } | Raw::Motion { x, y, .. } => Input::Move(x, y),
        Raw::Button {
            n: 0, down, x, y, ..
        } => Input::Button(down, x, y),
        Raw::Scroll { dy, precise, .. } => Input::Wheel(-dy * if precise { 1.0 } else { A_NOTCH }),
        Raw::Key {
            code,
            down: true,
            again,
            flags,
            ..
        } if !again || MAY_REPEAT.contains(&code) => Input::Key(code, flags & SHIFT != 0),
        _ => return None,
    })
}

fn test_input() -> Option<&'static File> {
    const NEVER_WAIT: i32 = 0o4000;
    static COMMANDS: OnceLock<Option<File>> = OnceLock::new();
    let open = || {
        OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(NEVER_WAIT)
            .open(std::env::var_os("YX_TEST_INPUT")?)
            .ok()
    };
    COMMANDS.get_or_init(open).as_ref()
}

fn obey(mut commands: &File) {
    let mut buffer = [0; 4096];
    let count = commands.read(&mut buffer).unwrap_or(0);
    for line in String::from_utf8_lossy(&buffer[..count]).lines() {
        if line == "quit" {
            std::process::exit(0);
        }
        event::act(line);
    }
}

pub fn wait(mut bell: &PipeReader, milliseconds: i32) {
    if !wl::before_sleep() {
        return;
    }
    let commands = test_input();
    let files = [
        wl::connection_fd(),
        bell.as_raw_fd(),
        commands.map_or(-1, |file| file.as_raw_fd()),
    ];
    let [desktop, rung, commanded] = wait_for(files, milliseconds);
    wl::after_sleep(desktop);
    if rung {
        bell.read(&mut [0; 64]).ok();
    }
    if let Some(commands) = commands.filter(|_| commanded) {
        obey(commands);
    }
}

#[cfg(test)]
#[test]
fn the_window_fits_the_screen() {
    let wished = (920, 580);
    assert_eq!(fitting(wished, &[]), wished);
    assert_eq!(fitting(wished, &[(1920, 1080, 1.0, 60.0)]), wished);
    assert_eq!(fitting(wished, &[(1366, 768, 1.0, 60.0)]), wished);
    assert_eq!(fitting(wished, &[(1280, 720, 1.5, 60.0)]), (837, 432));
    assert_eq!(fitting(wished, &[(3840, 2160, 4.0, 60.0)]), (920, 492));
    assert_eq!(fitting(wished, &[(800, 480, 1.0, 60.0)]), (784, 432));
}
