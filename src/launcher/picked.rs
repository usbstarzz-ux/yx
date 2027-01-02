use super::auto::{choose, learn, Bounds, Choice, Limit};
use super::hardware::{Class, Hardware};
use super::history::Session;
use super::measure::Speed;
use super::settings::{Graphics, Rate, Settings};
use super::tune::Mode;
use crate::words::say;

const ON_MACOS: bool = cfg!(target_os = "macos");
const PLENTY_OF_MEMORY: u64 = 11 << 30;
const LONG_ENOUGH: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Vulkan,
    OpenGl,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reason {
    Wished,
    Fastest,
    Headset,
    CardIsTooOld,
    DriverIsTooOld,
    DidNotStart,
    TriesOpenGl,
    OpenGlIsFaster,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub hardware: Hardware,
    pub speed: Option<Speed>,
    pub history: Vec<Session>,
    pub universe: Option<u64>,
    pub tuned: Option<u32>,
    pub by_hand: Option<u32>,
    pub most: Option<u32>,
    pub vulkan_failed: bool,
    pub on_battery: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    pub way: Way,
    pub reason: Reason,
    pub choice: Option<Choice>,
    pub by_hand: Option<u32>,
    pub plenty_of_memory: bool,
    pub stays_cool: bool,
    pub on_a_laptop: bool,
}

fn way(settings: &Settings, facts: &Facts) -> (Way, Reason) {
    if ON_MACOS {
        return (Way::Vulkan, Reason::Fastest);
    }
    if settings.vr {
        return (Way::Vulkan, Reason::Headset);
    }
    match settings.graphics {
        Graphics::Vulkan => (Way::Vulkan, Reason::Wished),
        Graphics::OpenGl => (Way::OpenGl, Reason::Wished),
        Graphics::Auto if facts.hardware.card.is_none() => (Way::OpenGl, Reason::CardIsTooOld),
        Graphics::Auto if facts.speed.is_some_and(|speed| speed.card.is_none()) => {
            (Way::OpenGl, Reason::DriverIsTooOld)
        }
        Graphics::Auto if facts.vulkan_failed => (Way::OpenGl, Reason::DidNotStart),
        Graphics::Auto => match opengl_in_the_last_games(facts) {
            OpenGl::MayHelp => (Way::OpenGl, Reason::TriesOpenGl),
            OpenGl::IsFaster => (Way::OpenGl, Reason::OpenGlIsFaster),
            OpenGl::IsNoHelp if tried_opengl(facts) => (Way::Vulkan, Reason::Fastest),
            OpenGl::IsNoHelp if intel_integrated_on_mesa(&facts.hardware) => {
                (Way::OpenGl, Reason::Fastest)
            }
            OpenGl::IsNoHelp => (Way::Vulkan, Reason::Fastest),
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum OpenGl {
    MayHelp,
    IsFaster,
    IsNoHelp,
}

fn intel_integrated_on_mesa(hardware: &Hardware) -> bool {
    hardware
        .card
        .as_ref()
        .is_some_and(|card| card.is_intel() && card.shares_memory && card.on_mesa())
}

fn tried_opengl(facts: &Facts) -> bool {
    facts
        .history
        .iter()
        .any(|game| game.tried && game.opengl && game.minutes >= LONG_ENOUGH)
}

fn opengl_in_the_last_games(facts: &Facts) -> OpenGl {
    const SLOW_GAMES_BEFORE_A_TRY: usize = 3;
    const MOST_TRIES: usize = 2;
    const CLEARLY_FASTER: f64 = 1.15;
    let driver = facts.hardware.card.as_ref().map_or("", |card| &card.driver);
    if !driver.contains("Mesa") {
        return OpenGl::IsNoHelp;
    }
    let games = facts.history.iter().rev();
    let games: Vec<&Session> = games.filter(|game| game.minutes >= LONG_ENOUGH).collect();
    let tries = games.iter().filter(|game| game.tried);
    let through_vulkan = || games.iter().filter(|game| !game.opengl);
    let is_faster = |try_out: &&&Session| {
        let before: Vec<_> = through_vulkan()
            .filter(|game| game.universe == try_out.universe && game.universe != 0)
            .map(|game| game.pictures)
            .take(SLOW_GAMES_BEFORE_A_TRY)
            .collect();
        let usual = before.iter().sum::<f64>() / before.len().max(1) as f64;
        (!before.is_empty()).then_some(try_out.pictures > CLEARLY_FASTER * usual)
    };
    match tries.clone().find_map(|game| is_faster(&game)) {
        Some(true) => return OpenGl::IsFaster,
        Some(false) => return OpenGl::IsNoHelp,
        None if tries.count() >= MOST_TRIES => return OpenGl::IsNoHelp,
        None => {}
    }
    let has_nothing_left_to_lower = |game: &&&Session| {
        game.pictures < 0.7 * 60.0
            && game.card_was_slow > 0.6
            && game.level <= 3
            && game.percent <= 75
            && !game.limited
    };
    let last: Vec<_> = through_vulkan().take(SLOW_GAMES_BEFORE_A_TRY).collect();
    let all_slow = last.iter().all(has_nothing_left_to_lower);
    if last.len() == SLOW_GAMES_BEFORE_A_TRY && all_slow {
        OpenGl::MayHelp
    } else {
        OpenGl::IsNoHelp
    }
}

pub fn got_hot(facts: &Facts) -> bool {
    const SHARE_THAT_COUNTS: f64 = 0.2;
    const LAST_GAMES: usize = 10;
    let last = facts.history.iter().rev().take(LAST_GAMES);
    last.filter(|game| game.minutes >= 3.0)
        .any(|game| game.hot >= SHARE_THAT_COUNTS)
}

impl Picked {
    pub fn new(settings: &Settings, facts: &Facts) -> Picked {
        let (way, reason) = way(settings, facts);
        let on_battery = facts.on_battery && settings.saves_battery;
        let machine = facts
            .hardware
            .machine(facts.speed, way == Way::OpenGl, on_battery);
        let weak = facts.hardware.class() == Class::Weak
            || facts
                .hardware
                .card
                .as_ref()
                .is_some_and(|card| card.shares_memory);
        let choice = settings.mode.wish(settings.far_view).map(|wish| {
            let costs = learn(&facts.history, &machine, facts.universe);
            let bounds = Bounds {
                before: facts.tuned,
                most: facts.most.filter(|_| settings.mode == Mode::Auto),
                percent: settings.sharpness,
                sharpness_stays: way == Way::OpenGl,
                weak,
            };
            choose(wish, &machine, &costs, bounds)
        });
        Picked {
            way,
            reason,
            choice,
            by_hand: facts.by_hand.filter(|_| choice.is_some()),
            plenty_of_memory: facts.hardware.memory >= PLENTY_OF_MEMORY,
            stays_cool: facts.hardware.laptop && settings.mode == Mode::Auto && got_hot(facts),
            on_a_laptop: facts.hardware.laptop,
        }
    }

    pub fn level(&self) -> u32 {
        let chosen = self.choice.map_or(0, |choice| choice.level);
        self.by_hand.unwrap_or(chosen)
    }

    pub fn percent(&self, settings: &Settings) -> u32 {
        let chosen = self.choice.map_or(100, |choice| choice.percent);
        settings.sharpness.unwrap_or(chosen)
    }

    pub fn rate(&self, settings: &Settings) -> Rate {
        if self.stays_cool && settings.rate == Rate::Unlimited {
            Rate::Screen
        } else {
            settings.rate
        }
    }

    pub fn goal(&self) -> f64 {
        self.choice.map_or(60.0, |choice| choice.goal)
    }

    pub fn about_the_way(&self) -> String {
        match self.way {
            Way::Vulkan if ON_MACOS => "Metal".into(),
            Way::Vulkan => "Vulkan".into(),
            Way::OpenGl => "OpenGL".into(),
        }
    }

    pub fn why_this_way(&self) -> String {
        match self.reason {
            Reason::Wished => say!("You chose it."),
            Reason::Fastest => say!("The fastest way for your graphics card."),
            Reason::Headset => say!("VR headsets need Vulkan."),
            Reason::CardIsTooOld => {
                say!("yx found no graphics card with a driver for Vulkan 1.3.")
            }
            Reason::DriverIsTooOld => {
                say!("Vulkan needs a newer driver: NVIDIA 550, Mesa 24.0 or later.")
            }
            Reason::DidNotStart => {
                say!("Roblox did not start with Vulkan here, so yx took OpenGL.")
            }
            Reason::TriesOpenGl => {
                say!("Vulkan stayed slow in your last games, so yx tries OpenGL once and compares.")
            }
            Reason::OpenGlIsFaster => say!("OpenGL was faster than Vulkan in your games."),
        }
    }

    pub fn why_this_choice(&self) -> String {
        if let Some(level) = self.by_hand {
            return if level == 0 {
                say!("You set the graphics to automatic in Roblox's menu, and that counts.")
            } else {
                say!(
                    "You set graphics {} in Roblox's menu, and that counts.",
                    level
                )
            };
        }
        let Some(choice) = &self.choice else {
            return say!("What you set in Roblox's own menu counts.");
        };
        match choice.limit {
            Limit::Nothing => say!("This PC has power to spare."),
            Limit::Card => say!("More would be too much for the graphics card."),
            Limit::Processor => say!("More would be too much for the processor."),
            Limit::Memory => say!("More would need more memory."),
            Limit::HeavyGames => say!("More could be too much in heavy games."),
            Limit::Wish => say!(
                "Not higher, because you once set graphics {} in Roblox's menu. Choose Auto again to \
                 lift that.",
                choice.level
            ),
        }
    }

    pub fn where_from(&self) -> String {
        match &self.choice {
            None => String::new(),
            Some(choice) if choice.learned => say!("Learned from your last games."),
            Some(_) => say!("A first guess. yx learns from every game."),
        }
    }
}

pub fn processor_is_slow(facts: &Facts, picked: &Picked) -> bool {
    let learned = picked.choice.is_some_and(|choice| choice.learned);
    let last = facts.history.iter().rev().take(5);
    let played: Vec<_> = last.filter(|game| !game.limited).collect();
    let by_the_processor = played.iter().filter(|game| game.card_was_slow < 0.2);
    let slower_than_wished = played.iter().any(|game| game.pictures < picked.goal());
    let count = by_the_processor.count();
    learned && count > 0 && count * 2 > played.len() && slower_than_wished
}

pub fn card_is_slow(facts: &Facts, picked: &Picked) -> bool {
    let last = facts.history.iter().rev().take(5);
    let played: Vec<_> = last.filter(|game| !game.limited).collect();
    let by_the_card = played.iter().filter(|game| game.card_was_slow > 0.6);
    let slower_than_wished = played.iter().any(|game| game.pictures < picked.goal());
    by_the_card.count() * 2 > played.len() && slower_than_wished
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::hardware::{Card, Screen};

    fn facts() -> Facts {
        Facts {
            hardware: Hardware {
                card: Some(Card {
                    name: "NVIDIA GeForce RTX 5050".into(),
                    shares_memory: false,
                    memory: 8151 << 20,
                    driver: "NVIDIA 595".into(),
                }),
                processor: "Ryzen 7 7800X3D".into(),
                cores: 8,
                threads: 8,
                memory: 16 << 30,
                screens: vec![Screen {
                    size: [1920, 1080],
                    scale: 1.0,
                    rate: 200.0,
                }],
                laptop: false,
            },
            speed: Some(Speed {
                card: Some(1.0),
                processor: 1.0,
            }),
            ..Facts::default()
        }
    }

    #[test]
    fn the_way_to_draw() {
        let of = |graphics, change: &dyn Fn(&mut Facts)| {
            let mut facts = facts();
            change(&mut facts);
            let settings = Settings {
                graphics,
                ..Settings::default()
            };
            let picked = Picked::new(&settings, &facts);
            (picked.way, picked.reason)
        };
        if ON_MACOS {
            return;
        }
        let nothing = |_: &mut Facts| {};
        assert_eq!(of(Graphics::Auto, &nothing), (Way::Vulkan, Reason::Fastest));
        assert_eq!(
            of(Graphics::OpenGl, &nothing),
            (Way::OpenGl, Reason::Wished)
        );
        let old = |facts: &mut Facts| facts.hardware.card = None;
        assert_eq!(
            of(Graphics::Auto, &old),
            (Way::OpenGl, Reason::CardIsTooOld)
        );
        assert_eq!(of(Graphics::Vulkan, &old), (Way::Vulkan, Reason::Wished));
        let old = |facts: &mut Facts| facts.speed.as_mut().unwrap().card = None;
        assert_eq!(
            of(Graphics::Auto, &old),
            (Way::OpenGl, Reason::DriverIsTooOld)
        );
        let failed = |facts: &mut Facts| facts.vulkan_failed = true;
        assert_eq!(
            of(Graphics::Auto, &failed),
            (Way::OpenGl, Reason::DidNotStart)
        );
        let with_a_headset = Settings {
            vr: true,
            graphics: Graphics::OpenGl,
            ..Settings::default()
        };
        assert_eq!(Picked::new(&with_a_headset, &facts()).way, Way::Vulkan);
    }

    fn slow_game() -> Session {
        Session {
            minutes: 10.0,
            pictures: 25.0,
            card: Some(38.0),
            card_was_slow: 0.95,
            level: 1,
            percent: 55,
            universe: 7,
            ..Session::default()
        }
    }

    #[test]
    fn opengl_gets_one_chance() {
        if ON_MACOS {
            return;
        }
        let with = |history: Vec<Session>, driver: &str| {
            let mut facts = facts();
            facts.hardware.card.as_mut().unwrap().driver = driver.into();
            facts.history = history;
            Picked::new(&Settings::default(), &facts).reason
        };
        let slow = vec![slow_game(); 3];
        let tried = |pictures, universe| Session {
            pictures,
            universe,
            card: None,
            opengl: true,
            tried: true,
            ..slow_game()
        };
        let after = |tries: &[Session]| [slow.clone(), tries.to_vec()].concat();
        let mesa = "Intel open-source Mesa driver, Mesa 25.1";
        assert_eq!(with(slow.clone(), mesa), Reason::TriesOpenGl);
        assert_eq!(with(slow.clone(), "NVIDIA 595"), Reason::Fastest);
        assert_eq!(with(slow[..2].to_vec(), mesa), Reason::Fastest);
        assert_eq!(with(after(&[tried(33.0, 7)]), mesa), Reason::OpenGlIsFaster);
        assert_eq!(with(after(&[tried(26.0, 7)]), mesa), Reason::Fastest);
        assert_eq!(with(after(&[tried(50.0, 9)]), mesa), Reason::TriesOpenGl);
        assert_eq!(
            with(after(&[tried(50.0, 9), tried(50.0, 8)]), mesa),
            Reason::Fastest
        );
        let mut fine = slow;
        fine[2].pictures = 70.0;
        assert_eq!(with(fine, mesa), Reason::Fastest);
    }

    #[test]
    fn intel_integrated_takes_opengl() {
        if ON_MACOS {
            return;
        }
        let mesa = "Intel open-source Mesa driver, Mesa 25.1, Vulkan 1.3";
        let of = |name: &str, shares: bool, settings: &Settings, history: Vec<Session>| {
            let mut facts = facts();
            let card = facts.hardware.card.as_mut().unwrap();
            card.name = name.into();
            card.shares_memory = shares;
            card.driver = mesa.into();
            facts.history = history;
            Picked::new(settings, &facts)
        };
        let auto = Settings::default();
        let intel = of("Intel(R) Iris(R) Xe Graphics (TGL GT2)", true, &auto, vec![]);
        assert_eq!((intel.way, intel.reason), (Way::OpenGl, Reason::Fastest));
        let wanted = Settings {
            graphics: Graphics::Vulkan,
            ..Settings::default()
        };
        let forced = of("Intel(R) Iris(R) Xe Graphics (TGL GT2)", true, &wanted, vec![]);
        assert_eq!((forced.way, forced.reason), (Way::Vulkan, Reason::Wished));
        let arc = of("Intel(R) Arc(TM) A750 Graphics", false, &auto, vec![]);
        assert_eq!((arc.way, arc.reason), (Way::Vulkan, Reason::Fastest));
        let nvidia = of("NVIDIA GeForce RTX 5050", false, &auto, vec![]);
        assert_eq!((nvidia.way, nvidia.reason), (Way::Vulkan, Reason::Fastest));
        let tried = vec![
            slow_game(),
            Session {
                universe: 7,
                pictures: 26.0,
                opengl: true,
                tried: true,
                card: None,
                ..slow_game()
            },
        ];
        let learned = of("Intel(R) UHD Graphics 630 (CFL GT2)", true, &auto, tried);
        assert_eq!((learned.way, learned.reason), (Way::Vulkan, Reason::Fastest));
    }

    #[test]
    fn a_hot_laptop_stays_at_the_rate_of_its_screen() {
        let mut facts = facts();
        facts.history = vec![Session {
            minutes: 20.0,
            pictures: 110.0,
            hot: 0.6,
            level: 10,
            ..Session::default()
        }];
        let rate = |facts: &Facts, settings: &Settings| Picked::new(settings, facts).rate(settings);
        let auto = Settings {
            rate: Rate::Unlimited,
            ..Settings::default()
        };
        assert_eq!(rate(&facts, &auto), Rate::Unlimited);
        facts.hardware.laptop = true;
        assert_eq!(rate(&facts, &auto), Rate::Screen);
        let fps = Settings {
            mode: Mode::Fps,
            rate: Rate::Unlimited,
            ..Settings::default()
        };
        assert_eq!(rate(&facts, &fps), Rate::Unlimited);
        facts.history[0].hot = 0.05;
        assert_eq!(rate(&facts, &auto), Rate::Unlimited);
        facts.history[0].hot = 0.6;
        assert_eq!(rate(&facts, &Settings::default()), Rate::Most(60));
    }

    #[test]
    fn weak_and_shared_hardware_start_lower() {
        let slow = Speed {
            card: Some(0.02),
            processor: 0.1,
        };
        let strong = Facts {
            speed: Some(slow),
            ..facts()
        };
        let auto = Settings::default();
        assert_eq!(Picked::new(&auto, &strong).percent(&auto), 65);

        let mut weak_card = facts();
        let card = weak_card.hardware.card.as_mut().unwrap();
        card.name = "NVIDIA GeForce GT 1030".into();
        card.shares_memory = false;
        card.memory = 2 << 30;
        weak_card.speed = Some(slow);
        assert_eq!(Picked::new(&auto, &weak_card).percent(&auto), 50);

        let mut shared = facts();
        let card = shared.hardware.card.as_mut().unwrap();
        card.name = "Intel(R) UHD Graphics 630 (CFL GT2)".into();
        card.shares_memory = true;
        card.memory = 4 << 30;
        card.driver = "Intel open-source Mesa driver, Mesa 25.1".into();
        shared.hardware.laptop = true;
        shared.speed = Some(slow);
        let vulkan = Settings {
            graphics: Graphics::Vulkan,
            ..Settings::default()
        };
        assert_eq!(Picked::new(&vulkan, &shared).percent(&vulkan), 50);
        let fps = Settings {
            mode: Mode::Fps,
            graphics: Graphics::Vulkan,
            ..Settings::default()
        };
        assert_eq!(Picked::new(&fps, &shared).percent(&fps), 50);
        let wished = Settings {
            sharpness: Some(75),
            graphics: Graphics::Vulkan,
            ..Settings::default()
        };
        assert_eq!(Picked::new(&wished, &shared).percent(&wished), 75);

        let mut apple = facts();
        let card = apple.hardware.card.as_mut().unwrap();
        card.name = "Apple M1 (G13G B1)".into();
        card.shares_memory = true;
        card.driver = String::new();
        apple.hardware.laptop = false;
        apple.speed = Some(slow);
        assert_eq!(apple.hardware.class(), Class::Middle);
        assert_eq!(Picked::new(&vulkan, &apple).percent(&vulkan), 50);

        let mut shared_desktop = shared;
        shared_desktop.hardware.laptop = false;
        assert_eq!(Picked::new(&vulkan, &shared_desktop).percent(&vulkan), 50);

        let normal = Settings::default();
        let picked = Picked::new(&normal, &facts());
        assert_eq!((picked.level(), picked.percent(&normal)), (10, 100));
    }

    #[test]
    fn hands_and_modes() {
        let settings = Settings::default();
        let picked = Picked::new(&settings, &facts());
        assert_eq!((picked.level(), picked.percent(&settings)), (10, 100));
        assert!(picked.plenty_of_memory);

        let changed = Facts {
            by_hand: Some(4),
            ..facts()
        };
        assert_eq!(Picked::new(&settings, &changed).level(), 4);
        let held = Facts {
            most: Some(6),
            ..facts()
        };
        assert_eq!(Picked::new(&settings, &held).level(), 6);

        let own = Settings {
            mode: Mode::Own,
            ..Settings::default()
        };
        let picked = Picked::new(&own, &changed);
        assert_eq!((picked.choice, picked.by_hand), (None, None));
        assert_eq!(picked.percent(&own), 100);
        let soft = Settings {
            sharpness: Some(75),
            ..own
        };
        assert_eq!(Picked::new(&soft, &facts()).percent(&soft), 75);
    }
}
