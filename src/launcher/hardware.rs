use super::auto::Machine;
use super::measure::Speed;
use crate::words::say;

const GIGABYTE: u64 = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Class {
    Weak,
    Middle,
    Strong,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub shares_memory: bool,
    pub memory: u64,
    pub driver: String,
}

impl Card {
    pub fn is_intel(&self) -> bool {
        self.name.contains("Intel")
    }

    pub fn on_mesa(&self) -> bool {
        self.driver.contains("Mesa")
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub size: [u32; 2],
    pub scale: f64,
    pub rate: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hardware {
    pub card: Option<Card>,
    pub processor: String,
    pub cores: usize,
    pub threads: usize,
    pub memory: u64,
    pub screens: Vec<Screen>,
    pub laptop: bool,
}

pub fn short_name(name: &str) -> String {
    let mut name = name.to_string();
    for noise in ["(R)", "(TM)", "(r)", "(tm)"] {
        name = name.replace(noise, "");
    }
    for end in [" (", " @", " with ", " CPU"] {
        name.truncate(name.find(end).unwrap_or(name.len()));
    }
    if let Some((_, rest)) = name.split_once("th Gen ") {
        name = rest.into();
    }
    let makers = ["Mesa", "NVIDIA", "GeForce", "AMD", "Intel", "Processor"];
    name.split_whitespace()
        .filter(|word| !makers.contains(word) && !word.ends_with("-Core"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn gigabytes(bytes: u64) -> u64 {
    let half = GIGABYTE / 2;
    (bytes + half) / GIGABYTE
}

fn as_sold(bytes: u64) -> u64 {
    const SIZES: [u64; 15] = [2, 4, 6, 8, 12, 16, 20, 24, 32, 40, 48, 64, 96, 128, 192];
    let least = bytes.div_ceil(GIGABYTE);
    SIZES
        .into_iter()
        .find(|size| *size >= least)
        .unwrap_or(least)
}

fn class_of_apples_chip(name: &str) -> Option<Class> {
    let chip = name.strip_prefix("Apple M")?;
    let strong = ["Pro", "Max", "Ultra"]
        .iter()
        .any(|kind| chip.contains(kind));
    Some(if strong { Class::Strong } else { Class::Middle })
}

impl Hardware {
    pub fn class(&self) -> Class {
        let Some(card) = &self.card else {
            return Class::Weak;
        };
        if let Some(class) = class_of_apples_chip(&card.name) {
            return class;
        }
        if card.shares_memory {
            return Class::Weak;
        }
        match card.memory as f64 / GIGABYTE as f64 {
            memory if memory > 7.5 => Class::Strong,
            memory if memory > 3.5 => Class::Middle,
            _ => Class::Weak,
        }
    }

    fn guessed_speed_of_the_card(&self) -> f64 {
        match (self.class(), &self.card) {
            (_, None) => 0.04,
            (Class::Weak, Some(card)) if card.shares_memory => 0.1,
            (Class::Weak, _) => 0.2,
            (Class::Middle, _) => 0.45,
            (Class::Strong, _) => 0.8,
        }
    }

    pub fn largest_screen(&self) -> Screen {
        let dots = |screen: &Screen| screen.size[0] as u64 * screen.size[1] as u64;
        let largest = self
            .screens
            .iter()
            .max_by(|a, b| dots(a).cmp(&dots(b)).then(a.rate.total_cmp(&b.rate)));
        largest.copied().unwrap_or(Screen {
            size: [1920, 1080],
            scale: 1.0,
            rate: 60.0,
        })
    }

    pub fn machine(&self, speed: Option<Speed>, through_opengl: bool, on_battery: bool) -> Machine {
        const CARD_THROUGH_OPENGL: f64 = 0.8;
        const PROCESSOR_THROUGH_OPENGL: f64 = 0.7;
        const USUAL_PROCESSOR: f64 = 0.5;
        let share = |opengl: f64| if through_opengl { opengl } else { 1.0 };
        let card = speed
            .and_then(|speed| speed.card)
            .unwrap_or_else(|| self.guessed_speed_of_the_card());
        let processor = speed.map_or(USUAL_PROCESSOR, |speed| speed.processor);
        let screen = self.largest_screen();
        let own = self.card.as_ref().filter(|card| !card.shares_memory);
        Machine {
            card: card * share(CARD_THROUGH_OPENGL),
            processor: processor * share(PROCESSOR_THROUGH_OPENGL),
            threads: self.threads.max(self.cores),
            memory: if self.memory > 0 {
                self.memory
            } else {
                16 * GIGABYTE
            },
            card_memory: own.map(|card| card.memory),
            size: screen.size,
            scale: screen.scale,
            rate: screen.rate,
            on_battery,
        }
    }

    pub fn card_name(&self) -> Option<String> {
        self.card.as_ref().map(|card| short_name(&card.name))
    }

    pub fn about_the_card(&self) -> String {
        match (&self.card, self.card_name()) {
            (Some(card), Some(name)) if !card.shares_memory => {
                say!("{} with {} GB", name, gigabytes(card.memory))
            }
            (_, Some(name)) => say!("{}, shares the RAM", name),
            _ => say!("None that can do Vulkan 1.3"),
        }
    }

    pub fn about_the_processor(&self) -> String {
        if self.threads > self.cores {
            say!(
                "{}, {} cores, {} threads",
                self.processor,
                self.cores,
                self.threads
            )
        } else {
            say!("{}, {} cores", self.processor, self.cores)
        }
    }

    pub fn about_the_memory(&self) -> String {
        say!("{} GB", as_sold(self.memory))
    }

    pub fn about_the_screens(&self) -> String {
        let one = |screen: &Screen| {
            let [wide, high] = screen.size;
            format!("{wide} × {high}, {:.0} Hz", screen.rate)
        };
        let all: Vec<_> = self.screens.iter().take(3).map(one).collect();
        all.join("  ·  ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_without_the_noise() {
        for (full, short) in [
            ("NVIDIA GeForce RTX 5050", "RTX 5050"),
            ("AMD Radeon RX 6700 XT (RADV NAVI22)", "Radeon RX 6700 XT"),
            ("Intel(R) UHD Graphics 630 (CFL GT2)", "UHD Graphics 630"),
            ("AMD Ryzen 7 7800X3D 8-Core Processor", "Ryzen 7 7800X3D"),
            ("AMD Ryzen 5 5600G with Radeon Graphics", "Ryzen 5 5600G"),
            ("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz", "Core i7-9700K"),
            ("12th Gen Intel(R) Core(TM) i5-12400F", "Core i5-12400F"),
        ] {
            assert_eq!(short_name(full), short);
        }
    }

    #[test]
    fn sizes_of_memory() {
        assert_eq!(as_sold(15942396 << 10), 16);
        assert_eq!(as_sold(64 << 30), 64);
        assert_eq!(gigabytes(8151 << 20), 8);
    }

    fn with(shares_memory: bool, megabytes: u64) -> Hardware {
        Hardware {
            card: Some(Card {
                name: "x".into(),
                shares_memory,
                memory: megabytes << 20,
                driver: String::new(),
            }),
            ..Hardware::default()
        }
    }

    #[test]
    fn classes_of_cards() {
        assert_eq!(with(false, 8151).class(), Class::Strong);
        assert_eq!(with(false, 6144).class(), Class::Middle);
        assert_eq!(with(false, 2048).class(), Class::Weak);
        assert_eq!(with(true, 16000).class(), Class::Weak);
        assert_eq!(Hardware::default().class(), Class::Weak);
        assert_eq!(
            class_of_apples_chip("Apple M1 (G13G B1)"),
            Some(Class::Middle)
        );
        assert_eq!(class_of_apples_chip("Apple M2 Pro"), Some(Class::Strong));
        assert_eq!(class_of_apples_chip("Intel Iris Pro Graphics"), None);
    }

    #[test]
    fn what_counts_for_the_choice() {
        let small = Screen {
            size: [1920, 1080],
            scale: 1.0,
            rate: 144.0,
        };
        let large = Screen {
            size: [3840, 2160],
            scale: 2.0,
            rate: 60.0,
        };
        let hardware = Hardware {
            screens: vec![small, large],
            threads: 8,
            memory: 8 << 30,
            ..with(false, 6144)
        };
        let machine = hardware.machine(None, false, true);
        assert_eq!((machine.size, machine.rate), (large.size, 60.0));
        assert_eq!(machine.card_memory, Some(6144 << 20));
        assert!(machine.on_battery && machine.card > 0.3);
        let measured = Speed {
            card: Some(1.5),
            processor: 0.9,
        };
        let machine = hardware.machine(Some(measured), false, false);
        assert_eq!((machine.card, machine.processor), (1.5, 0.9));
        let slower = hardware.machine(Some(measured), true, false);
        assert!(slower.card < 1.5 && slower.processor < 0.9);
        let nothing = Hardware::default().machine(None, true, false);
        assert_eq!((nothing.size, nothing.rate), ([1920, 1080], 60.0));
        assert_eq!(
            with(true, 4096).machine(None, false, false).card_memory,
            None
        );
    }
}
