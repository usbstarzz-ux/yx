<p align="center">
  <img src="docs/cover.webp" width="100%" alt="yx: a heap of blocks made of small lamps comes apart, turns and closes again, next to a black and white ink drawing">
</p>

# yx

yx plays Roblox on Linux and FreeBSD, on PCs and on ARM computers, with its own launcher and its own runtime. It runs the official Mac version of Roblox, unchanged. On a real Mac it is a launcher for Roblox's own app. It is written from scratch in Rust, uses no other packages and has no code from Wine or from any other launcher, runtime or translator.

**Linux PC**

```sh
curl -fsSL https://raw.githubusercontent.com/usbstarzz-ux/yx/main/install.sh | sh
```

**ARM computer with Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/usbstarzz-ux/yx/main/install-arm.sh | sh
```

**Mac**

```sh
curl -fsSL https://raw.githubusercontent.com/usbstarzz-ux/yx/main/install-mac.sh | sh
```

**FreeBSD**

```sh
fetch -qo - https://raw.githubusercontent.com/usbstarzz-ux/yx/main/install-bsd.sh | sh
```

<p align="center">
  <img src="docs/launcher.webp" width="720" alt="The yx launcher going through its tabs: Play with the moving blocks and the button, Graphics with a card for every mode, Speed with the frame rate and tips for the PC, Online with servers and voice chat, and System">
  <br><sub>The launcher. The games in the pictures, their numbers and the tip are made up.</sub>
</p>

> [!WARNING]
> **yx is young.** Real games have so far been played with it on one PC, with an NVIDIA card and Wayland. Everything else has only been tried by machines:
> - **AMD and Intel cards:** never on a real one. AMD's driver was only watched while it prepared the pictures.
> - **ARM and FreeBSD:** Roblox starts and shows its sign-in page, on servers and virtual machines without a graphics card. Sound and gamepads on FreeBSD were tested with invented devices.
> - **Macs:** the launcher works, with a stand-in for Roblox.
> - **Laptops:** battery and heat were stand-ins too.
> - **Voice chat:** works with a test program, never tried in a real voice chat.
> - **VR:** works with simulated headsets.
>
> How many fps the modes bring in a game has not been measured either. If yx works for you, or doesn't, please [say so](https://github.com/usbstarzz-ux/yx/issues). `yx report` prints what helps, without names, addresses and links.

yx is not made or endorsed by Roblox.

**Contents:** [What's new](#whats-new-in-019) · [Install](#install) · [What yx opens](#what-yx-opens) · [Modes and graphics](#modes-and-graphics) · [Too slow?](#too-slow) · [Laptops](#laptops) · [Pages inside Roblox](#pages-inside-roblox) · [Voice chat](#voice-chat) · [VR](#vr) · [Languages](#languages) · [Speed](#speed) · [Servers and ping](#servers-and-ping) · [Graphics cards](#graphics-cards) · [Fair play](#fair-play) · [What does not work](#what-does-not-work) · [Commands](#commands) · [Update and remove](#update-and-remove)

## What's new in 0.1.9

- **Make private servers inside Roblox.** A game's Servers page in yx now has **Make a private server**; private servers no longer need a browser.
- **No more "Open in browser" button** on the Roblox pages yx draws.
- **A limit on graphics-card memory.** Roblox is now told a capped amount of graphics-card memory it may use: on cards with their own 3 GB or more, half of it (at least 2 GB, at most 4 GB); in **Use less memory** mode, 2 GB. This is set automatically with every launch.
- **Intel integrated graphics** on Mesa now take the OpenGL path by default in Auto mode; the Graphics setting still overrides it. Weak PCs get lower texture and quality defaults. CPU pinning is skipped on small and hybrid CPUs instead of risking E-cores only.
- **Metal memory pools give memory back sooner** when the graphics card is near its budget.
- **The launcher writes Roblox's effective graphics level too.** `GraphicsQualityLevel` (1–21) is now set together with `SavedQualityLevel`, and `MaxQualityEnabled` is cleared when lowering, so a lowered choice reaches rendering (for example level 1 in Fps mode).
- **Weak PCs and shared-memory graphics start with a smaller picture**: Auto, Quality and Balanced start at 50% render size instead of 65% on weak laptops and integrated graphics; strong dedicated cards keep the old behavior. Sharpness in the Graphics tab still overrides it.
- `YX_UNIFIED=on|off` (also `YX_SHARED_MEMORY`) overrides how yx reports unified memory to Roblox.
- **Measured in-game memory** (real Roblox through yx 0.1.9, the *Flex Your FPS And Ping!* place 18667984660, graphics quality 1, 1920×1080, Roblox's own in-game memory counter): about **780–886 MB** depending on the server. A same-server A/B gave 779.5 MB at 100% render size and 792.6 MB at 50%, so render size is not a memory lever there. Lowest textures (825 MB), unified-memory reporting (833 MB), a 1 GB card cap (810 MB) and the OpenGL path (916 MB) did not help either. Roblox's core memory alone was about **545 MB** (core script bytecode 119 MB, shadow map 96 MB, fonts 19 MB and more), so 300–400 MB was not reached on this PC with this Roblox build. A Windows player in the same place showed 319 MB on his own client.

## What's new in 0.1.8

- A second Roblox launch is ignored when one is already running.
- Presence lookups for the friends page continue when one batch fails.
- Low memory mode also sets `MALLOC_MMAP_THRESHOLD_=65536` and `MALLOC_TRIM_THRESHOLD_=65536`.

## What's new in 0.1.7

- **Use less memory** in the Graphics tab. It turns on lower textures, graphics level 1, a 50% render size and `MALLOC_ARENA_MAX=2` for the game process.
- Measured off-screen with real Roblox (place 18687417158): main process RSS was about 1.86–1.91 GB after load at default settings, and about 2.00–2.02 GB with aggressive low-memory env settings. 300–400 MB was not reached in that test.

## What's new in 0.1.6

- **The Roblox home screen stays sharp.** Auto render scale now starts at the window's full size and only goes down when the game is slow, so the home screen and menus are not drawn at a reduced scale at the start.
- **Less memory overhead on large systems.** Large memory pages are no longer turned on automatically. To turn them on, set `YX_LARGE_PAGES=on`.

## What's new in 0.1.5

**Keyboard and mouse work when you join a game.** In 0.1.4, yx asked "May Roblox use your microphone?" as a sheet on the game window when Roblox first wanted to listen. Roblox answered by taking its view out of focus, and the question could stay hidden behind the full-screen game, so clicks and keys did nothing. The question no longer opens during the game. To use voice chat, choose **Allow** under **Microphone for voice chat** in the launcher's Online tab; the default is **Never**, and Roblox hears silence. Verified with the real Roblox app: the game finished loading and a key press worked, with no unfocus line in the log.

## What's new in 0.1.4

The biggest update so far. It is made for every kind of PC, from an old laptop to a new gaming PC.

| New | What it does for you |
|---|---|
| **[Auto mode](#modes-and-graphics)** | yx measures your PC, picks the graphics for it and learns from every game you play. You don't have to know your specs. |
| **A new launcher with tabs** | Play, Graphics, Speed, Online and System. Every option says what it is for. |
| **[A faster Vulkan engine](#the-vulkan-engine)** | Drawing takes less than half the time on the game's main thread, and new shaders no longer stop the picture. |
| **[Sharpness](#sharpness)** | A weak graphics card draws a smaller picture, and yx makes it large and sharp again. |
| **[Tips and a counter](#too-slow)** | yx tells you what holds your PC back. Shift+F8 shows the frame rate in the game. |
| **[Laptops](#laptops)** | The strong graphics card of two, 60 fps on battery, full speed when plugged in. |
| **[Near servers, sooner](#servers-and-ping)** | yx picks a near server before the game connects. When you join a friend, it stays out of the way. |
| **[Pages inside Roblox](#pages-inside-roblox)** | Profiles, friends, search, inventories, games, servers and communities open in Roblox instead of the browser. |
| **[Voice chat](#voice-chat)** | Your microphone works if you allow it under Online. |
| **[16 more languages](#languages)** | yx speaks the language of your system. |
| **[Real FreeBSD support](#freebsd)** | yx is a FreeBSD program now and no longer needs the layer for Linux programs. |
| **AMD and Intel cards** | Pictures stay compressed in the card's memory, which is less work for it. |

It also fixes a crash: when the mouse moved fast while Roblox was loading, the desktop could close the game.

If your fps went down with 0.1.3, take 0.1.4: large memory pages are now only used on PCs with enough memory, and Max FPS no longer asks too much of weak ones. Everything else is in [CHANGELOG.md](CHANGELOG.md).

## Install

On Linux and FreeBSD you need a 64-bit computer, a Wayland or X11 desktop and a [graphics card with a recent driver](#graphics-cards). Roblox itself (166 MB) comes from Roblox's own servers when you press "Install and play".

### Linux PCs: Arch, Debian, Ubuntu, Fedora, openSUSE and Void

One line for all of them, and for the systems based on them, such as CachyOS, Manjaro, Mint, Pop!_OS, Nobara and Rocky:

```sh
curl -fsSL https://raw.githubusercontent.com/usbstarzz-ux/yx/main/install.sh | sh
```

It downloads yx (4 MB), checks it, puts it into `~/.local/bin` and into your menu. If something is missing, it goes on in this order:

1. **Your system's packages:** `pacman`, `apt`, `dnf`, `zypper` or `xbps`. Only this step asks for your password.
2. **Ready-made libraries** (3 MB) from yx's own release, for what your system has no package for. They go into `~/.local/share/yx/lib`, and only yx uses them.
3. **From source:** if the ready-made yx does not start on your system, the installer builds it. It gets Rust for that if you have none, and removes it again.

Start it without `sudo`. Two switches, put in front of `sh`: `YX_PACKAGES=no` leaves your system's packages alone and goes straight to step 2, and `YX_SOURCE=yes` builds yx from source in any case. Systems with musl instead of glibc cannot run it.

On Debian 12, also look at the [graphics driver](#graphics-cards): its own is too old. Ubuntu 22.04 and older have no ffmpeg that is new enough for videos inside Roblox. The rest works there.

### ARM computers with Linux

```sh
curl -fsSL https://raw.githubusercontent.com/usbstarzz-ux/yx/main/install-arm.sh | sh
```

The line first checks whether your computer can run Roblox, then does the same as the one above, on the same systems. You get the version of Roblox that was made for Apple's own chips, so nothing has to be translated.

- **Processor:** Cortex-A55, Cortex-A76, Neoverse N1, Snapdragon 8cx and X, Ampere Altra, Apple M1, and newer ones. A Raspberry Pi 4 is too old for Roblox.
- **Graphics:** the [driver](#graphics-cards) decides here too. A Raspberry Pi 5 has the right processor, but its graphics driver lacks what Roblox needs.

### Macs

```sh
curl -fsSL https://raw.githubusercontent.com/usbstarzz-ux/yx/main/install-mac.sh | sh
```

For macOS 11 or newer, on Intel and Apple's own chips. It puts yx into your Applications. There, yx is only a launcher: it gets Roblox's own app from Roblox and keeps it up to date, with the modes, the frame limit, Play links and your last game. macOS runs the game itself, so it is as fast as without yx, apart from the settings. If you have Roblox already, that one stays as it is, because yx keeps its own copy.

### FreeBSD

```sh
fetch -qo - https://raw.githubusercontent.com/usbstarzz-ux/yx/main/install-bsd.sh | sh
```

For FreeBSD 14.5, 15 and newer on a 64-bit PC. yx is a FreeBSD program there, with code of its own for threads, timers, sound, controllers and the rest of the system. FreeBSD's support for Linux programs, which yx 0.1.3 needed, can stay off. The line installs the packages yx needs, asks for a password for that, and tells you if the driver of your graphics card is missing. On a bare system the packages are a download of about 600 MB. Windows programs only run on Linux.

- **Graphics card and gamepads:** your user has to be in the group `video`: `pw groupmod video -m NAME` as root. The installer adds a small rule that opens gamepads, and nothing else, to that group.
- **You have yx 0.1.3 there?** Use the line once more. It takes yx's Linux libraries away and names the command that turns the layer for Linux programs off.

### NixOS

Try it without installing:

```sh
nix --extra-experimental-features 'nix-command flakes' run github:usbstarzz-ux/yx
```

Keep it, and add it to your menu:

```sh
nix --extra-experimental-features 'nix-command flakes' profile install github:usbstarzz-ux/yx
yx setup
```

Or put it into the flake of your system:

```nix
inputs.yx.url = "github:usbstarzz-ux/yx";
```

and into one of its modules, with `inputs` passed to it:

```nix
environment.systemPackages = [ inputs.yx.packages.${pkgs.system}.default ];
```

### Gentoo

The line above works here too. To build yx yourself:

```sh
sudo emerge --ask --noreplace dev-vcs/git dev-lang/rust-bin net-misc/curl dev-libs/wayland \
    x11-libs/libxkbcommon media-libs/freetype media-libs/fontconfig media-libs/vulkan-loader \
    media-libs/libjpeg-turbo media-libs/libwebp media-video/pipewire media-libs/alsa-lib \
    media-libs/libglvnd media-video/ffmpeg media-fonts/liberation-fonts x11-libs/libX11 \
    x11-libs/libXi x11-libs/libXrandr x11-libs/libXcursor x11-libs/libXext
git clone https://github.com/usbstarzz-ux/yx
cd yx
cargo build --release
install -Dm755 target/release/yx ~/.local/bin/yx
~/.local/bin/yx setup
```

### From source

On any other Linux, build it like on Gentoo, from `git clone` on. It needs Rust and a C linker. `yx check` then says which libraries are missing.

### Tested before every release

GitHub's machines try each installer on Arch, Artix, CachyOS, Manjaro, Debian 12 and 13, Ubuntu 20.04 to 26.04, Mint 22, Fedora, Rocky 9, openSUSE Tumbleweed, Void and Nix, and on ARM on Debian 13, Ubuntu 26.04, Fedora and Nix; once more without any packages and once from source. On all but Nix, the launcher then has to open and react to the mouse. On Ubuntu 22.04, on an ARM computer, and on FreeBSD 14.5 and 15.2, Roblox itself has to reach its sign-in page. On two Macs, one with Intel and one with Apple's own chip, the launcher has to start and end a stand-in for Roblox. None of these machines has a graphics card for games.

## What yx opens

"What should yx open?" under **System** decides what happens when you click yx in your menu:

- **The launcher:** it closes when you press Play.
- **Roblox:** Roblox at once. If there is an update, you see the launcher until it is done.
- **Both:** Roblox and the launcher, which then stays open.

A right-click on yx in the menu always offers the launcher, and so does `yx launcher`. If you played before, the launcher has a button that takes you back to your last game.

## Modes and graphics

Choose a mode under **Graphics**. The launcher shows what it picked for your PC, and why.

<p align="center">
  <img src="docs/tab-graphics.webp" width="720" alt="The Graphics tab: the modes Auto, Quality, Balanced, Max FPS and Roblox's menu, and below them Auto, Vulkan and OpenGL, each with a line that says what it is for">
</p>

| Mode | What it is for | Aims at | Roblox's graphics level |
|---|---|---|---|
| **Auto** | The best choice for most: smooth first, then as pretty as it gets | your screen's rate, 60 to 120 fps | 1 to 10 |
| **Quality** | Slow and beautiful games, strong graphics cards | 60 fps | 3 to 10 |
| **Balanced** | Good looks with power to spare, quieter and cooler | your screen's rate, 60 to 90 fps | 1 to 7 |
| **Max FPS** | Shooters, screens with a high rate, weak PCs. As few effects as possible | your screen's rate, 90 to 360 fps | 1, or up to 10 to see far |
| **Roblox's menu** | You want to set everything in Roblox yourself. yx changes nothing | | yours |

The goal is not a limit: your fps can go higher. Max FPS asks one more question:

- **As far as your PC can:** you see opponents from afar, and only the effects go.
- **Only what is near:** the most fps.

**How Auto knows your PC:** the first time, yx draws a test picture and does a sum, which takes about a second. From that it guesses. It starts carefully, so that a heavy game still runs well. After every game it looks at how long your graphics card and your processor really needed for a picture, and the next start is better. It also takes care of little memory, high resolutions and slow screens. If you once choose a lower level in Roblox's own menu, Auto does not go above it again until you choose Auto anew.

### Vulkan or OpenGL

| Draws with | What it is for |
|---|---|
| **Auto** | yx looks at your card and its driver and takes what works best. If Vulkan does not start, it goes on with OpenGL. If your games stay slow on an AMD or Intel card although nothing is left to lower, it tries OpenGL once and keeps what was clearly faster. |
| **Vulkan** | The fastest. For cards from about 2015 on, with an NVIDIA driver from 550 or Mesa from 24.0 on. |
| **OpenGL** | Older cards, and in case something looks wrong with Vulkan. Slower on most PCs. |

Roblox's Mac app draws with Apple's Metal. yx has its own engine, written in Rust, that turns this into Vulkan.

### Sharpness

At 75 %, Roblox draws a picture that is 75 % as wide and as high as your window, a bit more than half the work for the graphics card. yx then makes it as large as the window and sharpens it, with a filter of its own. Names and menus get a little softer, too.

On **Auto**, yx starts at the best value for your PC and moves between 50 and 100 % while you play, only as far as your card needs it. With a strong card nothing changes. This is made for Vulkan. With OpenGL, the picture keeps the size it started with, and that needs Wayland.

### What yx changes in Roblox

Two things that Roblox has made for it: the graphics settings you also find in Roblox's menu, and a file with [fast flags](https://devforum.roblox.com/t/allowlist-for-local-client-configuration-via-fast-flags/3966569), only from the list Roblox allows. That file, `ClientSettings/ClientAppSettings.json`, lies in the app's folder, next to the program. yx never overwrites one you made yourself, and removes its own when a mode does not need it.

| | When |
|---|---|
| Sharp or small textures | as your memory and your card allow |
| Smooth edges off | Max FPS, and graphics level 5 and below |
| No grass, simple shapes, light that is not updated | only Max FPS |

Roblox does not explain its flags. What they do, and that the view stays far, comes from what others found out. That Roblox reads them is checked here, how a game looks and runs with them is not yet.

## Too slow?

1. **Choose Auto** under Graphics, and play for a few minutes. The next start is better.
2. **Look at the tips** under Speed. yx looks for what holds a PC back: an old or slow driver, a screen that is plugged into the wrong place or runs below its best rate, a PC that gets too hot, a PC set to save power, too little free memory, or whether your graphics card or your processor is the slow part in your games.
3. **Press Shift+F8** in the game. A small counter shows the fps, the 1 % low (how bad the slow moments are) and how busy the graphics card is. Near 100 %, a lower sharpness or graphics level helps. Far below, it is the processor, and closing other programs helps more.
4. **Ask for help:** type `yx report` into a terminal and put what it prints into an [issue](https://github.com/usbstarzz-ux/yx/issues). It contains your hardware, your settings, what yx picked, the tips and the end of the log, but no names, addresses or links.

`yx measure` tests your graphics card and processor again and says how fast they are, next to the PC yx is made on.

<p align="center">
  <img src="docs/tab-speed.webp" width="720" alt="The Speed tab: the frame rate, the switch for the counter, tips for this PC, and what the PC is made of">
</p>

## Laptops

- With two graphics cards, yx takes the strong one, with Vulkan and with OpenGL.
- On battery, 60 fps are enough for yx, and it aims lower with the graphics. Plug it in, and the same game goes on at full speed. You can turn that off under Speed.
- Plugged in, yx asks your desktop for full power: with Max FPS at once, with Auto only when the game would be too slow without it. It gives it back when you stop.
- When a laptop gets so hot that it slows itself down, Auto stays at your screen's rate the next time. That is cooler and steadier.
- A frame limit keeps a laptop cooler. In long games, that can be faster in the end.

## Pages inside Roblox

Roblox opens many of its own pages as a website. yx has no browser in it, so it draws the important ones itself, light and in black and white:

| Page | What you can do there |
|---|---|
| Sign in | type your Roblox name and password; yx signs in through Roblox's own service and keeps the session for Roblox |
| Home (Play) | browse the top playing, trending, up-and-coming, friends and revisited games |
| Catalog | search items, filter by category, open an item, bundle or free item and see its details |
| Search | find games, people and catalog items together |
| Profile | see who it is and what they play, follow, add or remove a friend, join their game |
| Friends, followers, following, requests | accept and decline requests |
| Inventory, favorites | look around |
| Game | join, see passes, badges, creator and numbers |
| Servers | private servers, servers with your friends and public ones, with players and ping, each with Join |
| Store of a game | see its passes |
| Communities | see games, roles and members, join and leave |

Pages share the login the app has stored. **Buying, messages, trades, account settings and security checks open in your browser**, and so does every other page. If Roblox asks for a security check while signing in or on one of these pages, yx says so and doesn't try to get around it. Every page also has a button for your browser, and the top bar links Home, Catalog, Search and Sign in or Profile.

What only your login can show, such as your friends and requests, has been tested with a stand-in for Roblox's website, not with a real account. A full sign-in, catalog browsing and search have not been tried with a real account.

## Voice chat

Voice chat has to be turned on in your Roblox account first. Choose **Allow** under **Microphone for voice chat** in the launcher's Online tab if you want Roblox to listen; until then, Roblox hears only silence. yx does not ask during a game, because a question on the game window made Roblox take its view out of focus and stop taking clicks and keys.

Sound comes from PipeWire, or from ALSA if you have no PipeWire. A test program heard every tone it should. Nobody has talked in a real voice chat with it yet, so [tell us](https://github.com/usbstarzz-ux/yx/issues) how it went.

## VR

"In a VR headset" under System shows Roblox in your headset: on a screen 3.2 metres wide, 2.5 metres in front of you, in a dark room. The headset's controllers work like a gamepad, with vibration. Press both sticks down for a second to bring the screen in front of you again.

It needs VR software that speaks OpenXR, such as SteamVR, Monado or WiVRn. If there is none, or the headset goes away, Roblox goes on in its window and yx tells you why.

**This is a screen, not a world you stand in.** Roblox's Mac app has no VR of its own, so there is no picture for each eye and your hands are not in the game. yx cannot add that without changing Roblox, and it doesn't do that. It has been tested with simulated headsets, never with a real one, and it is not there on Macs.

## Languages

yx speaks the language of your system. You can choose another one under System: English, Deutsch, Español, Français, Bahasa Indonesia, Italiano, Nederlands, Polski, Português (Brasil), Русский, Türkçe, Українська, Tiếng Việt, 日本語, 한국어, 简体中文 and 繁體中文. That goes for the launcher, yx's questions and its pages. Roblox itself gets the language of your system, too, and your account decides about the rest. Chinese, Japanese and Korean need a font for them, which your system may not have.

No native speaker has checked the translations yet. Something sounds wrong? The texts are simple files in `src/words`, and [docs/source.md](docs/source.md#a-new-language) says how to change them or add a language.

## Speed

Measured on one PC: Ryzen 7 7800X3D, RTX 5050, 16 GB of RAM, 1920×1080 at 200 Hz. Yours will differ.

**Start** (yx 0.1.3, the middle of 9 starts for the launcher and 15 for Roblox, which was already installed)

| | After |
|---|---|
| The launcher's window | 0.01 s |
| Roblox's window | 0.6 s |
| Roblox's sign-in page | 0.8 s |

**While it runs**, without a frame limit

| | Processor | RAM | Graphics card | Fps |
|---|---|---|---|---|
| Launcher 0.1.4, while its picture moves, 60 Hz | 6 % of a core | 24 MB | not used | |
| Roblox, sign-in page | 0.3 cores | 0.7 GB | 0.2 ms per picture | 400 |
| Roblox, in games | 1.0 to 2.6 cores | 1.1 to 2.2 GB | 0.3 to 1.0 ms per picture | 440 to 980 |

The last line is from 23 minutes in real games with yx 0.1.2; its numbers are averages of three to five minutes each. In a game, Roblox draws as many pictures as the PC can, so the processor works hard. In its menus, yx stops at twice your screen's rate. "Like the screen" under Speed stops at your screen's own rate everywhere, or choose a fixed number.

### The Vulkan engine

Until 0.1.3, the graphics driver worked on the game's main thread, which is the busiest one in Roblox. Now that thread only takes short notes, and another one hands them to the driver. A test program that draws 10,000 things in every picture shows the difference:

| Time for one draw | 0.1.3 | 0.1.4 |
|---|---|---|
| On the game's main thread, few changes of shaders | 76 ns | **33 ns** |
| The same, a change every 4 draws | 120 ns | **37 ns** |
| The same, a change with every draw | 262 ns | **49 ns** |
| All threads together | 76 / 120 / 263 ns | 51 / 96 / 236 ns |

| A new shader that takes 680 ms to get ready | 0.1.3 | 0.1.4 |
|---|---|---|
| The game stands still for | 681 ms | **2.8 ms** at most |

What needs the new shader appears when it is ready. These are numbers of a test program. How much a real game gains depends on the game, and has not been measured.

**Compared with others**, on the same PC with the same Roblox (0.751), from the start command to the sign-in page, both at 60 fps there. Times are the middle of 16 starts with yx and 7 with Quadra:

| | yx 0.1.0 | Quadra (December 2026) |
|---|---|---|
| Sign-in page is there after | 0.8 s | 9.6 s |
| RAM there, all processes together | 0.6 GB | 1.3 GB |
| Processor there | 5 % of a core | 6 to 7 % of a core |

yx 0.1.3 starts just as fast. Fps in games have not been compared yet, and neither has Sober. Both will be added here when they are measured.

After each game, yx writes its own numbers to the end of `~/.local/share/yx/logs/roblox.log`: pictures a second, how even they came, and whether the graphics card or the processor was the slow part. The launcher shows the average of your last session.

## Servers and ping

Roblox alone decides which server you get. It measures how far you are from its locations, but friends in a game and full servers count for more, and it has no setting for a region. **No launcher can promise you a server in your region.** What yx does:

- Roblox's own distance measurement gets correct times, so it knows what is near you.
- **"Near me"** in the launcher, under Online: yx knows how far a server is before the game connects to it. If Roblox picks one that is 60 ms or more away and clearly farther than the nearest location, yx asks for another public server of the same game, about half a second for each, up to six, and stays on the nearest it saw. It remembers near servers for a few hours, so the next time is quicker.
- **Friends come first.** yx never moves you when you follow a friend, join a party, a private server or a certain server, or when friends are already there.
- The game's packets are marked as urgent. Wi-Fi cards and routers that look at the mark let them pass first.
- If your server is much farther away than the nearest location, yx shows a notification. Leaving and joining again, or picking another server on the game's page, can then help.
- When the graphics card is the limit, yx keeps the game from working ahead, so your mouse shows up sooner: in Roblox under heavy load, 49 ms became 25 ms at 40 fps.

## Graphics cards

| Card | Driver | State |
|---|---|---|
| NVIDIA GTX 16 and RTX | 550 or newer | yx is made and tested on an RTX 5050 with driver 595 |
| NVIDIA GTX 900 and 10 | 550 or newer | tested only by treating the RTX 5050 like one |
| AMD | Mesa 24.0 or newer | **never run on a real card.** AMD's driver accepts everything yx sends it for 17 generations of cards. Since 0.1.4, it keeps pictures with smooth edges compressed on cards older than the RX 7000 |
| Intel, ARM and others | Vulkan 1.3 | not tried |
| Older ones | OpenGL 4.1 | slower. On AMD and Intel, a second thread now helps the driver |

`yx check` says whether your computer has everything. If the driver is too old or lacks something, yx uses OpenGL, which is slower, and the launcher says why.

**Debian 12** has older drivers than that. For AMD, take Mesa from [backports](https://backports.debian.org/Instructions/). For NVIDIA, take the driver from [NVIDIA's own repository](https://docs.nvidia.com/datacenter/tesla/driver-installation-guide/debian.html). Debian 13's drivers are new enough.

## Fair play

- **Roblox's program stays as it is.** yx changes none of its files and nothing in its memory, and its checks get honest answers. There is no Apple hardware here and no serial number is made up. It does name a macOS version, because programs choose their functions by it. The only file yx adds is the one with fast flags for the [modes](#what-yx-changes-in-roblox).
- **Roblox may still refuse it one day**, or an update may break it. Then nothing is done to get around that. For the first try, a second account is the calmer choice.
- Asked about the unmodified Mac app on Linux, a Roblox employee [wrote in December 2026](https://devforum.roblox.com/t/5027773/35) that compatibility layers do not break the terms as long as they don't change the app, don't pass on its files and don't enable forbidden behaviour. yx keeps to that.
- **Your login stays on your PC**, in `~/.local/share/yx`. It is not encrypted there, so treat that folder like a password. yx uses it only at Roblox itself, for the [pages](#pages-inside-roblox) you open and what you click there, as the website does.
- **Your microphone** is only opened when Roblox asks for it and you have allowed it.

## What does not work

- There is no built-in browser. The pages yx does not [draw itself](#pages-inside-roblox) open in yours, and Join there goes on in the Roblox that is already open.
- Cameras, contacts and photos are reported as not there.
- X11: writing Chinese, Japanese or Korean with an input method, and the mouse of a drawing tablet or a virtual machine while it turns the camera.
- 32-bit systems, and systems with musl.

## Commands

| Command | What it does |
|---|---|
| `yx` | opens [what you chose](#what-yx-opens) |
| `yx launcher` | opens the launcher |
| `yx play [link]` | starts Roblox, after an update if there is one |
| `yx update` | only updates yx and Roblox |
| `yx setup` | puts yx into your menu |
| `yx measure` | tests how fast your graphics card and processor are |
| `yx check` | says what your computer lacks (`yx check all`: for Wayland and X11) |
| `yx report` | prints what helps to find a problem, without names, addresses and links |
| `yx program.app` or `program.exe` | runs another Mac or 64-bit Windows program. Many don't work yet |

The last one is not there on Macs, and Windows programs need a PC with Linux. On a Mac, the command is `/Applications/yx.app/Contents/MacOS/yx`.

## Update and remove

**yx updates itself:** when it opens, it looks for a new version on GitHub, checks it and uses it from the next start on. A yx from Nix or one you built stays as it is; there, the launcher only says that a new version is out. For Nix, that is `nix profile upgrade yx`.

**Roblox updates itself** too, while the launcher is open. If a new version does not start, yx goes back to the last one that did and waits for a newer yx.

To remove yx, turn off "Open Play links from the website" under Online in the launcher first. Then, on Linux and FreeBSD:

```sh
rm ~/.local/bin/yx ~/.local/share/applications/yx.desktop ~/.local/share/icons/hicolor/*/apps/yx.*
rm -r ~/.local/share/yx ~/.config/yx
```

On a Mac:

```sh
rm -r /Applications/yx.app ~/Library/Application\ Support/yx
```

The last line of each also deletes yx's Roblox, and on Linux and FreeBSD its settings and your login.

## Working on it

[docs/source.md](docs/source.md) says what each file does, [docs/mac.md](docs/mac.md) how the Mac side fits together and how to test it, and [docs/mac-net.md](docs/mac-net.md) where logins are kept.

## License

[MIT](LICENSE): you may use, change and share yx, as long as the license text stays with it. Roblox is not part of yx and has its own terms. The ready-made libraries keep their own licenses, which come with them in `licenses`.

The drawing in the cover is not ours and not under this license. It is from a wallpaper with the mark of wallpaperswide.com, and we don't know the artist. If it is yours, please open an issue: we name you or take it down.
