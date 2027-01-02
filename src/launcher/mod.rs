mod art;
mod auto;
mod board;
mod hardware;
mod history;
mod last;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod measure;
mod picked;
mod renew;
mod report;
mod roblox;
mod settings;
mod sha256;
mod tips;
mod tune;
#[cfg(test)]
mod typical;
mod wall;
mod window;
mod zip;

use std::io::{IsTerminal, Write};
use std::process::exit;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::words::translated;
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub use art::logo;
pub use auto::least_percent;
use board::{Act, Board, View, LOOKING, STARTING};
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;
use renew::News;
use roblox::Step;
use settings::Start;
use system::{
    check,
    hardware::{print_card, print_speed},
};
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub use wall::letter;

type Fallible<T> = Result<T, String>;

pub enum Running {
    No,
    Open,
    Closing,
    Silent,
    Old,
}

fn explain(error: &std::io::Error) -> String {
    const NO_SPACE: i32 = 28;
    if error.raw_os_error() == Some(NO_SPACE) {
        return "There is not enough space on the disk.".into();
    }
    system::explain(error).unwrap_or_else(|| error.to_string())
}

const CLEAR_LINE: &str = "\r\x1b[K";
const WORDS: [&str; 8] = [
    "launcher", "play", "update", "setup", "check", "card", "measure", "report",
];

pub fn wanted(args: &[String]) -> bool {
    match args.first() {
        Some(arg) => WORDS.contains(&arg.as_str()) || is_link(arg),
        None => true,
    }
}

fn is_link(text: &str) -> bool {
    let text = text.to_lowercase();
    let roblox = text.starts_with("roblox-player:") || text.starts_with("roblox:");
    let page = ["https://www.roblox.com/", "https://web.roblox.com/", "https://roblox.com/"]
        .iter()
        .any(|site| text.starts_with(site));
    (roblox || page) && !text.contains(char::is_control)
}

pub fn run(args: &[String]) -> ! {
    #[cfg(target_os = "macos")]
    if args.is_empty() {
        if let Some(link) = system::pane::link_from_outside() {
            run(&[link]);
        }
    }
    match args.first().map(|arg| arg.as_str()) {
        Some("check") => {
            let tips = || Board::new(None).tips_without_measuring();
            check::run(args.get(1).is_some_and(|arg| arg == "all"), tips)
        }
        Some("card") => {
            print_card();
            exit(0)
        }
        Some("measure") => {
            print_speed();
            exit(0)
        }
        Some("update") if args.get(2).is_some_and(|arg| arg == "quietly") => renew::look_quietly(),
        _ => {}
    }
    let link = args.iter().find(|arg| is_link(arg)).cloned();
    let board = Board::new(link);
    match args.first().map(|arg| arg.as_str()) {
        None => open(board),
        Some("launcher") => open_launcher(board, false),
        Some("setup") => setup(board),
        Some("update") => {
            let yx_works = update_yx();
            if args.get(1).is_none_or(|arg| arg != "yx") {
                update(board);
            }
            exit(!yx_works as i32)
        }
        Some("report") => report::run(board),
        Some(_) => play(board),
    }
}

fn open(board: &'static Board) -> ! {
    match board.settings().start {
        Start::Launcher => open_launcher(board, false),
        Start::Both => open_launcher(board, board.installed()),
        Start::Roblox => {
            board.settle_in();
            play(board)
        }
    }
}

fn open_launcher(board: &'static Board, with_roblox: bool) -> ! {
    board.may_stay();
    if with_roblox {
        board.act(Act::Play);
    }
    std::thread::spawn(move || {
        board.settle_in();
        if !with_roblox {
            board.keep_up_to_date();
        }
    });
    std::thread::spawn(|| {
        board.look_back();
        board.renew();
    });
    show_window(board)
}

fn update_yx() -> bool {
    match renew::look(true) {
        Ok(None) => println!("yx {} is up to date.", env!("CARGO_PKG_VERSION")),
        Ok(Some(News::Renewed(version))) => println!("yx {version} is installed."),
        Ok(Some(News::Elsewhere(version))) => {
            println!("yx {version} is out. Update it the way you installed it.")
        }
        Err(error) => {
            eprintln!("yx: {error}");
            return false;
        }
    }
    true
}

fn play(board: &'static Board) -> ! {
    board.act(Act::Play);
    let begun = Instant::now();
    loop {
        let patience = match board.look().0 {
            View::Busy(text, None) if text == translated(STARTING) => Duration::from_secs(5),
            View::Busy(text, None) if text == translated(LOOKING) => Duration::from_millis(1500),
            _ => break,
        };
        let left = patience.saturating_sub(begun.elapsed());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(Duration::from_millis(50)));
    }
    show_window(board)
}

fn setup(board: &Board) -> ! {
    let links = board.setup().unwrap_or_else(|error| fail(&error));
    println!("{}", system::IS_INSTALLED);
    if links {
        println!("It opens the Play links of Roblox's website.");
    }
    exit(0)
}

fn update(board: &Board) {
    if board.running() {
        fail("Roblox is running; close it first");
    }

    let terminal = std::io::stdout().is_terminal();
    let shown = Mutex::new(String::new());
    let tell = |step: Step| {
        board.step(step);
        let View::Busy(text, _) = board.look().0 else {
            return;
        };
        let mut shown = shown.lock().unwrap();
        if *shown == text {
            return;
        }
        if terminal {
            print!("{CLEAR_LINE}{text}");
            std::io::stdout().flush().ok();
        } else if text.split(' ').next() != shown.split(' ').next() {
            println!("{text}");
        }
        *shown = text;
    };
    if let Err(error) = board.update(&tell) {
        fail(&error);
    }

    if terminal {
        print!("{CLEAR_LINE}");
    }
    let version = board.version().unwrap_or_default();
    println!("Roblox {version} is up to date.");
}

fn show_window(board: &'static Board) -> ! {
    std::thread::spawn(|| board.measure(false));
    window::run(board);
    if let View::Failed(_) = board.look().0 {
        exit(1);
    }
    system::tell("yx cannot open its window", system::WHAT_A_WINDOW_NEEDS);
    std::thread::sleep(Duration::from_millis(500));
    exit(1)
}

#[cfg(target_os = "macos")]
pub fn write_bundle(folder: &std::path::Path) {
    if let Err(error) = system::bundle::write(folder) {
        fail(&error.to_string());
    }
}

fn fail(error: &str) -> ! {
    eprintln!("yx: {error}");
    exit(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_words() {
        let ours = |args: &[&str]| {
            let args: Vec<_> = args.iter().map(|arg| arg.to_string()).collect();
            wanted(&args)
        };
        assert!(ours(&[]));
        assert!(ours(&["play"]));
        assert!(ours(&["launcher"]));
        assert!(ours(&["roblox-player:1+launchmode:play"]));
        assert!(ours(&["Roblox://x"]));
        assert!(!ours(&["game.exe"]));
        assert!(!ours(&["/x/RobloxPlayer.app", "roblox:1"]));
        assert!(!ours(&["roblox"]));
        assert!(!is_link("roblox:a\nb"));
    }
}
