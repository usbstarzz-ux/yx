use super::graph;
use super::paint::{Card, Choice, Painter};
use super::{rect, Spot, Tab};
use crate::graphics::pen::{FULL, SOFT, TEXT};
use crate::launcher::board::{Act, Board, Past, View};
use crate::launcher::hardware::Hardware;
use crate::launcher::measure::Speed;
use crate::launcher::picked::{Picked, Way};
use crate::launcher::settings::{Graphics, Microphone, Rate, Settings, Start, SHARPNESS};
use crate::launcher::tips::State;
use crate::launcher::tune::Mode;
use crate::words::{say, Language};

const ON_MACOS: bool = cfg!(target_os = "macos");

pub struct Shown {
    pub view: View,
    pub note: String,
    pub news: Option<String>,
    pub settings: Settings,
    pub past: Past,
    pub hardware: Option<Hardware>,
    pub speed: Option<Speed>,
    pub measures: bool,
    pub picked: Option<Picked>,
    pub tips: Vec<String>,
    pub version: Option<String>,
    pub installed: bool,
    pub stuck: bool,
}

impl Shown {
    pub fn of(board: &Board, state: &State) -> Shown {
        let (view, note) = board.look();
        Shown {
            view,
            note,
            news: board.news(),
            settings: board.settings(),
            past: board.past(),
            hardware: board.hardware().cloned(),
            speed: board.speed(),
            measures: board.measures(),
            picked: board.picked(),
            tips: board.tips(state),
            version: board.version(),
            installed: board.installed(),
            stuck: board.stuck(),
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.view, View::Busy(..))
    }

    pub fn play_label(&self) -> String {
        match &self.view {
            View::Busy(text, _) => text.clone(),
            View::Playing => say!("Show Roblox"),
            View::Failed(_) if self.stuck => say!("Restart Roblox"),
            View::Failed(_) => say!("Try again"),
            View::Ready if self.installed => say!("Play"),
            View::Ready => say!("Install and play"),
        }
    }

    pub fn play_progress(&self) -> Option<Option<f64>> {
        match &self.view {
            View::Busy(_, part) => Some(*part),
            _ => None,
        }
    }

    fn headline(&self) -> String {
        match &self.view {
            View::Busy(..) => say!("One moment"),
            View::Playing => say!("Roblox is open"),
            View::Failed(_) => say!("That did not work"),
            View::Ready if self.installed => say!("Ready to play"),
            View::Ready => say!("Roblox is not here yet"),
        }
    }
}

fn choice(act: Act, label: impl Into<String>, chosen: bool) -> Choice {
    Choice {
        spot: Spot::Do(act),
        label: label.into(),
        chosen,
    }
}

fn card(act: Act, chosen: bool, title: String, about: String) -> Card {
    Card {
        spot: Spot::Do(act),
        title,
        about,
        chosen,
    }
}

pub fn draw(tab: Tab, painter: &mut Painter, shown: &Shown) {
    match tab {
        Tab::Play => play(painter, shown),
        Tab::Graphics => graphics(painter, shown),
        Tab::Speed => speed(painter, shown),
        Tab::Online => online(painter, shown),
        Tab::System => system_page(painter, shown),
    }
}

fn play(painter: &mut Painter, shown: &Shown) {
    const TEXT_WIDTH: f64 = 316.0;
    const BUTTON_WIDTH: f64 = 292.0;
    const BOX_HEIGHT: f64 = 224.0;
    let (x, top) = (painter.x, painter.y);
    let mut y = top + 36.0;
    for line in painter
        .pen
        .lines(27.0, true, &shown.headline(), TEXT_WIDTH)
        .iter()
        .take(2)
    {
        painter.pen.text(x, y, 0.0, 27.0, true, line, FULL);
        y += 32.0;
    }
    let (text, color) = match &shown.view {
        View::Failed(reason) => (reason.as_str(), TEXT),
        _ => (shown.note.as_str(), SOFT),
    };
    let mut lines = painter.pen.wrapped(13.0, text, TEXT_WIDTH);
    if let Some(news) = &shown.news {
        lines.extend(painter.pen.wrapped(13.0, news, TEXT_WIDTH));
    }
    y -= 6.0;
    let room = (((top + 148.0 - 10.0 - y) / 18.0).floor() as usize + 1).min(5);
    for line in lines.iter().take(room) {
        painter.pen.text(x, y, 0.0, 13.0, false, line, color);
        y += 18.0;
    }

    let button = rect(x, top + 148.0, BUTTON_WIDTH, 54.0);
    painter.main_button(button, &shown.play_label(), shown.play_progress(), 17.0);
    if let Some(game) = &shown.past.game {
        let place = rect(x, button.y + 68.0, BUTTON_WIDTH, 36.0);
        let label = say!("Back to {}", game.name);
        painter.outlined(Spot::Do(Act::LastGame), place, &label, !shown.is_busy());
    }

    let wide = (painter.wide - 14.0) / 2.0;
    let y = top + 284.0;
    let left = rect(x, y, wide, BOX_HEIGHT);
    painter.box_with(Some(Spot::Tab(Tab::Graphics)), left);
    picked_box(painter, shown, left.x + 18.0, left.y, wide - 36.0);
    let right = rect(x + wide + 14.0, y, wide, BOX_HEIGHT);
    painter.box_with(None, right);
    graph::draw(painter, &shown.past.games, right);
    painter.y = y + BOX_HEIGHT;
    if let Some(tip) = shown.tips.first() {
        let row = rect(x, painter.y + 8.0, painter.wide, 28.0);
        painter.short_tip(Spot::Tab(Tab::Speed), row, tip);
        painter.y += 22.0;
    }
}

fn name_of(mode: Mode) -> String {
    match mode {
        Mode::Auto => say!("Auto"),
        Mode::Quality => say!("Quality"),
        Mode::Balanced => say!("Balanced"),
        Mode::Fps => say!("Max FPS"),
        Mode::Own => say!("Roblox's menu"),
    }
}

fn picked_box(painter: &mut Painter, shown: &Shown, x: f64, top: f64, wide: f64) {
    let title = say!("Picked for this PC");
    painter
        .pen
        .text(x, top + 28.0, 0.0, 13.0, false, &title, SOFT);
    let Some(picked) = &shown.picked else {
        let text = say!("Reading your hardware");
        painter
            .pen
            .text(x, top + 56.0, 0.0, 14.0, false, &text, TEXT);
        painter.meter(rect(x, top + 67.0, wide, 7.0), 0);
        return;
    };
    let settings = &shown.settings;
    let headline = match picked.choice {
        Some(_) if settings.mode == Mode::Fps && picked.level() > 0 => {
            say!("Few effects, view {} of 10", picked.level())
        }
        Some(_) if picked.level() > 0 => say!("Graphics {} of 10", picked.level()),
        Some(_) => say!("Roblox's own automatic graphics"),
        None => say!("Graphics from Roblox's menu"),
    };
    let (size, headline) = painter.squeezed(18.0, true, &headline, wide);
    painter
        .pen
        .text(x, top + 56.0, 0.0, size, true, &headline, FULL);
    let mut facts = vec![
        (say!("Mode"), name_of(settings.mode)),
        (say!("Draws with"), picked.about_the_way()),
    ];
    if !ON_MACOS {
        facts.push((say!("Sharpness"), format!("{} %", picked.percent(settings))));
    }
    if picked.choice.is_some() {
        facts.push((say!("Aims at"), format!("{:.0} fps", picked.goal())));
    }
    let mut y = top + 82.0;
    if picked.choice.is_some() {
        painter.meter(rect(x, top + 67.0, wide, 7.0), picked.level());
        y += 14.0;
    }
    for (name, value) in &facts {
        let room = wide - painter.pen.width(13.0, false, value) - 10.0;
        let name = painter.pen.fitted(13.0, false, name, room);
        painter.pen.text(x, y, 0.0, 13.0, false, &name, SOFT);
        painter.pen.text(x + wide, y, 1.0, 13.0, false, value, TEXT);
        y += 20.0;
    }
    y += 6.0;
    let why = format!("{} {}", picked.why_this_choice(), picked.where_from());
    let room = ((top + 224.0 - 12.0 - y) / 16.0).floor() as usize + 1;
    for line in painter
        .pen
        .wrapped(12.0, why.trim(), wide)
        .iter()
        .take(room)
    {
        painter.pen.text(x, y, 0.0, 12.0, false, line, SOFT);
        y += 16.0;
    }
}

fn graphics(painter: &mut Painter, shown: &Shown) {
    let settings = &shown.settings;
    painter.title(
        &say!("Graphics"),
        &say!("What Roblox looks like, and what that costs."),
    );
    painter.section(&say!("What matters to you?"));
    let mode = |mode: Mode, about: String| {
        card(Act::Mode(mode), settings.mode == mode, name_of(mode), about)
    };
    let auto = mode(
        Mode::Auto,
        say!(
            "The best choice for most. yx measures your PC and learns from your games: smooth first, \
             then as pretty as it gets."
        ),
    );
    let picked = shown.picked.as_ref().filter(|_| auto.chosen);
    let level = picked.map_or(0, |picked| picked.level());
    let now = picked.map_or(String::new(), |picked| {
        let goal = format!("{:.0}", picked.goal());
        if ON_MACOS {
            return say!("Now: graphics {} of 10, for {} fps.", picked.level(), goal);
        }
        say!(
            "Now: graphics {} of 10, sharpness {} %, for {} fps.",
            picked.level(),
            picked.percent(settings),
            goal
        )
    });
    painter.wide_card(&auto, if level > 0 { &now } else { "" }, level);
    painter.cards(
        2,
        &[
            mode(
                Mode::Quality,
                say!(
                    "As pretty as your PC can do at 60 fps. For slow and beautiful games, and for \
                     strong graphics cards."
                ),
            ),
            mode(
                Mode::Balanced,
                say!(
                    "Good looks with power to spare. Quieter and cooler, and steady in crowded \
                     games."
                ),
            ),
            mode(
                Mode::Fps,
                say!(
                    "As few effects as possible. For shooters, for screens with a high rate and for \
                     weak PCs."
                ),
            ),
            mode(
                Mode::Own,
                say!(
                    "yx changes nothing. The graphics you set in Roblox's own menu count, and yx \
                     adds nothing to them."
                ),
            ),
        ],
    );
    if settings.mode == Mode::Fps {
        painter.section(&say!("How far do you want to see?"));
        let view = |far: bool, title: String, about: String| {
            card(Act::FarView(far), settings.far_view == far, title, about)
        };
        painter.cards(
            2,
            &[
                view(
                    false,
                    say!("Only what is near"),
                    say!("The most fps. Things far away do not show up."),
                ),
                view(
                    true,
                    say!("As far as your PC can"),
                    say!("You see opponents from afar. Costs some fps."),
                ),
            ],
        );
    }
    if ON_MACOS {
        return;
    }

    painter.section(&say!("What should yx draw with?"));
    let with = |graphics: Graphics, title: String, about: String| {
        card(
            Act::Graphics(graphics),
            settings.graphics == graphics,
            title,
            about,
        )
    };
    let now = match shown.picked.as_ref().map(|picked| picked.way) {
        Some(Way::Vulkan) => say!("Auto: Vulkan here"),
        Some(Way::OpenGl) => say!("Auto: OpenGL here"),
        None => say!("Auto"),
    };
    let auto = if settings.graphics == Graphics::Auto {
        now
    } else {
        say!("Auto")
    };
    painter.cards(
        3,
        &[
            with(
                Graphics::Auto,
                auto,
                say!(
                    "yx looks at your graphics card and its driver and takes what works best. If \
                     Vulkan does not start, it goes on with OpenGL."
                ),
            ),
            with(
                Graphics::Vulkan,
                "Vulkan".into(),
                say!(
                    "The fastest. For graphics cards from about 2015 on, with an NVIDIA driver from \
                     550 or Mesa from 24.0 on."
                ),
            ),
            with(
                Graphics::OpenGl,
                "OpenGL".into(),
                say!(
                    "For older graphics cards, and in case something looks wrong with Vulkan. Slower \
                     on most PCs."
                ),
            ),
        ],
    );

    if let Some(picked) = &shown.picked {
        let text = say!("Now: {}. {}", picked.about_the_way(), picked.why_this_way());
        painter.remark(&text);
    }

    let mut choices = vec![choice(
        Act::Sharpness(None),
        say!("Auto"),
        settings.sharpness.is_none(),
    )];
    choices.extend(SHARPNESS.map(|percent| {
        choice(
            Act::Sharpness(Some(percent)),
            format!("{percent} %"),
            settings.sharpness == Some(percent),
        )
    }));
    painter.choices(
        &say!("Sharpness"),
        &say!(
            "Below 100 % the game draws a smaller picture, and yx makes it larger and sharpens it. \
             That helps weak graphics cards and 4K screens the most. Auto does it only while your \
             graphics card cannot keep up."
        ),
        &choices,
    );
}

fn speed(painter: &mut Painter, shown: &Shown) {
    const RATES: [u32; 7] = [30, 60, 90, 120, 144, 165, 240];
    let settings = &shown.settings;
    painter.title(
        &say!("Speed"),
        &say!("How fast Roblox runs, and what holds it back."),
    );
    let mut rates = vec![
        choice(
            Act::Rate(Rate::Unlimited),
            say!("Unlimited"),
            settings.rate == Rate::Unlimited,
        ),
        choice(
            Act::Rate(Rate::Screen),
            say!("Like the screen"),
            settings.rate == Rate::Screen,
        ),
    ];
    rates.extend(RATES.map(|fps| {
        let rate = Rate::Most(fps);
        choice(Act::Rate(rate), fps.to_string(), settings.rate == rate)
    }));
    painter.choices(
        &say!("Frame rate"),
        &say!(
            "Unlimited reacts fastest. A limit makes the PC quieter and cooler, which can keep a \
             laptop faster in long games."
        ),
        &rates,
    );
    if !ON_MACOS {
        game_switches(painter, shown);
    }
    if !shown.tips.is_empty() {
        painter.section(&say!("Tips for this PC"));
        painter.tips(&shown.tips);
    }
    painter.section(&say!("This PC"));
    let mut facts = vec![];
    if let Some(hardware) = &shown.hardware {
        facts.push((say!("Graphics card"), hardware.about_the_card()));
        facts.push((say!("Processor"), hardware.about_the_processor()));
        facts.push((say!("Memory"), hardware.about_the_memory()));
        if !hardware.screens.is_empty() {
            facts.push((say!("Screen"), hardware.about_the_screens()));
        }
        if let Some(card) = &hardware.card {
            facts.push((say!("Driver"), card.driver.clone()));
        }
    } else {
        facts.push((say!("Reading your hardware"), String::new()));
    }
    let times = |speed: f64| format!("{speed:.2}");
    if let Some(speed) = shown.speed {
        facts.push((
            say!("Measured"),
            match speed.card {
                Some(card) => say!(
                    "graphics card {}, processor {} (1.00 is an RTX 5050 with a Ryzen 7 7800X3D)",
                    times(card),
                    times(speed.processor)
                ),
                None => say!(
                    "processor {} (1.00 is a Ryzen 7 7800X3D)",
                    times(speed.processor)
                ),
            },
        ));
    }
    painter.facts(&facts);
    let label = if shown.measures {
        say!("Measuring")
    } else {
        say!("Measure my PC")
    };
    let usable = !shown.measures && !shown.is_busy() && shown.view != View::Playing;
    painter.button(Spot::Do(Act::Measure), &label, usable);
}

fn game_switches(painter: &mut Painter, shown: &Shown) {
    let settings = &shown.settings;
    painter.switch(
        &say!("Show the frame rate in the game"),
        &say!("Fps, 1% low and how busy the graphics card is. Shift+F8 does it, too."),
        Spot::Do(Act::Counter(!settings.counter)),
        settings.counter,
    );
    let laptop = shown.hardware.as_ref().is_some_and(|pc| pc.laptop);
    if laptop {
        painter.switch(
            &say!("Save the battery"),
            &say!("60 fps while the laptop runs on battery, and full speed when it is plugged in."),
            Spot::Do(Act::SavesBattery(!settings.saves_battery)),
            settings.saves_battery,
        );
    }
    painter.switch(
        &say!("Use less memory"),
        &say!("Lower textures and a smaller picture to use less RAM. The game may look simpler."),
        Spot::Do(Act::LowMemory(!settings.low_memory)),
        settings.low_memory,
    );
}

fn online(painter: &mut Painter, shown: &Shown) {
    let settings = &shown.settings;
    painter.title(
        &say!("Online"),
        &say!("Servers, voice chat and links from the website."),
    );
    if !ON_MACOS {
        painter.section(&say!("Which servers?"));
        let servers = |near: bool, title: String, about: String| {
            card(
                Act::NearServers(near),
                settings.near_servers == near,
                title,
                about,
            )
        };
        painter.cards(
            2,
            &[
                servers(
                    true,
                    say!("Near me"),
                    say!(
                        "yx looks for a server in your region before the game connects, for a better \
                         ping. Friends, private servers and links to a certain server stay as they \
                         are."
                    ),
                ),
                servers(
                    false,
                    say!("Whatever Roblox picks"),
                    say!("yx does not look for another server. Roblox alone decides."),
                ),
            ],
        );
        let microphone = |answer: Microphone, label: String| {
            choice(
                Act::Microphone(answer),
                label,
                settings.microphone == answer,
            )
        };
        painter.choices(
            &say!("Microphone for voice chat"),
            &say!(
                "Voice chat works only if it is turned on in your Roblox account. Allow lets Roblox \
                 use your microphone during the game."
            ),
            &[
                microphone(Microphone::Yes, say!("Allow")),
                microphone(Microphone::No, say!("Never")),
            ],
        );
    }
    painter.switch(
        &say!("Open Play links from the website"),
        &say!("When you press Play on roblox.com, the game opens in yx."),
        Spot::Do(Act::Links(!settings.links)),
        settings.links,
    );
    painter.section(&say!("Roblox pages"));
    let pages = [
        (
            say!("Home"),
            Spot::Do(Act::Page("https://www.roblox.com/home")),
        ),
        (
            say!("Catalog"),
            Spot::Do(Act::Page("https://www.roblox.com/catalog")),
        ),
        (
            say!("Search"),
            Spot::Do(Act::Page("https://www.roblox.com/search?keyword=")),
        ),
        (
            say!("Sign in"),
            Spot::Do(Act::Page("https://www.roblox.com/login")),
        ),
        (
            say!("Profile"),
            Spot::Do(Act::Page("https://www.roblox.com/users/profile")),
        ),
        (
            say!("Friends"),
            Spot::Do(Act::Page("https://www.roblox.com/users/friends")),
        ),
        (
            say!("Inventory"),
            Spot::Do(Act::Page(
                "https://www.roblox.com/users/profile#!/inventory",
            )),
        ),
        (
            say!("Favorites"),
            Spot::Do(Act::Page("https://www.roblox.com/users/favorites#!/places")),
        ),
        (
            say!("Groups"),
            Spot::Do(Act::Page("https://www.roblox.com/communities")),
        ),
        (
            say!("Messages"),
            Spot::Do(Act::Page("https://www.roblox.com/my/messages")),
        ),
        (
            say!("Settings"),
            Spot::Do(Act::Page("https://www.roblox.com/my/account")),
        ),
    ];
    painter.buttons(&pages);
}

fn system_page(painter: &mut Painter, shown: &Shown) {
    let settings = &shown.settings;
    painter.title(
        &say!("System"),
        &say!("How yx starts, its language and its updates."),
    );
    painter.section(&say!("What should yx open?"));
    let start = |start: Start, title: String, about: String| {
        card(Act::Start(start), settings.start == start, title, about)
    };
    painter.cards(
        3,
        &[
            start(
                Start::Launcher,
                say!("The launcher"),
                say!("This window. It closes when Roblox opens."),
            ),
            start(
                Start::Roblox,
                say!("Roblox"),
                say!("Straight into Roblox. \"yx launcher\" brings this window back."),
            ),
            start(
                Start::Both,
                say!("Both"),
                say!("Roblox opens, and this window stays beside it."),
            ),
        ],
    );
    if !ON_MACOS {
        painter.section(&say!("Where do you want to play?"));
        let play_in = |vr: bool, title: String, about: String| {
            card(Act::Vr(vr), settings.vr == vr, title, about)
        };
        painter.cards(
            2,
            &[
                play_in(false, say!("In a window"), say!("On your screen, as usual.")),
                play_in(
                    true,
                    say!("In a VR headset"),
                    say!(
                        "On a big screen in front of you, and on your desktop. Needs SteamVR, Monado \
                         or WiVRn."
                    ),
                ),
            ],
        );
    }
    let mut languages = vec![choice(
        Act::Language(None),
        say!("Like the system"),
        settings.language.is_none(),
    )];
    languages.extend(
        Language::all()
            .filter(|one| one.can_be_written())
            .map(|one| {
                choice(
                    Act::Language(Some(one)),
                    one.name(),
                    settings.language == Some(one),
                )
            }),
    );
    painter.choices(
        &say!("Language"),
        &say!("The language of yx. Roblox itself follows your system and your account."),
        &languages,
    );
    painter.switch(
        &say!("Keep yx up to date"),
        &say!(
            "yx looks for its own new versions and takes them over. Roblox is always kept fresh."
        ),
        Spot::Do(Act::OwnUpdates(!settings.own_updates)),
        settings.own_updates,
    );
    painter.section(&say!("About"));
    painter.facts(&[
        ("yx".into(), env!("CARGO_PKG_VERSION").into()),
        (
            "Roblox".into(),
            shown.version.clone().unwrap_or(say!("not installed yet")),
        ),
        (say!("Made by"), say!("yx and no one else")),
        (say!("Independent"), say!("Not made or endorsed by Roblox.")),
    ]);
}
