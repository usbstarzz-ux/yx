use super::hardware::{Card, Hardware, Screen};
use super::measure::Speed;
use super::picked::{Facts, Picked, Way};
use super::settings::Settings;
use super::tune::{Mode, Tuning};

const GIGABYTE: u64 = 1 << 30;

struct Pc {
    name: &'static str,
    card: Option<(&'static str, f64, f64)>,
    processor: f64,
    threads: usize,
    memory: u64,
    screen: ([u32; 2], f64, f64),
    laptop: bool,
    vr: bool,
}

const SHARED: f64 = 0.0;
const FULL_HD: [u32; 2] = [1920, 1080];

const DESKTOP: Pc = Pc {
    name: "",
    card: None,
    processor: 0.6,
    threads: 12,
    memory: 16,
    screen: (FULL_HD, 1.0, 60.0),
    laptop: false,
    vr: false,
};

const LAPTOP: Pc = Pc {
    laptop: true,
    threads: 8,
    memory: 8,
    ..DESKTOP
};

fn typical() -> Vec<(Pc, [&'static str; 5])> {
    vec![
        (
            Pc {
                name: "RTX 4090, 4K at 240 Hz",
                card: Some(("NVIDIA GeForce RTX 4090", 24.0, 2.5)),
                processor: 1.0,
                threads: 32,
                memory: 32,
                screen: ([3840, 2160], 1.5, 240.0),
                ..DESKTOP
            },
            [
                "Vulkan 10 at 100 % for 120 fps, textures 2",
                "Vulkan 10 at 100 % for 60 fps, textures 2",
                "Vulkan 7 at 100 % for 90 fps, textures as Roblox likes",
                "Vulkan 10 at 100 % for 240 fps, textures 2",
                "Vulkan 1 at 100 % for 240 fps, textures 2",
            ],
        ),
        (
            Pc {
                name: "RTX 3060 at 240 Hz",
                card: Some(("NVIDIA GeForce RTX 3060", 12.0, 0.8)),
                processor: 0.7,
                screen: (FULL_HD, 1.0, 240.0),
                ..DESKTOP
            },
            [
                "Vulkan 10 at 100 % for 120 fps, textures 2",
                "Vulkan 10 at 100 % for 60 fps, textures 2",
                "Vulkan 7 at 100 % for 90 fps, textures as Roblox likes",
                "Vulkan 8 at 100 % for 240 fps, textures 2",
                "Vulkan 1 at 100 % for 240 fps, textures 2",
            ],
        ),
        (
            Pc {
                name: "GTX 1650 and a 4K screen",
                card: Some(("NVIDIA GeForce GTX 1650", 4.0, 0.35)),
                screen: ([3840, 2160], 2.0, 60.0),
                ..DESKTOP
            },
            [
                "Vulkan 4 at 75 % for 60 fps, textures as Roblox likes",
                "Vulkan 4 at 75 % for 60 fps, textures as Roblox likes",
                "Vulkan 4 at 75 % for 60 fps, textures as Roblox likes",
                "Vulkan 10 at 75 % for 90 fps, textures 1",
                "Vulkan 1 at 100 % for 90 fps, textures 1",
            ],
        ),
        (
            Pc {
                name: "RTX 3060 Ti with a VR headset",
                card: Some(("NVIDIA GeForce RTX 3060 Ti", 8.0, 1.0)),
                processor: 0.7,
                vr: true,
                screen: (FULL_HD, 1.0, 144.0),
                ..DESKTOP
            },
            [
                "Vulkan 10 at 100 % for 120 fps, textures 2",
                "Vulkan 10 at 100 % for 60 fps, textures 2",
                "Vulkan 7 at 100 % for 90 fps, textures as Roblox likes",
                "Vulkan 10 at 100 % for 144 fps, textures 2",
                "Vulkan 1 at 100 % for 144 fps, textures 2",
            ],
        ),
        (
            Pc {
                name: "RX 580 at 144 Hz",
                card: Some(("AMD Radeon RX 580 Series", 8.0, 0.45)),
                processor: 0.5,
                screen: (FULL_HD, 1.0, 144.0),
                ..DESKTOP
            },
            [
                "Vulkan 6 at 100 % for 120 fps, textures as Roblox likes",
                "Vulkan 10 at 100 % for 60 fps, textures 2",
                "Vulkan 7 at 100 % for 90 fps, textures as Roblox likes",
                "Vulkan 10 at 100 % for 144 fps, textures 2",
                "Vulkan 1 at 100 % for 144 fps, textures 2",
            ],
        ),
        (
            Pc {
                name: "GTX 970 with 3.5 fast GB",
                card: Some(("NVIDIA GeForce GTX 970", 4.0, 0.35)),
                processor: 0.45,
                threads: 8,
                ..DESKTOP
            },
            [
                "Vulkan 10 at 100 % for 60 fps, textures 2",
                "Vulkan 10 at 100 % for 60 fps, textures 2",
                "Vulkan 7 at 100 % for 60 fps, textures as Roblox likes",
                "Vulkan 10 at 100 % for 90 fps, textures 1",
                "Vulkan 1 at 100 % for 90 fps, textures 1",
            ],
        ),
        (
            Pc {
                name: "GTX 1050 with 2 GB",
                card: Some(("NVIDIA GeForce GTX 1050", 2.0, 0.19)),
                processor: 0.45,
                threads: 4,
                memory: 8,
                ..DESKTOP
            },
            [
                "Vulkan 5 at 100 % for 60 fps, textures 1",
                "Vulkan 5 at 100 % for 60 fps, textures 1",
                "Vulkan 5 at 100 % for 60 fps, textures 1",
                "Vulkan 7 at 100 % for 90 fps, textures 0",
                "Vulkan 1 at 100 % for 90 fps, textures 0",
            ],
        ),
        (
            Pc {
                name: "GT 1030 beside an old processor",
                card: Some(("NVIDIA GeForce GT 1030", 2.0, 0.1)),
                processor: 0.3,
                threads: 4,
                memory: 8,
                ..DESKTOP
            },
            [
                "Vulkan 2 at 85 % for 60 fps, textures 1",
                "Vulkan 3 at 65 % for 60 fps, textures 1",
                "Vulkan 2 at 85 % for 60 fps, textures 1",
                "Vulkan 6 at 85 % for 90 fps, textures 0",
                "Vulkan 1 at 100 % for 90 fps, textures 0",
            ],
        ),
        (
            Pc {
                name: "Office PC, UHD 630 with 4 GB",
                card: Some(("Intel(R) UHD Graphics 630 (CFL GT2)", SHARED, 0.05)),
                processor: 0.45,
                threads: 6,
                memory: 4,
                ..DESKTOP
            },
            [
                "Vulkan 1 at 65 % for 60 fps, textures 0",
                "Vulkan 3 at 65 % for 60 fps, textures 0",
                "Vulkan 1 at 65 % for 60 fps, textures 0",
                "Vulkan 1 at 65 % for 90 fps, textures 0",
                "Vulkan 1 at 65 % for 90 fps, textures 0",
            ],
        ),
        (
            Pc {
                name: "RTX 4060 laptop at 165 Hz",
                card: Some(("NVIDIA GeForce RTX 4060 Laptop GPU", 8.0, 0.9)),
                processor: 0.7,
                threads: 16,
                memory: 16,
                screen: ([2560, 1600], 1.5, 165.0),
                ..LAPTOP
            },
            [
                "Vulkan 10 at 75 % for 120 fps, textures 2",
                "Vulkan 10 at 100 % for 60 fps, textures 2",
                "Vulkan 7 at 100 % for 90 fps, textures as Roblox likes",
                "Vulkan 10 at 100 % for 165 fps, textures 2",
                "Vulkan 1 at 100 % for 165 fps, textures 2",
            ],
        ),
        (
            Pc {
                name: "Iris Xe laptop",
                card: Some(("Intel(R) Iris(R) Xe Graphics (TGL GT2)", SHARED, 0.15)),
                processor: 0.6,
                memory: 16,
                ..LAPTOP
            },
            [
                "Vulkan 3 at 100 % for 60 fps, textures as Roblox likes",
                "Vulkan 3 at 100 % for 60 fps, textures as Roblox likes",
                "Vulkan 3 at 100 % for 60 fps, textures as Roblox likes",
                "Vulkan 9 at 100 % for 90 fps, textures 0",
                "Vulkan 1 at 100 % for 90 fps, textures 0",
            ],
        ),
        (
            Pc {
                name: "Vega 8 laptop",
                card: Some(("AMD Radeon Vega 8 Graphics (RADV RAVEN)", SHARED, 0.1)),
                processor: 0.35,
                ..LAPTOP
            },
            [
                "Vulkan 2 at 85 % for 60 fps, textures as Roblox likes",
                "Vulkan 3 at 65 % for 60 fps, textures as Roblox likes",
                "Vulkan 2 at 85 % for 60 fps, textures as Roblox likes",
                "Vulkan 8 at 75 % for 90 fps, textures 0",
                "Vulkan 1 at 100 % for 90 fps, textures 0",
            ],
        ),
        (
            Pc {
                name: "UHD 620 laptop",
                card: Some(("Intel(R) UHD Graphics 620 (KBL GT2)", SHARED, 0.045)),
                processor: 0.4,
                ..LAPTOP
            },
            [
                "Vulkan 1 at 65 % for 60 fps, textures as Roblox likes",
                "Vulkan 3 at 65 % for 60 fps, textures as Roblox likes",
                "Vulkan 1 at 65 % for 60 fps, textures as Roblox likes",
                "Vulkan 1 at 65 % for 90 fps, textures 0",
                "Vulkan 1 at 65 % for 90 fps, textures 0",
            ],
        ),
        (
            Pc {
                name: "Two-core Celeron laptop",
                card: Some(("Intel(R) UHD Graphics 600 (GLK 2)", SHARED, 0.02)),
                processor: 0.15,
                threads: 2,
                memory: 4,
                screen: ([1366, 768], 1.0, 60.0),
                ..LAPTOP
            },
            [
                "Vulkan 1 at 75 % for 60 fps, textures 0",
                "Vulkan 3 at 75 % for 60 fps, textures 0",
                "Vulkan 1 at 75 % for 60 fps, textures 0",
                "Vulkan 1 at 75 % for 90 fps, textures 0",
                "Vulkan 1 at 75 % for 90 fps, textures 0",
            ],
        ),
        (
            Pc {
                name: "HD 4000 laptop without Vulkan 1.3",
                processor: 0.3,
                threads: 4,
                screen: ([1366, 768], 1.0, 60.0),
                ..LAPTOP
            },
            [
                "OpenGL 1 at 75 % for 60 fps, textures as Roblox likes",
                "OpenGL 3 at 75 % for 60 fps, textures as Roblox likes",
                "OpenGL 1 at 75 % for 60 fps, textures as Roblox likes",
                "OpenGL 1 at 75 % for 90 fps, textures 0",
                "OpenGL 1 at 75 % for 90 fps, textures 0",
            ],
        ),
        (
            Pc {
                name: "Steam Deck",
                card: Some(("AMD Custom GPU 0405 (RADV VANGOGH)", SHARED, 0.2)),
                processor: 0.45,
                memory: 16,
                screen: ([1280, 800], 1.0, 60.0),
                ..LAPTOP
            },
            [
                "Vulkan 6 at 100 % for 60 fps, textures as Roblox likes",
                "Vulkan 6 at 100 % for 60 fps, textures as Roblox likes",
                "Vulkan 6 at 100 % for 60 fps, textures as Roblox likes",
                "Vulkan 10 at 100 % for 90 fps, textures 0",
                "Vulkan 1 at 100 % for 90 fps, textures 0",
            ],
        ),
        (
            Pc {
                name: "Radeon 780M handheld",
                card: Some(("AMD Radeon 780M (RADV PHOENIX)", SHARED, 0.3)),
                processor: 0.75,
                threads: 16,
                memory: 16,
                screen: (FULL_HD, 1.5, 120.0),
                ..LAPTOP
            },
            [
                "Vulkan 6 at 75 % for 120 fps, textures as Roblox likes",
                "Vulkan 10 at 85 % for 60 fps, textures 2",
                "Vulkan 5 at 100 % for 90 fps, textures as Roblox likes",
                "Vulkan 10 at 100 % for 120 fps, textures 0",
                "Vulkan 1 at 100 % for 120 fps, textures 0",
            ],
        ),
    ]
}

fn hardware(pc: &Pc) -> Hardware {
    let (size, scale, rate) = pc.screen;
    Hardware {
        card: pc.card.map(|(name, memory, _)| Card {
            name: name.into(),
            shares_memory: memory == SHARED,
            memory: if memory == SHARED {
                pc.memory * GIGABYTE / 2
            } else {
                (memory * GIGABYTE as f64) as u64
            },
            driver: String::new(),
        }),
        processor: String::new(),
        cores: pc.threads.div_ceil(2),
        threads: pc.threads,
        memory: pc.memory * GIGABYTE - GIGABYTE / 3,
        screens: vec![Screen { size, scale, rate }],
        laptop: pc.laptop,
    }
}

fn facts(pc: &Pc) -> Facts {
    Facts {
        hardware: hardware(pc),
        speed: Some(Speed {
            card: pc.card.map(|(_, _, speed)| speed),
            processor: pc.processor,
        }),
        ..Facts::default()
    }
}

fn what_yx_picks(pc: &Pc, mode: Mode, far_view: bool) -> String {
    let settings = Settings {
        mode,
        far_view,
        vr: pc.vr,
        ..Settings::default()
    };
    let facts = facts(pc);
    let picked = Picked::new(&settings, &facts);
    let tuning = Tuning::new(mode, picked.level(), &facts.hardware);
    let way = match picked.way {
        Way::Vulkan => "Vulkan",
        Way::OpenGl => "OpenGL",
    };
    format!(
        "{way} {} at {} % for {:.0} fps, textures {}",
        picked.level(),
        picked.percent(&settings),
        picked.goal(),
        tuning.textures(),
    )
}

const MODES: [(Mode, bool); 5] = [
    (Mode::Auto, true),
    (Mode::Quality, true),
    (Mode::Balanced, true),
    (Mode::Fps, true),
    (Mode::Fps, false),
];

#[test]
fn typical_computers() {
    let mut wrong = 0;
    for (pc, expected) in typical() {
        println!("{}", pc.name);
        for ((mode, far), expected) in MODES.into_iter().zip(expected) {
            let picked = what_yx_picks(&pc, mode, far);
            println!("            \"{picked}\",");
            wrong += (picked != expected) as u32;
        }
    }
    assert_eq!(wrong, 0);
}
