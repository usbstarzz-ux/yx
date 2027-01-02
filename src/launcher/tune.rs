use std::fs;
use std::path::{Path, PathBuf};

use super::auto::{Wish, HIGHEST};
use super::hardware::{Class, Hardware};
use crate::files::write_private;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Auto,
    Quality,
    Balanced,
    Fps,
    Own,
}

const MODES: [(Mode, &str); 5] = [
    (Mode::Auto, "auto"),
    (Mode::Quality, "quality"),
    (Mode::Balanced, "balanced"),
    (Mode::Fps, "fps"),
    (Mode::Own, "own"),
];

impl Mode {
    pub fn read(text: &str) -> Option<Mode> {
        let known = |(_, word): &&(Mode, &str)| text.eq_ignore_ascii_case(word);
        MODES.iter().find(known).map(|(mode, _)| *mode)
    }

    pub fn word(self) -> &'static str {
        let own = MODES.iter().find(|(mode, _)| *mode == self);
        own.map_or("auto", |(_, word)| word)
    }

    pub fn wish(self, far: bool) -> Option<Wish> {
        match self {
            Mode::Auto => Some(Wish::Auto),
            Mode::Quality => Some(Wish::Quality),
            Mode::Balanced => Some(Wish::Balanced),
            Mode::Fps => Some(Wish::Fps { far }),
            Mode::Own => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Graphics {
    level: u32,
    style: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    graphics: Graphics,
    flags: Vec<(&'static str, &'static str)>,
}

const FASTEST: u32 = 0;
const BALANCED: u32 = 1;
const FINEST: u32 = 2;

const LEVEL: &str = "SavedQualityLevel";
const ENGINE: &str = "GraphicsQualityLevel";
const STYLE: &str = "GraphicsOptimizationMode";
const MAX_QUALITY: &str = "MaxQualityEnabled";
const FRAME_LIMIT: &str = "FramerateCap";
const ENGINE_LEVELS: u32 = 21;
pub const NO_LIMIT: u32 = 9999;
const CHOSEN: &str = "chosen";

const EMPTY_SETTINGS: &str = r#"<roblox xmlns:xmime="http://www.w3.org/2005/05/xmlmime" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="http://www.roblox.com/roblox.xsd" version="4">
	<External>null</External>
	<External>nil</External>
	<Item class="UserGameSettings" referent="RBX0">
		<Properties>
		</Properties>
	</Item>
</roblox>
"#;

fn largest_textures(hardware: &Hardware) -> u32 {
    let gigabytes = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
    let own = hardware.card.as_ref().filter(|card| !card.shares_memory);
    let of_the_card = own.map(|card| gigabytes(card.memory));
    let size = match gigabytes(hardware.memory) {
        memory if memory > 0.1 && memory < 4.5 => 0,
        memory if memory > 0.1 && memory < 6.5 => 1,
        _ => match of_the_card {
            Some(memory) if memory < 2.5 => 1,
            Some(memory) if memory > 5.5 => 3,
            _ => 2,
        },
    };
    size.min(2)
}

impl Tuning {
    pub fn new(mode: Mode, level: u32, hardware: &Hardware) -> Tuning {
        let textures = |size: u32| {
            [
                ("DFFlagTextureQualityOverrideEnabled", "True"),
                (
                    "DFIntTextureQualityOverride",
                    ["0", "1", "2", "3"][size as usize],
                ),
            ]
        };
        let largest = largest_textures(hardware);
        let class = hardware.class();
        let mut flags = vec![];
        if mode == Mode::Fps {
            flags.extend(textures(largest.min(class as u32)));
            flags.extend([
                ("DFIntDebugFRMQualityLevelOverride", "1"),
                ("FIntDebugForceMSAASamples", "1"),
                ("DFFlagDebugPauseVoxelizer", "True"),
                ("FIntFRMMinGrassDistance", "0"),
                ("FIntFRMMaxGrassDistance", "0"),
                ("DFIntCSGLevelOfDetailSwitchingDistance", "0"),
                ("DFIntCSGLevelOfDetailSwitchingDistanceL12", "0"),
                ("DFIntCSGLevelOfDetailSwitchingDistanceL23", "0"),
                ("DFIntCSGLevelOfDetailSwitchingDistanceL34", "0"),
            ]);
            if class == Class::Weak {
                flags.push(("DFFlagDisableDPIScale", "True"));
            }
        } else {
            let weak = class == Class::Weak;
            let lower = weak
                && hardware
                    .card
                    .as_ref()
                    .is_some_and(|card| card.is_intel() || card.on_mesa());
            if largest < 2 || largest == 2 && (level >= 8 || lower && level >= 4) {
                flags.extend(textures(if lower { largest.min(1) } else { largest }));
            }
            if weak || level <= 5 {
                flags.push(("FIntDebugForceMSAASamples", "1"));
            }
            if weak && mode == Mode::Auto && level <= 3 {
                flags.push(("DFIntDebugFRMQualityLevelOverride", "1"));
            }
        }
        let style = match level {
            _ if mode == Mode::Fps => FASTEST,
            0..=3 => FASTEST,
            4..=7 => BALANCED,
            _ if class == Class::Weak => BALANCED,
            _ => FINEST,
        };
        Tuning {
            graphics: Graphics { level, style },
            flags,
        }
    }

    #[cfg(test)]
    pub fn textures(&self) -> &'static str {
        let own = |(name, _): &&(&str, &str)| *name == "DFIntTextureQualityOverride";
        self.flags
            .iter()
            .find(own)
            .map_or("as Roblox likes", |(_, size)| size)
    }

    fn flags_file(&self) -> String {
        let lines: Vec<_> = self
            .flags
            .iter()
            .map(|(name, value)| format!("  \"{name}\": \"{value}\""))
            .collect();
        format!("{{\n{}\n}}\n", lines.join(",\n"))
    }
}

fn place_of(text: &str, name: &str) -> Option<(usize, usize)> {
    let start = text.find(&format!(" name=\"{name}\">"))? + name.len() + 9;
    let end = start + text[start..].find('<')?;
    Some((start, end))
}

fn get(text: &str, name: &str) -> Option<u32> {
    let (start, end) = place_of(text, name)?;
    text[start..end].trim().parse().ok()
}

fn put_text(text: &str, kind: &str, name: &str, value: &str) -> String {
    if let Some((start, end)) = place_of(text, name) {
        return format!("{}{value}{}", &text[..start], &text[end..]);
    }
    let line = format!("\t<{kind} name=\"{name}\">{value}</{kind}>\n\t\t</Properties>");
    text.replacen("</Properties>", &line, 1)
}

fn put(text: &str, kind: &str, name: &str, value: u32) -> String {
    put_text(text, kind, name, &value.to_string())
}

fn engine_level(level: u32) -> Option<u32> {
    if !(1..=HIGHEST).contains(&level) {
        return None;
    }
    let spread = ENGINE_LEVELS - 1;
    let half = (HIGHEST - 1) / 2;
    Some(1 + ((level - 1) * spread + half) / (HIGHEST - 1))
}

fn relax_max_quality(text: &str) -> String {
    let Some((start, end)) = place_of(text, MAX_QUALITY) else {
        return text.to_string();
    };
    if !text[start..end].trim().eq_ignore_ascii_case("true") {
        return text.to_string();
    }
    format!("{}false{}", &text[..start], &text[end..])
}

fn change(file: &Path, change: impl FnOnce(String) -> String) -> std::io::Result<()> {
    let before = fs::read_to_string(file).ok();
    let after = change(before.clone().unwrap_or(EMPTY_SETTINGS.into()));
    if before.as_ref() != Some(&after) {
        fs::create_dir_all(file.parent().unwrap())?;
        write_private(file, after.as_bytes(), false)?;
    }
    Ok(())
}

pub fn lift_frame_limit(file: &Path) -> std::io::Result<()> {
    const HIGHEST_IN_THE_MENU: u32 = 240;
    change(file, |text| match get(&text, FRAME_LIMIT) {
        None | Some(HIGHEST_IN_THE_MENU) => put(&text, "int", FRAME_LIMIT, NO_LIMIT),
        Some(_) => text,
    })
}

#[cfg(target_os = "macos")]
pub fn set_frame_limit(file: &Path, most: u32) -> std::io::Result<()> {
    change(file, |text| put(&text, "int", FRAME_LIMIT, most))
}

pub struct Places {
    pub settings: PathBuf,
    pub app: PathBuf,
    pub notes: PathBuf,
}

#[derive(Default)]
struct Notes {
    tuned: Option<Graphics>,
    before: Option<Graphics>,
    chosen: bool,
}

impl Notes {
    fn read(text: &str) -> Notes {
        let find = |key: &str| {
            let line = text.lines().find_map(|line| line.strip_prefix(key))?;
            let (level, style) = line.trim().split_once(' ')?;
            Some(Graphics {
                level: level.parse().ok()?,
                style: style.parse().ok()?,
            })
        };
        Notes {
            tuned: find("tuned "),
            before: find("before "),
            chosen: text.lines().any(|line| line == CHOSEN),
        }
    }

    fn text(&self) -> String {
        let mut text: String = [("tuned", self.tuned), ("before", self.before)]
            .into_iter()
            .filter_map(|(key, graphics)| {
                let Graphics { level, style } = graphics?;
                Some(format!("{key} {level} {style}\n"))
            })
            .collect();
        if self.chosen {
            text += &format!("{CHOSEN}\n");
        }
        text
    }
}

fn set_graphics(file: &Path, graphics: Graphics) -> std::io::Result<()> {
    change(file, |text| {
        let text = put(&text, "token", STYLE, graphics.style);
        let text = put(&text, "token", LEVEL, graphics.level);
        let text = match engine_level(graphics.level) {
            Some(level) => put(&text, "int", ENGINE, level),
            None => text,
        };
        if graphics.level < HIGHEST {
            relax_max_quality(&text)
        } else {
            text
        }
    })
}

impl Places {
    fn file(&self) -> PathBuf {
        self.notes.join("tuned")
    }

    fn read_notes(&self) -> Notes {
        Notes::read(&fs::read_to_string(self.file()).unwrap_or_default())
    }

    fn write_notes(&self, notes: &Notes) -> std::io::Result<()> {
        fs::create_dir_all(&self.notes)?;
        fs::write(self.file(), notes.text())
    }

    fn graphics_now(&self) -> Graphics {
        let text = fs::read_to_string(&self.settings).unwrap_or_default();
        Graphics {
            level: get(&text, LEVEL).unwrap_or(0),
            style: get(&text, STYLE).unwrap_or(BALANCED),
        }
    }

    pub fn choose_anew(&self) -> std::io::Result<()> {
        let notes = self.read_notes();
        self.write_notes(&Notes {
            before: notes.before.or(Some(self.graphics_now())),
            tuned: None,
            chosen: true,
        })
    }

    pub fn by_hand(&self) -> Option<u32> {
        let tuned = self.read_notes().tuned?;
        let now = self.graphics_now().level;
        (now != tuned.level).then_some(now)
    }

    pub fn most(&self) -> Option<u32> {
        let notes = self.read_notes();
        if notes.chosen {
            return None;
        }
        let before = notes.before.unwrap_or_else(|| self.graphics_now());
        (1..HIGHEST).contains(&before.level).then_some(before.level)
    }

    pub fn tuned_level(&self) -> Option<u32> {
        self.read_notes().tuned.map(|tuned| tuned.level)
    }

    fn choose_graphics(&self, wanted: Option<Graphics>) -> std::io::Result<()> {
        let notes = self.read_notes();
        let Some(graphics) = wanted else {
            if let Some(before) = notes.before {
                set_graphics(&self.settings, before)?;
            }
            return match fs::remove_file(self.file()) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            };
        };
        if notes.tuned == wanted || self.by_hand().is_some() {
            return Ok(());
        }
        let now = self.graphics_now();
        set_graphics(&self.settings, graphics)?;
        self.write_notes(&Notes {
            tuned: wanted,
            before: notes.before.or(Some(now)),
            chosen: notes.chosen,
        })
    }

    fn put_flags(&self, wanted: Option<String>) -> std::io::Result<bool> {
        let folder = self.app.join("Contents/MacOS/ClientSettings");
        let file = folder.join("ClientAppSettings.json");
        let copy = self.notes.join("flags.json");
        let there = fs::read_to_string(&file).ok();
        let ours = fs::read_to_string(&copy).ok();
        if there.is_some() && there != ours {
            return Ok(false);
        }
        match wanted {
            Some(text) => {
                fs::create_dir_all(&folder)?;
                fs::write(&copy, &text)?;
                fs::write(&file, &text)?;
            }
            None if ours.is_some() => {
                if there.is_some() {
                    fs::remove_file(&file)?;
                    fs::remove_dir(&folder).ok();
                }
                fs::remove_file(&copy)?;
            }
            None => {}
        }
        Ok(true)
    }

    pub fn apply(&self, tuning: Option<&Tuning>) -> std::io::Result<()> {
        if tuning.is_some() {
            fs::create_dir_all(&self.notes)?;
        }
        self.choose_graphics(tuning.map(|tuning| tuning.graphics))?;
        let flags = tuning.filter(|tuning| !tuning.flags.is_empty());
        if !self.put_flags(flags.map(Tuning::flags_file))? {
            eprintln!("yx: there is a ClientAppSettings.json that yx did not write, so it stays");
        }
        if tuning.is_none() {
            fs::remove_dir(&self.notes).ok();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::hardware::Card;

    fn pc(megabytes: u64) -> Hardware {
        Hardware {
            card: Some(Card {
                name: "NVIDIA GeForce RTX 5050".into(),
                shares_memory: false,
                memory: megabytes << 20,
                driver: String::new(),
            }),
            ..Hardware::default()
        }
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("yx-{name}-{}", std::process::id()));
        fs::remove_dir_all(&folder).ok();
        fs::create_dir(&folder).unwrap();
        folder
    }

    #[test]
    fn tunings_fit_the_computer() {
        let flag = |mode, level, hardware: &Hardware, name: &str| {
            let tuning = Tuning::new(mode, level, hardware);
            if tuning.flags.is_empty() {
                return String::new();
            }
            let flags = crate::json::Json::read(&tuning.flags_file()).unwrap();
            flags.get(name).text().to_string()
        };
        let textures = "DFIntTextureQualityOverride";
        let smoothing = "FIntDebugForceMSAASamples";
        let few = "DFIntDebugFRMQualityLevelOverride";
        assert_eq!(flag(Mode::Auto, 9, &pc(8151), textures), "2");
        assert_eq!(flag(Mode::Auto, 6, &pc(8151), textures), "");
        assert_eq!(flag(Mode::Auto, 6, &pc(2048), textures), "1");
        assert_eq!(flag(Mode::Auto, 9, &pc(4096), textures), "2");
        assert_eq!(flag(Mode::Quality, 9, &pc(8151), textures), "2");
        assert_eq!(flag(Mode::Balanced, 9, &pc(8151), textures), "2");
        assert_eq!(flag(Mode::Auto, 5, &pc(8151), smoothing), "1");
        assert_eq!(flag(Mode::Auto, 6, &pc(8151), smoothing), "");
        assert_eq!(flag(Mode::Auto, 1, &pc(8151), few), "");
        assert_eq!(flag(Mode::Fps, 10, &pc(8151), few), "1");
        assert_eq!(flag(Mode::Fps, 10, &pc(8151), textures), "2");
        assert_eq!(flag(Mode::Fps, 1, &pc(1024), textures), "0");
        let little = Hardware {
            memory: 4 << 30,
            ..pc(8151)
        };
        assert_eq!(flag(Mode::Quality, 9, &little, textures), "0");
        for (level, style) in [(1, FASTEST), (3, FASTEST), (4, BALANCED), (8, FINEST)] {
            let tuning = Tuning::new(Mode::Auto, level, &pc(8151));
            assert_eq!(tuning.graphics, Graphics { level, style });
        }
        assert_eq!(
            Tuning::new(Mode::Fps, 10, &pc(8151)).graphics.style,
            FASTEST
        );
        let weak = Hardware {
            card: Some(Card {
                name: "Intel(R) UHD Graphics 620 (KBL GT2)".into(),
                shares_memory: true,
                memory: 8 << 30,
                driver: "Intel open-source Mesa driver, Mesa 25.1".into(),
            }),
            memory: 8 << 30,
            ..Hardware::default()
        };
        assert_eq!(flag(Mode::Auto, 3, &weak, textures), "");
        assert_eq!(flag(Mode::Auto, 6, &weak, textures), "1");
        assert_eq!(flag(Mode::Auto, 9, &weak, textures), "1");
        assert_eq!(flag(Mode::Auto, 3, &weak, few), "1");
        assert_eq!(flag(Mode::Auto, 6, &weak, smoothing), "1");
        assert_eq!(
            Tuning::new(Mode::Auto, 9, &weak).graphics.style,
            BALANCED
        );
    }

    #[test]
    fn numbers_in_the_settings() {
        let text = put(EMPTY_SETTINGS, "token", LEVEL, 10);
        let text = put(&text, "int", FRAME_LIMIT, 60);
        assert_eq!(
            (get(&text, LEVEL), get(&text, FRAME_LIMIT)),
            (Some(10), Some(60))
        );
        assert_eq!(get(&text, STYLE), None);
        assert!(text.contains("\t\t\t<token name=\"SavedQualityLevel\">10</token>\n"));
        let text = put(&text, "token", LEVEL, 3);
        assert_eq!(get(&text, LEVEL), Some(3));
        assert_eq!(text.matches(LEVEL).count(), 1);
        assert_eq!(text.matches("</Properties>").count(), 1);
    }

    #[test]
    fn dial_levels_span_the_engine_range() {
        let levels: Vec<_> = (1..=HIGHEST)
            .map(|level| engine_level(level).unwrap())
            .collect();
        assert_eq!(levels, [1, 3, 5, 8, 10, 12, 14, 17, 19, 21]);
        assert!(levels.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!((levels[0], levels[levels.len() - 1]), (1, ENGINE_LEVELS));
        assert_eq!(engine_level(0), None);
        assert_eq!(engine_level(HIGHEST + 1), None);
    }

    #[test]
    fn engine_level_goes_with_the_dial() {
        let folder = folder("engine");
        let file = folder.join("settings.xml");
        let read = || fs::read_to_string(&file).unwrap();
        set_graphics(
            &file,
            Graphics {
                level: 10,
                style: FINEST,
            },
        )
        .unwrap();
        let text = read();
        assert_eq!(
            (get(&text, LEVEL), get(&text, ENGINE), get(&text, STYLE)),
            (Some(10), Some(21), Some(FINEST))
        );
        assert_eq!(text.matches("name=\"GraphicsQualityLevel\"").count(), 1);
        set_graphics(
            &file,
            Graphics {
                level: 4,
                style: BALANCED,
            },
        )
        .unwrap();
        let text = read();
        assert_eq!(
            (get(&text, LEVEL), get(&text, ENGINE), get(&text, STYLE)),
            (Some(4), Some(8), Some(BALANCED))
        );
        assert_eq!(text.matches("name=\"GraphicsQualityLevel\"").count(), 1);
        assert_eq!(text.matches("</Properties>").count(), 1);
        assert_eq!(get(&text, MAX_QUALITY), None);
        assert!(!text.contains("MaxQualityEnabled"));

        let maxed = put_text(&text, "bool", MAX_QUALITY, "true");
        fs::write(&file, &maxed).unwrap();
        set_graphics(
            &file,
            Graphics {
                level: 9,
                style: FINEST,
            },
        )
        .unwrap();
        let text = read();
        assert_eq!(get(&text, ENGINE), Some(19));
        assert!(text.contains("<bool name=\"MaxQualityEnabled\">false</bool>"));

        let maxed = put_text(&text, "bool", MAX_QUALITY, "true");
        fs::write(&file, &maxed).unwrap();
        set_graphics(
            &file,
            Graphics {
                level: 10,
                style: FINEST,
            },
        )
        .unwrap();
        assert!(read().contains("<bool name=\"MaxQualityEnabled\">true</bool>"));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_the_highest_limit_is_lifted() {
        let folder = folder("cap");
        let file = folder.join("new/x.xml");
        lift_frame_limit(&file).unwrap();
        let limit = || get(&fs::read_to_string(&file).unwrap(), FRAME_LIMIT);
        assert_eq!(limit(), Some(NO_LIMIT));
        for (before, after) in [(240, NO_LIMIT), (120, 120), (NO_LIMIT, NO_LIMIT)] {
            fs::write(&file, put(EMPTY_SETTINGS, "int", FRAME_LIMIT, before)).unwrap();
            lift_frame_limit(&file).unwrap();
            assert_eq!(limit(), Some(after));
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn modes_come_and_go() {
        let folder = folder("tune");
        let places = Places {
            settings: folder.join("settings.xml"),
            app: folder.join("Roblox.app"),
            notes: folder.join("notes"),
        };
        let file = places
            .app
            .join("Contents/MacOS/ClientSettings/ClientAppSettings.json");
        let level = || get(&fs::read_to_string(&places.settings).unwrap(), LEVEL);
        let own = put(EMPTY_SETTINGS, "token", LEVEL, 5);
        fs::create_dir_all(places.app.join("Contents/MacOS")).unwrap();
        fs::write(&places.settings, &own).unwrap();

        places.apply(None).unwrap();
        assert_eq!(fs::read_to_string(&places.settings).unwrap(), own);
        assert_eq!((places.most(), places.by_hand()), (Some(5), None));

        let fps = Tuning::new(Mode::Fps, 1, &pc(8151));
        places.apply(Some(&fps)).unwrap();
        assert_eq!((level(), file.exists()), (Some(1), true));
        assert_eq!((places.most(), places.by_hand()), (Some(5), None));

        let changed = fs::read_to_string(&places.settings)
            .unwrap()
            .replace(">1<", ">3<");
        fs::write(&places.settings, changed).unwrap();
        fs::remove_file(&file).unwrap();
        places.apply(Some(&fps)).unwrap();
        assert_eq!((level(), file.exists()), (Some(3), true));
        assert_eq!(places.by_hand(), Some(3));
        let learned = Tuning::new(Mode::Balanced, 7, &pc(4096));
        places.apply(Some(&learned)).unwrap();
        assert_eq!((level(), file.exists()), (Some(3), false));

        places.choose_anew().unwrap();
        assert_eq!((places.most(), places.by_hand()), (None, None));
        places.apply(Some(&learned)).unwrap();
        assert_eq!((level(), file.exists()), (Some(7), false));
        assert_eq!((places.most(), places.tuned_level()), (None, Some(7)));

        places.apply(None).unwrap();
        assert_eq!(level(), Some(5));

        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{\"mine\": 1}").unwrap();
        places.apply(Some(&fps)).unwrap();
        places.apply(None).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "{\"mine\": 1}");
        fs::remove_dir_all(folder).unwrap();
    }
}
