use crate::order::*;
use std::fs;
use std::io::{PipeReader, PipeWriter, Write};
use std::path::PathBuf;
use std::process::exit;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::hardware::Hardware;
use super::history::{self, Session};
use super::last;
use super::measure::{self, Speed};
use super::picked::{Facts, Picked, Reason, Way};
use super::renew::{self, News};
use super::roblox::{latest, megabytes, Place, Server, Step};
use super::settings::{roblox_files, Graphics, Microphone, Rate, Settings, Start};
use super::system::{self, desk, player};
use super::tips::{self, State};
use super::tune::{Mode, Places, Tuning};
use super::{explain, Fallible, Running};
use crate::files::{self, data_dir};
use crate::net::game::Game;
use crate::power::{self, Power};
use crate::words::{self, say, Language};

pub const LOOKING: &str = "Looking for updates";
pub const STARTING: &str = "Starting Roblox";

#[derive(Clone, PartialEq, Debug)]
pub enum View {
    Ready,
    Busy(String, Option<f64>),
    Playing,
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Play,
    LastGame,
    Mode(Mode),
    FarView(bool),
    Graphics(Graphics),
    Sharpness(Option<u32>),
    Rate(Rate),
    Counter(bool),
    SavesBattery(bool),
    Measure,
    NearServers(bool),
    Microphone(Microphone),
    Vr(bool),
    Start(Start),
    Language(Option<Language>),
    OwnUpdates(bool),
    Links(bool),
    LowMemory(bool),
    Page(&'static str),
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Past {
    pub game: Option<Game>,
    pub games: Vec<Session>,
}

pub struct Board {
    state: Mutex<(View, String)>,
    settings: Mutex<Settings>,
    hardware: OnceLock<Hardware>,
    speed: Mutex<Option<Speed>>,
    measuring: Mutex<()>,
    changed: AtomicBool,
    stuck: AtomicBool,
    pressed: AtomicBool,
    may_stay: AtomicBool,
    beside: AtomicBool,
    checked: Mutex<Option<Instant>>,
    past: Mutex<Past>,
    news: Mutex<Option<String>>,
    ring: PipeWriter,
    pub bell: PipeReader,
    link: Mutex<Option<String>>,
    place: Place,
}

impl Board {
    pub fn new(link: Option<String>) -> &'static Board {
        let (bell, ring) = std::io::pipe().expect("no pipe");
        let place = Place::usual();
        let settings = Settings::load();
        words::choose(settings.language);
        let note = match place.version() {
            Some(version) => format!("Roblox {version}"),
            None => say!("About 170 MB, from Roblox's own servers."),
        };
        Box::leak(Box::new(Board {
            state: Mutex::new((View::Ready, note)),
            settings: Mutex::new(settings),
            hardware: OnceLock::new(),
            speed: Mutex::new(None),
            measuring: Mutex::new(()),
            changed: AtomicBool::new(false),
            stuck: AtomicBool::new(false),
            pressed: AtomicBool::new(false),
            may_stay: AtomicBool::new(false),
            beside: AtomicBool::new(false),
            checked: Mutex::new(None),
            past: Mutex::new(Past::default()),
            news: Mutex::new(None),
            ring,
            bell,
            link: Mutex::new(link),
            place,
        }))
    }

    pub fn look(&self) -> (View, String) {
        self.state.lock().unwrap().clone()
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn past(&self) -> Past {
        self.past.lock().unwrap().clone()
    }

    pub fn news(&self) -> Option<String> {
        self.news.lock().unwrap().clone()
    }

    pub fn may_stay(&self) {
        self.may_stay.store(true, Release);
    }

    fn stays(&self) -> bool {
        self.may_stay.load(Acquire) && self.settings().start == Start::Both
    }

    pub fn look_back(&self) {
        let game = last::game();
        let games = self.harvest(game.as_ref());
        *self.past.lock().unwrap() = Past { game, games };
        self.ring();
    }

    fn harvest(&self, game: Option<&Game>) -> Vec<Session> {
        history::harvest(
            &last::log_file(),
            last::universe(),
            game.map_or("", |game| &game.name),
            self.places().by_hand(),
        )
    }

    fn places(&self) -> Places {
        Places {
            settings: roblox_files().join("GlobalBasicSettings_13.xml"),
            app: self.place.app(),
            notes: data_dir().join("tuning"),
        }
    }

    pub fn renew(&self) {
        if !self.settings().own_updates {
            return;
        }
        let news = renew::look_in_a_process_of_its_own().map(|news| match news {
            News::Renewed(version) => say!("yx {} is here and starts next time.", version),
            News::Elsewhere(version) => say!("yx {} is out.", version),
        });
        if news.is_some() {
            *self.news.lock().unwrap() = news;
            self.ring();
        }
    }

    pub fn hardware(&self) -> Option<&Hardware> {
        self.hardware.get()
    }

    pub fn read_hardware(&self) -> &Hardware {
        let hardware = self.hardware.get_or_init(system::hardware::read);
        self.ring();
        hardware
    }

    pub fn speed(&self) -> Option<Speed> {
        *self.speed.lock().unwrap()
    }

    pub fn measures(&self) -> bool {
        self.measuring.try_lock().is_err()
    }

    pub fn measure(&self, again: bool) {
        let card = self.read_hardware().card.as_ref();
        let turn = self.measuring.lock().unwrap();
        if self.speed().is_some() && !again {
            return;
        }
        let known = measure::known(card).filter(|_| !again);
        let speed = known.or_else(|| {
            if self.running() {
                return None;
            }
            self.ring();
            let keep = power::look() != Power::BatteryRunsDown;
            measure::understand(card, &system::hardware::measure()?, keep)
        });
        if speed.is_some() {
            *self.speed.lock().unwrap() = speed;
        }
        drop(turn);
        self.ring();
    }

    fn facts(&self) -> Option<Facts> {
        let hardware = self.hardware()?.clone();
        let places = self.places();
        let past = self.past();
        let same_game = |game: &&Game| {
            let link = self.link.lock().unwrap();
            link.as_deref() == Some(game.link().as_str())
        };
        let joins_the_last_game = past.game.as_ref().filter(same_game).is_some();
        Some(Facts {
            vulkan_failed: vulkan_failed_with(&hardware),
            hardware,
            speed: self.speed(),
            history: past.games,
            universe: joins_the_last_game.then(last::universe).flatten(),
            tuned: places.tuned_level(),
            by_hand: places.by_hand(),
            most: places.most(),
            on_battery: power::look() == Power::BatteryRunsDown,
        })
    }

    pub fn picked(&self) -> Option<Picked> {
        Some(Picked::new(&self.settings(), &self.facts()?))
    }

    pub fn recall_the_speed(&self) {
        let card = self.read_hardware().card.as_ref();
        let known = measure::known(card);
        *self.speed.lock().unwrap() = known;
    }

    pub fn tips_without_measuring(&self) -> Vec<String> {
        self.recall_the_speed();
        self.look_back();
        self.tips(&system::state::look())
    }

    pub fn tips(&self, state: &State) -> Vec<String> {
        let settings = self.settings();
        let Some(facts) = self.facts() else {
            return vec![];
        };
        tips::tips(&settings, &facts, &Picked::new(&settings, &facts), state)
    }

    pub fn installed(&self) -> bool {
        self.place.app().is_dir()
    }

    pub fn version(&self) -> Option<String> {
        self.place.version()
    }

    pub fn running(&self) -> bool {
        player::runs(&self.place.app())
    }

    pub fn stuck(&self) -> bool {
        self.stuck.load(Acquire)
    }

    pub fn changed(&self) -> bool {
        self.changed.swap(false, AcqRel)
    }

    fn ring(&self) {
        if !self.changed.swap(true, AcqRel) {
            (&self.ring).write_all(b"!").ok();
        }
    }

    fn show(&self, view: View) {
        let mut state = self.state.lock().unwrap();
        if state.0 != view {
            state.0 = view;
            drop(state);
            self.ring();
        }
    }

    fn show_busy(&self, text: &str) {
        self.show(View::Busy(words::translated(text).into(), None));
    }

    fn note(&self, text: String) {
        let mut state = self.state.lock().unwrap();
        if state.1 != text {
            state.1 = text;
            drop(state);
            self.ring();
        }
    }

    fn change(&self, change: impl FnOnce(&mut Settings)) {
        let settings = {
            let mut settings = self.settings.lock().unwrap();
            change(&mut settings);
            settings.clone()
        };
        settings.save();
        self.ring();
    }

    fn begin(&'static self) {
        self.pressed.store(true, Release);
        self.show_busy(LOOKING);
        std::thread::spawn(|| self.measure(false));
        std::thread::spawn(|| match self.play() {
            Ok(()) if self.stays() => self.stay_beside(),
            Ok(()) => {
                if self.settings().own_updates {
                    renew::leave_a_process_looking();
                }
                exit(0)
            }
            Err(reason) => {
                eprintln!("yx: {reason}");
                self.pressed.store(false, Release);
                self.show(View::Failed(reason));
            }
        });
    }

    fn stay_beside(&self) {
        *self.link.lock().unwrap() = None;
        self.pressed.store(false, Release);
        self.show(View::Playing);
        if self.beside.swap(true, AcqRel) {
            return;
        }
        player::wait_for_the_end(&self.place.app());
        self.beside.store(false, Release);
        if self.look().0 == View::Playing {
            self.show(View::Ready);
        }
        self.look_back();
    }

    #[cfg(target_os = "macos")]
    pub fn follow(&'static self, link: String) {
        if !matches!(self.look().0, View::Busy(..)) {
            *self.link.lock().unwrap() = Some(link);
            self.begin();
        }
    }

    pub fn act(&'static self, act: Act) {
        match act {
            Act::Play => self.begin(),
            Act::LastGame => {
                if let Some(game) = self.past().game {
                    *self.link.lock().unwrap() = Some(game.link());
                    self.begin();
                }
            }
            Act::Mode(mode) => {
                if let Err(error) = self.places().choose_anew() {
                    eprintln!("yx: the choice could not be noted: {error}");
                }
                self.change(|settings| {
                    settings.mode = mode;
                    if mode == Mode::Fps {
                        settings.rate = Rate::Unlimited;
                    }
                });
            }
            Act::FarView(on) => self.change(|settings| settings.far_view = on),
            Act::Graphics(graphics) => {
                fs::remove_file(note_of_a_failed_start()).ok();
                self.change(|settings| {
                    settings.graphics = graphics;
                    settings.vr &= graphics != Graphics::OpenGl;
                });
            }
            Act::Sharpness(percent) => self.change(|settings| settings.sharpness = percent),
            Act::Rate(rate) => self.change(|settings| settings.rate = rate),
            Act::Counter(on) => self.change(|settings| settings.counter = on),
            Act::SavesBattery(on) => self.change(|settings| settings.saves_battery = on),
            Act::Measure => {
                std::thread::spawn(|| self.measure(true));
            }
            Act::NearServers(on) => self.change(|settings| settings.near_servers = on),
            Act::Microphone(answer) => {
                std::fs::remove_file(files::microphone_answer()).ok();
                self.change(|settings| settings.microphone = answer);
            }
            Act::Vr(on) => {
                if on && system::vr_software().is_none() {
                    self.note(say!(
                        "yx finds no VR software. Set up SteamVR, Monado or WiVRn first."
                    ));
                }
                self.change(|settings| {
                    settings.vr = on;
                    if on && settings.graphics == Graphics::OpenGl {
                        settings.graphics = Graphics::Auto;
                    }
                });
            }
            Act::Start(start) => self.change(|settings| settings.start = start),
            Act::Language(language) => {
                words::choose(language);
                self.change(|settings| settings.language = language);
            }
            Act::OwnUpdates(on) => self.change(|settings| settings.own_updates = on),
            Act::Links(on) => self.take_links(on),
            Act::LowMemory(on) => self.change(|settings| settings.low_memory = on),
            Act::Page(url) => {
                let exe = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("yx"));
                let _ = std::process::Command::new(exe).arg(url).spawn();
            }
        }
    }

    pub fn settle_in(&self) {
        let write_entry = |links| {
            if let Err(error) = desk::menu(links) {
                eprintln!("yx: the menu entry could not be written: {error}");
            }
        };
        if Settings::file().exists() {
            if desk::in_menu() {
                write_entry(self.settings().links);
            }
        } else if desk::links_go_to().is_none() || desk::links_are_ours() {
            self.take_links(true);
        } else {
            write_entry(false);
            self.change(|_| {});
        }
    }

    pub fn setup(&self) -> Fallible<bool> {
        let settings = self.settings();
        let links = settings.links || desk::links_go_to().is_none();
        desk::take_links(links, settings.links_before.as_deref())
            .map_err(|error| error.to_string())?;
        self.change(|settings| settings.links = links);
        Ok(links)
    }

    fn take_links(&self, on: bool) {
        let now = desk::links_go_to();
        let mut before = self.settings().links_before;
        if on && !desk::links_are_ours() {
            before = now;
        }
        match desk::take_links(on, before.as_deref()) {
            Ok(()) => self.change(|settings| {
                settings.links = on;
                settings.links_before = before.filter(|_| on);
            }),
            Err(error) => {
                self.note(say!("The desktop's settings cannot be changed: {}", error));
            }
        }
    }

    pub fn keep_up_to_date(&self) {
        let Some(version) = self.version() else {
            return;
        };
        let Ok(newest) = latest(&Server::official(), 15.0) else {
            return;
        };
        if self.place.has(&newest) {
            *self.checked.lock().unwrap() = Some(Instant::now());
            return self.note(say!("Roblox {} is up to date.", version));
        }
        let _lock = player::start_lock();
        if self.running() {
            return self.note(say!("An update is ready. It comes with the next start."));
        }
        match self.place.install(&newest, &|step| self.step_behind(step)) {
            Ok(()) => {
                *self.checked.lock().unwrap() = Some(Instant::now());
                self.note(say!("Updated to Roblox {}.", newest.version));
            }
            Err(error) => {
                eprintln!("yx: the update did not work: {error}");
                self.note(say!("The update did not work. Play tries it again."));
            }
        }
    }

    fn just_checked(&self) -> bool {
        const FRESH: Duration = Duration::from_secs(600);
        let checked = self.checked.lock().unwrap();
        checked.is_some_and(|checked| checked.elapsed() < FRESH)
    }

    fn step_behind(&self, step: Step) {
        if self.pressed.load(Acquire) {
            return self.step(step);
        }
        self.note(match step {
            Step::Loading(_, 0) => say!("Updating Roblox"),
            Step::Loading(done, total) => say!(
                "Updating Roblox: {} of {} MB",
                megabytes(done),
                megabytes(total)
            ),
            Step::Unpacking(done, total) => {
                say!(
                    "Updating Roblox: unpacking, {} %",
                    done * 100 / total.max(1)
                )
            }
        });
    }

    pub fn update(&self, tell: &(dyn Fn(Step) + Sync)) -> Fallible<()> {
        let newest = latest(&Server::official(), 15.0)?;
        if !self.place.has(&newest) {
            self.place.install(&newest, tell)?;
        }
        Ok(())
    }

    pub fn step(&self, step: Step) {
        let part = |done: u64, total: u64| {
            (total > 0).then(|| (done as f64 / total as f64 * 400.0).floor() / 400.0)
        };
        self.show(match step {
            Step::Loading(_, 0) => View::Busy(say!("Downloading"), None),
            Step::Loading(done, total) => View::Busy(
                say!("Downloading {} of {} MB", megabytes(done), megabytes(total)),
                part(done, total),
            ),
            Step::Unpacking(done, total) => View::Busy(say!("Unpacking"), part(done, total)),
        });
    }

    fn play(&self) -> Fallible<()> {
        if self.stuck.swap(false, AcqRel) {
            self.end()?;
        }
        if self.hand_over()? {
            return Ok(());
        }

        let installed = self.installed();
        if installed && self.just_checked() {
            self.show_busy(STARTING);
            return self.start();
        }
        self.show_busy(LOOKING);
        match latest(&Server::official(), if installed { 4.0 } else { 15.0 }) {
            Ok(newest) => {
                if !self.place.has(&newest) {
                    self.place.install(&newest, &|step| self.step(step))?;
                    self.note(format!("Roblox {}", newest.version));
                }
            }
            Err(error) if installed => eprintln!("yx: {error} Starting the version that is here."),
            Err(error) => return Err(error),
        }
        self.show_busy(STARTING);
        self.start()
    }

    fn hand_over(&self) -> Fallible<bool> {
        let stuck = |reason: String| {
            self.stuck.store(true, Release);
            Err(reason)
        };
        let link = self.link.lock().unwrap().clone();
        match player::ask(&self.place.app(), link.as_deref()) {
            Running::No => Ok(false),
            Running::Open => {
                if link.is_none() && !self.stays() {
                    self.show_busy(&say!("Roblox is already open"));
                    std::thread::sleep(Duration::from_millis(1500));
                }
                Ok(true)
            }
            Running::Closing => {
                self.end()?;
                Ok(false)
            }
            Running::Silent => stuck(say!("Roblox is running, but does not answer.")),
            Running::Old => stuck(say!(
                "Roblox still runs from before the last update of yx. If you do not see its window, \
                 restart it."
            )),
        }
    }

    fn end(&self) -> Fallible<()> {
        self.show_busy(&say!("Closing the last Roblox"));
        player::end(&self.place.app()).inspect_err(|_| self.stuck.store(true, Release))
    }

    fn start(&self) -> Fallible<()> {
        let _lock = player::start_lock();
        if self.hand_over()? {
            return Ok(());
        }
        let Err(error) = self.launch() else {
            return Ok(());
        };
        if self.works_with_opengl(&error) {
            return Ok(());
        }
        let Some(before) = self.place.go_back() else {
            return Err(error);
        };
        eprintln!("yx: {error}");
        self.note(say!("The new Roblox did not open."));
        self.show_busy(&say!("Trying Roblox {}", before));
        let result = self.launch();
        if result.is_err() {
            self.place.undo_going_back();
        }
        result
    }

    fn works_with_opengl(&self, error: &str) -> bool {
        let chosen_by_yx = self
            .picked()
            .is_some_and(|picked| (picked.way, picked.reason) == (Way::Vulkan, Reason::Fastest));
        if cfg!(target_os = "macos") || !chosen_by_yx {
            return false;
        }
        let Some(card) = self.hardware().and_then(card_and_driver) else {
            return false;
        };
        eprintln!("yx: {error} Trying OpenGL.");
        self.show_busy(&say!("Trying OpenGL"));
        let note = note_of_a_failed_start();
        if fs::write(&note, card).is_err() {
            return false;
        }
        let works = self.launch().is_ok();
        if !works {
            fs::remove_file(note).ok();
        }
        works
    }

    fn launch(&self) -> Fallible<()> {
        let settings = self.settings();
        self.measure(false);
        let games = self.harvest(None);
        self.past.lock().unwrap().games = games;
        let Some(picked) = self.picked() else {
            return Err("The hardware cannot be read.".into());
        };
        if let Err(error) = self.tune(&settings, &picked) {
            let reason = explain(&error);
            eprintln!("yx: Roblox's graphics settings could not be changed: {reason}");
            self.note(reason);
        }
        let link = self.link.lock().unwrap().clone();
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        let link = if settings.near_servers {
            near_server_link(link.as_deref()).or(link)
        } else {
            link
        };
        let hardware = self.read_hardware();
        let card_cap = if settings.low_memory {
            Some(2048)
        } else {
            hardware.card.as_ref().and_then(|card| {
                (!card.shares_memory && card.memory >= (3 << 30))
                    .then(|| ((card.memory / 2).clamp(2 << 30, 4 << 30)) >> 20)
            })
        };
        if player::launch(
            &self.place.app(),
            link.as_deref(),
            &settings,
            &picked,
            card_cap,
        )? {
            self.place.opened();
        }
        Ok(())
    }

    fn tune(&self, settings: &Settings, picked: &Picked) -> std::io::Result<()> {
        let places = self.places();
        player::limit_frames(settings.rate, &places.settings)?;
        let hardware = self.read_hardware();
        let tuning = picked.choice.map(|_| {
            let (mode, level) = if settings.low_memory {
                (Mode::Fps, 1)
            } else {
                (settings.mode, picked.level())
            };
            Tuning::new(mode, level, hardware)
        });
        places.apply(tuning.as_ref())
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn near_server_link(link: Option<&str>) -> Option<String> {
    let link = link?;
    if ["gameInstanceId=", "accessCode=", "privateServerLinkCode=", "linkCode="]
        .into_iter()
        .any(|part| link.contains(part))
    {
        return None;
    }
    let place = link.split("placeId=").nth(1)?.split(['&', '#', '?', ' ', '/']).next()?.parse::<u64>().ok()?;
    static KNOWN: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<u64, (f64, String)>>> =
        std::sync::OnceLock::new();
    const FRESH: f64 = 120.0;
    let now = crate::mac::appkit::ui::now();
    let known = KNOWN.get_or_init(Default::default);
    if let Ok(mut map) = known.lock() {
        if let Some((saw, link)) = map.get(&place) {
            if now - saw < FRESH {
                return Some(link.clone());
            }
        }
        let service = crate::mac::site::Service::new(vec![]);
        let servers = crate::mac::net::games::servers(&service, place, crate::mac::net::games::Kind::Public).ok()?;
        let server = crate::mac::net::games::best_first(servers)
            .into_iter()
            .find(|server| !server.id.is_empty() && server.playing + 1 < server.room)?;
        let picked = server.link(place);
        map.insert(place, (now, picked.clone()));
        Some(picked)
    } else {
        None
    }
}

fn note_of_a_failed_start() -> PathBuf {
    data_dir().join("vulkan-did-not-start")
}

fn card_and_driver(hardware: &Hardware) -> Option<String> {
    let card = hardware.card.as_ref()?;
    Some(format!("{}\n{}\n", card.name, card.driver))
}

fn vulkan_failed_with(hardware: &Hardware) -> bool {
    let noted = fs::read_to_string(note_of_a_failed_start()).ok();
    noted.is_some() && noted == card_and_driver(hardware)
}
