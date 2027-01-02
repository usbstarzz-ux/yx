use std::fmt;
use std::fs;
use std::path::PathBuf;

use super::tune::Mode;
use crate::files::{self, config_dir, home};
use crate::words::Language;

const FORMAT: &str = "5";
pub const SHARPNESS: [u32; 5] = [100, 85, 75, 65, 50];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rate {
    Unlimited,
    Screen,
    Most(u32),
}

impl Default for Rate {
    fn default() -> Rate {
        Rate::Most(60)
    }
}

impl Rate {
    fn read(text: &str) -> Rate {
        if text.eq_ignore_ascii_case("screen") {
            return Rate::Screen;
        }
        match text.parse() {
            Ok(fps) if fps > 0 => Rate::Most(fps),
            _ => Rate::Unlimited,
        }
    }
}

impl fmt::Display for Rate {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Rate::Unlimited => formatter.write_str("unlimited"),
            Rate::Screen => formatter.write_str("screen"),
            Rate::Most(fps) => write!(formatter, "{fps}"),
        }
    }
}

macro_rules! choices {
    ($name:ident { $first:ident = $first_word:literal, $($other:ident = $word:literal),+ }) => {
        #[derive(Clone, Copy, Default, PartialEq, Debug)]
        pub enum $name {
            #[default]
            $first,
            $($other),+
        }

        impl $name {
            fn read(text: &str) -> $name {
                $(if text.eq_ignore_ascii_case($word) {
                    return $name::$other;
                })+
                $name::$first
            }

            pub fn word(self) -> &'static str {
                match self {
                    $name::$first => $first_word,
                    $($name::$other => $word),+
                }
            }
        }
    };
}

choices!(Start { Launcher = "launcher", Roblox = "roblox", Both = "both" });
choices!(Graphics { Auto = "auto", Vulkan = "vulkan", OpenGl = "opengl" });
choices!(Microphone { No = "no", Yes = "yes" });

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub mode: Mode,
    pub far_view: bool,
    pub graphics: Graphics,
    pub sharpness: Option<u32>,
    pub rate: Rate,
    pub counter: bool,
    pub saves_battery: bool,
    pub near_servers: bool,
    pub microphone: Microphone,
    pub vr: bool,
    pub start: Start,
    pub language: Option<Language>,
    pub own_updates: bool,
    pub links: bool,
    pub links_before: Option<String>,
    pub low_memory: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings::read("")
    }
}

impl Settings {
    pub fn file() -> PathBuf {
        config_dir().join("yx/settings")
    }

    pub fn load() -> Settings {
        let text = fs::read_to_string(Settings::file()).unwrap_or_default();
        let mut settings = Settings::read(&text);
        let told = text.lines().any(|l| {
            l.split_once('=')
                .is_some_and(|(k, _)| k.trim() == "microphone")
        });
        if !told {
            let answer = fs::read_to_string(files::microphone_answer()).unwrap_or_default();
            settings.microphone = Microphone::read(answer.trim());
        }
        settings
    }

    fn read(text: &str) -> Settings {
        let get = |key: &str| {
            text.lines()
                .filter_map(|line| line.split_once('='))
                .find(|(name, _)| name.trim() == key)
                .map(|(_, value)| value.trim().to_string())
        };
        let is = |key: &str, word: &str| get(key).is_some_and(|v| v.eq_ignore_ascii_case(word));
        let word = |key: &str| get(key).unwrap_or_default();
        let is_new = is("format", FORMAT);
        let mode = match Mode::read(&word("mode")) {
            Some(Mode::Own) if !is_new => Mode::Auto,
            mode => mode.unwrap_or(Mode::Auto),
        };
        let sharpness = word("sharpness").trim_end_matches('%').trim().parse().ok();
        let fps = word("fps");
        let rate = if fps.is_empty() {
            Rate::default()
        } else {
            match Rate::read(&fps) {
                Rate::Unlimited if !is_new => Rate::default(),
                rate => rate,
            }
        };
        Settings {
            mode,
            far_view: is("view", "far"),
            graphics: Graphics::read(&word("graphics")),
            sharpness: sharpness.map(|percent: u32| percent.clamp(50, 100)),
            rate,
            counter: is("counter", "on"),
            saves_battery: !is("battery", "full"),
            near_servers: !is_new || !is("servers", "any"),
            microphone: Microphone::read(&word("microphone")),
            vr: is("vr", "on"),
            start: Start::read(&word("start")),
            language: Language::with_code(&word("language")),
            own_updates: !is("yx-updates", "off"),
            links: is("links", "on"),
            links_before: get("links-before").filter(|value| !value.is_empty()),
            low_memory: is("low-memory", "on"),
        }
    }

    pub fn text(&self) -> String {
        let on = |value: bool| if value { "on" } else { "off" };
        let either =
            |first: bool, yes: &'static str, no: &'static str| if first { yes } else { no };
        let sharpness = self
            .sharpness
            .map_or("auto".into(), |percent| percent.to_string());
        let before = self.links_before.as_deref().unwrap_or("");
        let lines: [(&str, &str, &str); 16] = [
            (
                "auto, quality, balanced, fps, or own: what you set in Roblox's menu",
                "mode",
                self.mode.word(),
            ),
            (
                "far or short: how far you see with mode = fps",
                "view",
                either(self.far_view, "far", "short"),
            ),
            (
                "auto, vulkan, or opengl for older cards",
                "graphics",
                self.graphics.word(),
            ),
            (
                "auto, or from 50 to 100: below 100 yx makes the picture larger and sharpens it",
                "sharpness",
                &sharpness,
            ),
            (
                "60 by default, or unlimited, screen (as many pictures as it shows) or a number",
                "fps",
                &self.rate.to_string(),
            ),
            (
                "on: the game shows its frame rate, as Shift+F8 does",
                "counter",
                on(self.counter),
            ),
            (
                "save: 60 fps while a laptop runs on battery; or full",
                "battery",
                either(self.saves_battery, "save", "full"),
            ),
            (
                "near: yx looks for a server in your region before the game connects; or any",
                "servers",
                either(self.near_servers, "near", "any"),
            ),
            (
                "yes or no: whether Roblox may use the microphone for voice chat",
                "microphone",
                self.microphone.word(),
            ),
            (
                "on: the game is on a big screen in your VR headset, too",
                "vr",
                on(self.vr),
            ),
            (
                "what yx opens: launcher, roblox, or both, and then the launcher stays open",
                "start",
                self.start.word(),
            ),
            (
                "auto: the language of your desktop; or a code such as de or pt-BR",
                "language",
                self.language.map_or("auto", |language| language.code()),
            ),
            (
                "on: yx brings its own updates, too",
                "yx-updates",
                on(self.own_updates),
            ),
            (
                "on: yx opens the Play links of Roblox's website",
                "links",
                on(self.links),
            ),
            (
                "on: use less memory by lowering textures and render size",
                "low-memory",
                on(self.low_memory),
            ),
            ("", "links-before", before),
        ];
        let mut text = format!("format = {FORMAT}\n");
        for (about, key, value) in lines {
            if !about.is_empty() {
                text += &format!("# {about}\n");
            }
            text += &format!("{key} = {value}\n");
        }
        text
    }

    pub fn save(&self) {
        let path = Settings::file();
        let saved =
            fs::create_dir_all(path.parent().unwrap()).and_then(|_| fs::write(&path, self.text()));
        if let Err(error) = saved {
            eprintln!("yx: {}: {error}", path.display());
        }
    }
}

pub fn roblox_files() -> PathBuf {
    let new = PathBuf::from(home()).join("Library/Roblox");
    if cfg!(target_os = "macos") || std::env::var_os("YX_HOME").is_some() {
        return new;
    }
    let Some(old) = std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library")) else {
        return new;
    };

    if old.join("Roblox").is_dir() {
        fs::remove_dir(&new).ok();
        if !new.exists() {
            match fs::rename(old.join("Roblox"), &new) {
                Ok(()) => {
                    fs::remove_dir(&old).ok();
                }
                Err(error) => eprintln!("yx: Roblox's settings stay in {}: {error}", old.display()),
            }
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_the_file() {
        let settings = Settings {
            mode: Mode::Fps,
            far_view: true,
            graphics: Graphics::OpenGl,
            sharpness: Some(65),
            rate: Rate::Most(144),
            counter: true,
            saves_battery: false,
            near_servers: false,
            microphone: Microphone::No,
            vr: true,
            start: Start::Both,
            language: Language::all().last(),
            own_updates: false,
            links: true,
            links_before: Some("x.desktop".into()),
            low_memory: true,
        };
        assert!(settings.language.is_some());
        assert_eq!(Settings::read(&settings.text()), settings);
        assert_eq!(
            Settings::read(&Settings::default().text()),
            Settings::default()
        );
        let own = Settings {
            mode: Mode::Own,
            ..Settings::default()
        };
        assert_eq!(Settings::read(&own.text()), own);
        assert_eq!(
            Settings::read("graphics=OpenGL\nnonsense\n"),
            Settings {
                graphics: Graphics::OpenGl,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn files_of_earlier_versions() {
        let old = "mode = own\nview = short\ngraphics = metal\nfps = 144\nservers = any\n";
        assert_eq!(
            Settings::read(old),
            Settings {
                rate: Rate::Most(144),
                ..Settings::default()
            }
        );
        assert_eq!(Settings::read("mode = quality").mode, Mode::Quality);
        assert!(Settings::default().near_servers);
        assert_eq!(Settings::default().mode, Mode::Auto);
        assert_eq!(Settings::default().rate, Rate::Most(60));
    }

    #[test]
    fn old_unlimited_becomes_60() {
        for text in [
            "",
            "fps = unlimited\n",
            "fps = 0\n",
            "format = 4\nfps = unlimited\n",
            "format = 4\nfps = 0\n",
            "format = 4\nfps =\n",
            "format = 3\n",
        ] {
            assert_eq!(Settings::read(text).rate, Rate::Most(60), "{text:?}");
        }
        for (text, rate) in [
            ("format = 4\nfps = 144\n", Rate::Most(144)),
            ("format = 4\nfps = screen\n", Rate::Screen),
            ("format = 5\nfps = unlimited\n", Rate::Unlimited),
            ("format = 5\nfps = 0\n", Rate::Unlimited),
            ("format = 5\nfps = 60\n", Rate::Most(60)),
        ] {
            assert_eq!(Settings::read(text).rate, rate, "{text:?}");
        }
    }

    #[test]
    fn starts() {
        assert_eq!(Settings::default().start, Start::Launcher);
        assert!(Settings::default().own_updates);
        for (text, start) in [
            ("Roblox", Start::Roblox),
            ("both", Start::Both),
            ("x", Start::Launcher),
        ] {
            assert_eq!(Settings::read(&format!("start = {text}")).start, start);
        }
    }

    #[test]
    fn sharpness_override_is_kept() {
        assert_eq!(Settings::default().sharpness, None);
        for percent in SHARPNESS {
            let text = format!("sharpness = {percent}");
            assert_eq!(Settings::read(&text).sharpness, Some(percent));
        }
        assert_eq!(Settings::read("sharpness = 20").sharpness, Some(50));
        assert_eq!(Settings::read("sharpness = 120").sharpness, Some(100));
        assert!(!Settings::default().low_memory);
        assert!(Settings::read("low-memory = on").low_memory);
    }

    #[test]
    fn numbers() {
        for (text, rate) in [
            ("Screen", Rate::Screen),
            ("unlimited", Rate::Unlimited),
            ("0", Rate::Unlimited),
            ("60", Rate::Most(60)),
        ] {
            assert_eq!(
                Settings::read(&format!("format = 5\nfps = {text}")).rate,
                rate
            );
        }
        for (text, percent) in [
            ("auto", None),
            ("75", Some(75)),
            ("85 %", Some(85)),
            ("5", Some(50)),
        ] {
            let settings = Settings::read(&format!("sharpness = {text}"));
            assert_eq!(settings.sharpness, percent);
        }
    }
}
