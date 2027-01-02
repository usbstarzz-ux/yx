use std::fs::{self, File};
use std::io::{PipeReader, PipeWriter, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::cards;
use super::facts::cores_with_most_cache;
use super::wait_for;
use crate::files::own_temporary;
use crate::launcher::picked::{Picked, Reason, Way};
use crate::launcher::roblox::id_of;
use crate::launcher::settings::{Rate, Settings};
use crate::launcher::tune::{lift_frame_limit, Mode};
use crate::launcher::{history, last, Fallible, Running};
use crate::mac::appkit::door::{self, State};
use crate::sys::file_for_the_end_of;
use crate::words;

const F_SETFD: i32 = 2;
const SIGKILL: i32 = 9;
const SIGTERM: i32 = 15;
const CPU_ROOT: &str = "/sys/devices/system/cpu";

extern "C" {
    fn fcntl(file: i32, what: i32, ...) -> i32;
    fn kill(process: i32, signal: i32) -> i32;
    fn sched_setaffinity(process: i32, size: usize, mask: *const u64) -> i32;
}

pub fn runs(app: &Path) -> bool {
    id_of(app).is_some_and(|id| door::runs(&id))
}

pub fn ask(app: &Path, link: Option<&str>) -> Running {
    let Some(id) = id_of(app) else {
        return Running::No;
    };
    let mut state = door::knock(&id, link.unwrap_or(""));
    let begun = Instant::now();
    while state == State::Hidden && begun.elapsed().as_secs() < 3 {
        std::thread::sleep(Duration::from_millis(100));
        state = door::look(&id);
    }
    match state {
        State::Gone => Running::No,
        State::Open => Running::Open,
        State::Hidden | State::Ending => Running::Closing,
        State::Silent => Running::Silent,
        State::Old => Running::Old,
    }
}

pub fn end(app: &Path) -> Fallible<()> {
    let Some(id) = &id_of(app) else {
        return Ok(());
    };
    let Some(pid) = door::pid(id) else {
        return Ok(());
    };
    let ends_within = |seconds| {
        let begun = Instant::now();
        while begun.elapsed().as_secs() < seconds {
            if door::pid(id) != Some(pid) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    };

    door::dismiss(id);
    if ends_within(6) {
        return Ok(());
    }
    for signal in [SIGTERM, SIGKILL] {
        if door::pid(id) == Some(pid) {
            eprintln!("yx: the running Roblox did not end by itself (signal {signal})");
            unsafe {
                kill(pid, signal);
            }
        }
        if ends_within(2) {
            return Ok(());
        }
    }
    Err("The running Roblox cannot be ended.".into())
}

pub fn wait_for_the_end(app: &Path) {
    let Some(id) = id_of(app) else {
        return;
    };
    while let Some(pid) = door::pid(&id) {
        match file_for_the_end_of(pid) {
            Ok(file) => {
                wait_for([file.as_raw_fd()], -1);
            }
            Err(_) => std::thread::sleep(Duration::from_secs(1)),
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

pub fn limit_frames(rate: Rate, roblox_settings: &Path) -> std::io::Result<()> {
    if matches!(rate, Rate::Unlimited | Rate::Most(241..)) {
        lift_frame_limit(roblox_settings)?;
    }
    Ok(())
}

fn remove_empty_folders_of_earlier_starts() {
    let folders = fs::read_dir(own_temporary().join("Roblox"));
    for entry in folders.into_iter().flatten().flatten() {
        fs::remove_dir(entry.path()).ok();
    }
}

pub fn launch(
    app: &Path,
    link: Option<&str>,
    settings: &Settings,
    picked: &Picked,
    card_cap: Option<u64>,
) -> Fallible<bool> {
    if runs(app) {
        return Ok(true);
    }
    let explain = |error: std::io::Error| error.to_string();
    let log = last::log_file();
    fs::create_dir_all(log.parent().unwrap()).map_err(explain)?;
    fs::rename(&log, log.with_file_name("roblox.old.log")).ok();
    let mut errors = File::create(&log).map_err(explain)?;
    let start = history::Start {
        level: picked.level(),
        few_effects: settings.mode == Mode::Fps,
        limited: picked.rate(settings) != Rate::Unlimited,
        opengl: picked.way == Way::OpenGl,
        tried: matches!(picked.reason, Reason::TriesOpenGl | Reason::OpenGlIsFaster),
    };
    errors.write_all(start.line().as_bytes()).map_err(explain)?;
    remove_empty_folders_of_earlier_starts();

    let (ready, signal) = std::io::pipe().map_err(explain)?;
    let mut child = command(app, link, settings, picked, card_cap, &signal)
        .stderr(errors)
        .spawn()
        .map_err(explain)?;
    drop(signal);
    if window_opens(app, ready) {
        std::thread::spawn(move || child.wait());
        return Ok(true);
    }

    let status = child.wait().map_err(explain)?;
    if status.success() && restarts(app, child.id()) {
        return Ok(false);
    }
    Err(format!(
        "Roblox ended before its window came up ({status}). See {}",
        with_tilde(&log)
    ))
}

fn variables(settings: &Settings, picked: &Picked, card_cap: Option<u64>) -> Vec<(&'static str, String)> {
    let on = |value: bool| if value { "on" } else { "off" };
    let percent = if settings.low_memory {
        50
    } else {
        picked.percent(settings)
    };
    let moves = !settings.low_memory && settings.sharpness.is_none() && picked.choice.is_some();
    let (metal, scale) = match picked.way {
        Way::Vulkan => ("1", if moves { "auto," } else { "" }),
        Way::OpenGl => ("0", ""),
    };
    let servers = if settings.near_servers { "near" } else { "any" };
    let battery = if settings.saves_battery {
        "save"
    } else {
        "full"
    };
    let full_power = match settings.mode {
        Mode::Auto => "needed",
        Mode::Fps => "on",
        _ => "off",
    };
    let mut variables = vec![
        ("YX_METAL", metal.into()),
        ("YX_FPS", picked.rate(settings).to_string()),
        ("YX_SCALE", format!("{scale}{percent}")),
        ("YX_GOAL", format!("{:.0}", picked.goal())),
        ("YX_COUNTER", on(settings.counter).into()),
        ("YX_MENUS", "calm".into()),
        ("YX_SERVERS", servers.into()),
        ("YX_MICROPHONE", settings.microphone.word().into()),
        ("YX_VR", on(settings.vr).into()),
        ("YX_FULL_POWER", full_power.into()),
        ("YX_LARGE_PAGES", "off".into()),
        ("YX_BATTERY", battery.into()),
        ("YX_LANGUAGE", words::chosen().code().into()),
        ("MALLOC_ARENA_MAX", "2".into()),
        ("MALLOC_MMAP_THRESHOLD_", "65536".into()),
        ("MALLOC_TRIM_THRESHOLD_", "65536".into()),
        ("MIMALLOC_ARENA_EAGER_COMMIT", "0".into()),
        ("MIMALLOC_EAGER_COMMIT", "0".into()),
        ("MIMALLOC_PURGE_DELAY", "0".into()),
        ("MIMALLOC_PAGE_RECLAIM_ON_FREE", "1".into()),
        ("MIMALLOC_PAGE_FULL_RETAIN", "0".into()),
        ("MIMALLOC_PAGE_COMMIT_ON_DEMAND", "1".into()),
    ];
    if let Some(cap) = card_cap {
        variables.push(("YX_CARD_MEMORY", cap.to_string()));
    }
    if picked.way == Way::OpenGl {
        variables.push(("mesa_glthread", "true".into()));
        if std::env::var_os("DRI_PRIME").is_none() {
            variables.extend(cards::variables_for_opengl());
        }
    }
    variables
}

fn command(
    app: &Path,
    link: Option<&str>,
    settings: &Settings,
    picked: &Picked,
    card_cap: Option<u64>,
    signal: &PipeWriter,
) -> Command {
    let this = std::env::current_exe()
        .ok()
        .filter(|path| path.exists())
        .unwrap_or("/proc/self/exe".into());
    let fd = signal.as_raw_fd();
    let mut command = Command::new(this);
    command
        .arg(app)
        .args(link)
        .env("YX_READY", fd.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .process_group(0);
    for (name, value) in variables(settings, picked, card_cap) {
        if std::env::var_os(name).is_none() {
            command.env(name, value);
        }
    }

    let threads = std::thread::available_parallelism().map_or(0, |count| count.get());
    let fast = matches!(settings.mode, Mode::Auto | Mode::Fps) && threads > 4;
    let cores = fast
        .then(cores_with_most_cache)
        .flatten()
        .and_then(|cores| cores_to_pin(Path::new(CPU_ROOT), cores, threads));
    let mut mask = [0u64; 16];
    for core in cores.unwrap_or_default() {
        if let Some(word) = mask.get_mut(core / 64) {
            *word |= 1 << (core % 64);
        }
    }
    unsafe {
        command.pre_exec(move || {
            if mask != [0; 16] {
                sched_setaffinity(0, size_of_val(&mask), mask.as_ptr());
            }
            match fcntl(fd, F_SETFD, 0) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            }
        });
    }
    command
}

fn cpu_numbers(list: &str) -> Vec<usize> {
    list.trim()
        .split(',')
        .filter_map(|part| {
            let (first, last) = part.split_once('-').unwrap_or((part, part));
            Some(first.trim().parse().ok()?..=last.trim().parse().ok()?)
        })
        .flatten()
        .collect()
}

fn cpu_capacity(root: &Path, cpu: usize) -> Option<u64> {
    fs::read_to_string(root.join(format!("cpu{cpu}/cpu_capacity")))
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn cores_to_pin(root: &Path, chosen: Vec<usize>, threads: usize) -> Option<Vec<usize>> {
    let online = fs::read_to_string(root.join("online"))
        .ok()
        .map(|text| cpu_numbers(&text));
    let mut cores: Vec<usize> = chosen.into_iter().filter(|core| *core < 1024).collect();
    if let Some(online) = &online {
        cores.retain(|core| online.contains(core));
    }
    cores.sort_unstable();
    cores.dedup();
    if cores.len() < 4 || cores.len() >= threads {
        return None;
    }
    if let Some(online) = online {
        let fastest = |list: &[usize]| list.iter().filter_map(|cpu| cpu_capacity(root, *cpu)).max();
        if let (Some(of_chosen), Some(of_all)) = (fastest(&cores), fastest(&online)) {
            if of_chosen < of_all {
                return None;
            }
        }
    }
    Some(cores)
}

fn window_opens(app: &Path, mut ready: PipeReader) -> bool {
    let id = id_of(app);
    loop {
        let [told] = wait_for([ready.as_raw_fd()], 1000);
        if told {
            return matches!(ready.read(&mut [0]), Ok(1));
        }
        let state = id.as_deref().map(door::look);
        if state == Some(State::Open) {
            return true;
        }
    }
}

fn restarts(app: &Path, child: u32) -> bool {
    let group = -(child as i32);
    let begun = Instant::now();
    while begun.elapsed().as_secs() < 180 && unsafe { kill(group, 0) } == 0 {
        if runs(app) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

pub fn start_lock() -> Option<File> {
    let lock = File::create(crate::files::run_folder("")?.join("start.lock")).ok()?;
    lock.lock().ok()?;
    Some(lock)
}

fn with_tilde(path: &Path) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    match path.strip_prefix(&home) {
        Ok(rest) if home.len() > 1 => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::hardware::Hardware;
    use crate::launcher::picked::Facts;
    use crate::launcher::settings::Graphics;

    #[test]
    fn what_the_game_is_told() {
        let facts = Facts {
            hardware: Hardware {
                memory: 16 << 30,
                ..Hardware::default()
            },
            ..Facts::default()
        };
        let value = |settings: &Settings, name: &str| {
            let picked = Picked::new(settings, &facts);
            let variables = variables(settings, &picked, None);
            let found = variables.into_iter().find(|(key, _)| *key == name);
            found.map_or("-".to_string(), |(_, value)| value)
        };
        let auto = Settings {
            graphics: Graphics::Vulkan,
            ..Settings::default()
        };
        assert!(value(&auto, "YX_SCALE").starts_with("auto,"));
        for (name, expected) in [
            ("YX_METAL", "1"),
            ("YX_SERVERS", "near"),
            ("YX_FPS", "60"),
            ("YX_LARGE_PAGES", "off"),
            ("YX_FULL_POWER", "needed"),
            ("YX_BATTERY", "save"),
            ("YX_COUNTER", "off"),
            ("MALLOC_ARENA_MAX", "2"),
            ("MALLOC_MMAP_THRESHOLD_", "65536"),
            ("MALLOC_TRIM_THRESHOLD_", "65536"),
            ("MIMALLOC_ARENA_EAGER_COMMIT", "0"),
            ("MIMALLOC_EAGER_COMMIT", "0"),
            ("MIMALLOC_PURGE_DELAY", "0"),
            ("MIMALLOC_PAGE_RECLAIM_ON_FREE", "1"),
            ("MIMALLOC_PAGE_FULL_RETAIN", "0"),
            ("MIMALLOC_PAGE_COMMIT_ON_DEMAND", "1"),
            ("mesa_glthread", "-"),
        ] {
            assert_eq!(value(&auto, name), expected, "{name}");
        }
        let own = Settings {
            mode: Mode::Own,
            graphics: Graphics::OpenGl,
            sharpness: Some(75),
            ..Settings::default()
        };
        for (name, expected) in [
            ("YX_METAL", "0"),
            ("YX_SCALE", "75"),
            ("YX_LARGE_PAGES", "off"),
            ("mesa_glthread", "true"),
        ] {
            assert_eq!(value(&own, name), expected, "{name}");
        }
    }

    #[test]
    fn pins_only_fast_cores() {
        let root = std::env::temp_dir().join(format!("yx-pin-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("online"), "0-7\n").unwrap();
        for cpu in 0..8 {
            let folder = root.join(format!("cpu{cpu}"));
            fs::create_dir_all(&folder).unwrap();
            let capacity = if cpu < 4 { 1024 } else { 512 };
            fs::write(folder.join("cpu_capacity"), format!("{capacity}\n")).unwrap();
        }
        assert_eq!(
            cores_to_pin(&root, (0..4).collect(), 8),
            Some((0..4).collect())
        );
        assert_eq!(cores_to_pin(&root, (4..8).collect(), 8), None);
        assert_eq!(cores_to_pin(&root, (0..8).collect(), 8), None);
        assert_eq!(cores_to_pin(&root, vec![0, 1, 2], 8), None);
        assert_eq!(
            cores_to_pin(&root, (0..4).chain(8..10).collect(), 8),
            Some((0..4).collect())
        );
        assert_eq!(cores_to_pin(&root, (0..4).collect(), 4), None);
        fs::remove_dir_all(root).unwrap();
    }
}
