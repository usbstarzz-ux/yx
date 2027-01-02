use std::fs;
use std::path::{Path, PathBuf};

const CARDS: &str = "/sys/class/drm";
const NVIDIAS_DRIVER: &str = "/proc/driver/nvidia/version";
const NVIDIA: &str = "0x10de";
const AMD: &str = "0x1002";
const INTEL: &str = "0x8086";
const BUS_OF_THE_BOARD: &str = "0000:00:";

#[derive(Clone, Debug, Default, PartialEq)]
struct Card {
    place: String,
    vendor: String,
    memory: u64,
    first: bool,
    screens: usize,
}

fn word(file: PathBuf) -> String {
    let text = fs::read_to_string(file).unwrap_or_default();
    text.trim().to_string()
}

fn cards_in(folder: &Path) -> Vec<Card> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    let is_card = |name: &&String| {
        let number = name.strip_prefix("card");
        number.is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()))
    };
    let screens_of = |card: &str| {
        let of_the_card = names.iter().filter(|name| {
            let rest = name.strip_prefix(card);
            rest.is_some_and(|rest| rest.starts_with('-'))
        });
        of_the_card
            .filter(|name| word(folder.join(name).join("status")) == "connected")
            .count()
    };
    names
        .iter()
        .filter(is_card)
        .filter_map(|name| {
            let device = folder.join(name).join("device");
            let about = fs::read_to_string(device.join("uevent")).ok()?;
            let place = about
                .lines()
                .find_map(|line| line.strip_prefix("PCI_SLOT_NAME="))?;
            Some(Card {
                place: place.into(),
                vendor: word(device.join("vendor")),
                memory: ["mem_info_vram_total", "lmem_total_bytes"]
                    .into_iter()
                    .filter_map(|file| word(device.join(file)).parse::<u64>().ok())
                    .max()
                    .unwrap_or(0),
                first: word(device.join("boot_vga")) == "1",
                screens: screens_of(name),
            })
        })
        .collect()
}

fn strongest(cards: &[Card]) -> Option<&Card> {
    let maker = |card: &Card| match card.vendor.as_str() {
        NVIDIA => 3,
        AMD => 2,
        INTEL => 1,
        _ => 0,
    };
    let on_a_slot = |card: &Card| !card.place.starts_with(BUS_OF_THE_BOARD);
    cards
        .iter()
        .max_by_key(|card| (on_a_slot(card), !card.first, card.memory, maker(card)))
}

fn for_opengl(cards: &[Card], nvidias_driver: bool) -> Vec<(&'static str, String)> {
    let Some(best) = strongest(cards).filter(|_| cards.len() > 1) else {
        return vec![];
    };
    if best.vendor != NVIDIA || !nvidias_driver {
        let place = best.place.replace([':', '.'], "_");
        return vec![("DRI_PRIME", format!("pci-{place}"))];
    }
    if cards.iter().all(|card| card.vendor == NVIDIA) {
        return vec![];
    }
    vec![
        ("__NV_PRIME_RENDER_OFFLOAD", "1".into()),
        ("__GLX_VENDOR_LIBRARY_NAME", "nvidia".into()),
    ]
}

fn screen_is_on_a_weaker_one(cards: &[Card]) -> bool {
    let elsewhere = cards.iter().any(|card| card.screens > 0);
    elsewhere && strongest(cards).is_some_and(|best| best.screens == 0)
}

pub fn variables_for_opengl() -> Vec<(&'static str, String)> {
    let nvidias_driver = Path::new(NVIDIAS_DRIVER).exists();
    for_opengl(&cards_in(Path::new(CARDS)), nvidias_driver)
}

pub fn about() -> Vec<String> {
    let maker = |card: &Card| match card.vendor.as_str() {
        NVIDIA => "NVIDIA",
        AMD => "AMD",
        INTEL => "Intel",
        _ => "another maker",
    };
    let link = |card: &Card, which: &str| {
        let device = Path::new("/sys/bus/pci/devices").join(&card.place);
        let speed = word(device.join(format!("{which}_link_speed")));
        let lanes = word(device.join(format!("{which}_link_width")));
        let speed = speed.split(" PCIe").next().unwrap_or("").to_string();
        format!("{speed} x{lanes}")
    };
    let line = |card: &Card| {
        format!(
            "Slot: {} from {}, {} screens, link {} of {}",
            card.place,
            maker(card),
            card.screens,
            link(card, "current"),
            link(card, "max")
        )
    };
    cards_in(Path::new(CARDS)).iter().map(line).collect()
}

pub fn screen_hangs_on_a_weaker_card() -> bool {
    screen_is_on_a_weaker_one(&cards_in(Path::new(CARDS)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(place: &str, vendor: &str, memory: u64, screens: usize) -> Card {
        Card {
            place: format!("0000:{place}"),
            vendor: vendor.into(),
            memory,
            first: screens > 0,
            screens,
        }
    }

    #[test]
    fn the_right_card_draws() {
        let intel = card("00:02.0", INTEL, 0, 1);
        let nvidia = card("01:00.0", NVIDIA, 0, 0);
        let small = card("05:00.0", AMD, 512 << 20, 1);
        let large = card("03:00.0", AMD, 8 << 30, 0);
        let arc = card("04:00.0", INTEL, 0, 0);
        let prime = |place: &str| vec![("DRI_PRIME", place.to_string())];

        assert_eq!(for_opengl(&[intel.clone()], true), []);
        assert_eq!(for_opengl(&[nvidia.clone(), nvidia.clone()], true), []);
        let laptop = [intel.clone(), nvidia.clone()];
        assert_eq!(for_opengl(&laptop, true)[0].0, "__NV_PRIME_RENDER_OFFLOAD");
        assert_eq!(for_opengl(&laptop, false), prime("pci-0000_01_00_0"));
        let two = [small.clone(), large.clone()];
        assert_eq!(for_opengl(&two, false), prime("pci-0000_03_00_0"));
        let both_from_intel = [intel.clone(), arc];
        assert_eq!(
            for_opengl(&both_from_intel, false),
            prime("pci-0000_04_00_0")
        );
        let amd_apu = card("06:00.0", AMD, 512 << 20, 1);
        let arc = both_from_intel[1].clone();
        assert_eq!(
            for_opengl(&[amd_apu, arc], false),
            prime("pci-0000_04_00_0")
        );

        assert!(screen_is_on_a_weaker_one(&laptop));
        assert!(!screen_is_on_a_weaker_one(&[intel]));
        let plugged_well = [card("00:02.0", INTEL, 0, 0), card("01:00.0", NVIDIA, 0, 2)];
        assert!(!screen_is_on_a_weaker_one(&plugged_well));
        assert!(!screen_is_on_a_weaker_one(&[]));
    }

    #[test]
    fn what_the_system_says() {
        let folder = std::env::temp_dir().join(format!("yx-cards-{}", std::process::id()));
        let put = |file: &str, text: &str| {
            let file = folder.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, format!("{text}\n")).unwrap();
        };
        put(
            "card1/device/uevent",
            "DRIVER=x\nPCI_SLOT_NAME=0000:03:00.0",
        );
        put("card1/device/vendor", AMD);
        put("card1/device/mem_info_vram_total", "8589934592");
        put("card1/device/boot_vga", "0");
        put("card1-DP-1/status", "disconnected");
        put("card10/device/uevent", "PCI_SLOT_NAME=0000:00:02.0");
        put("card10/device/vendor", INTEL);
        put("card10-HDMI-A-1/status", "connected");
        put("renderD128/device/vendor", AMD);
        let cards = cards_in(&folder);
        assert_eq!(cards.len(), 2);
        assert_eq!((cards[0].memory, cards[0].screens), (8 << 30, 0));
        assert_eq!((cards[1].memory, cards[1].screens), (0, 1));
        assert!(screen_is_on_a_weaker_one(&cards));
        fs::remove_dir_all(folder).unwrap();
    }
}
