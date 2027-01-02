# Changes

## 0.1.9 (2 January 2027)

**Added**

- **Make a private server** on a game's Servers page inside yx, without a browser.
- `YX_UNIFIED=on|off` (also `YX_SHARED_MEMORY`) overrides how yx reports unified memory to Roblox.

**Changed**

- The "Open in browser" button is gone from Roblox pages drawn by yx.
- yx caps the graphics-card memory it tells Roblox about, set automatically at launch: dedicated cards with 3 GB or more get half their memory (2 GB minimum, 4 GB maximum); **Use less memory** mode uses 2 GB.
- Intel integrated graphics on Mesa default to the OpenGL path in Auto mode; explicit Graphics settings still override it.
- Weak PCs get lower texture and quality defaults; CPU pinning is skipped on small and hybrid CPUs.
- Metal memory pools release empty blocks sooner under memory pressure.
- The launcher now writes `GraphicsQualityLevel` (1–21) together with `SavedQualityLevel` and clears `MaxQualityEnabled` when lowering, so the chosen level reaches rendering.
- Weak laptops and shared-memory graphics start Auto, Quality and Balanced at 50% render size instead of 65%; strong dedicated cards are unchanged.

**Measured**

- In-game memory counter of Roblox (*Flex Your FPS And Ping!*, place 18667984660, graphics quality 1, 1920×1080, yx 0.1.9): about 780–886 MB depending on the server. Same-server A/B: 779.5 MB at 100% render size vs 792.6 MB at 50%. Lowest textures 825 MB, unified memory 833 MB, 1 GB card cap 810 MB, OpenGL 916 MB. Roblox core memory about 545 MB (bytecode 119 MB, shadow map 96 MB). 300–400 MB was not reached on this PC; a Windows player in the same place showed 319 MB.

## 0.1.8 (1 January 2027)

**Fixed**

- A second Roblox launch is ignored when one is already running.
- Presence lookups for the friends page continue when one batch fails.

**Changed**

- Low memory mode also sets `MALLOC_MMAP_THRESHOLD_=65536` and `MALLOC_TRIM_THRESHOLD_=65536`.

## 0.1.7 (31 December 2026)

**Added**

- **Use less memory** in the Graphics tab. It uses lower textures, graphics level 1, a 50% render size, and `MALLOC_ARENA_MAX=2` for the game process.

**Measured**

- Off-screen real Roblox test (place 18687417158, 0.1.6 binary, `YX_METAL=1 YX_SCALE=100 YX_FPS=unlimited YX_LARGE_PAGES=off`): main process RSS about 1.86–1.91 GB after load. With aggressive low-memory env (`YX_SCALE=50 YX_FPS=30 YX_LARGE_PAGES=off MALLOC_ARENA_MAX=2 MALLOC_MMAP_THRESHOLD_=65536`): about 2.00–2.02 GB after load. 300–400 MB was not reached in this test.

## 0.1.6 (31 December 2026)

**Changed**

- Auto render scale starts at the window's full size and lowers only when the game is slow, so the Roblox home screen and menus are not drawn at a reduced scale at the start.
- Large memory pages are no longer turned on automatically for fast modes. They can still be turned on with `YX_LARGE_PAGES=on`.

## 0.1.5 (31 December 2026)

**Fixed**

- **Keyboard and mouse stopped working after joining a game.** 0.1.4 asked "May Roblox use your microphone?" as a sheet on the Roblox window when Roblox first wanted to listen. `windowWillBeginSheet:` made Roblox take its view out of focus (`unfocus`), and on a full-screen game the question window stayed hidden behind the game, so it could not be answered and input stayed off. yx no longer asks during the game: Roblox hears silence unless **Allow** is chosen under **Microphone for voice chat** in the launcher's Online tab (`Microphone = yes` in settings, or `YX_MICROPHONE=yes`). Verified with the real Roblox app joining place 18687417158: no `unfocus` line, `[Initializer]: All components initialized`, and a key press dismissed the game's "Press anything to continue" prompt.
- The launcher's microphone choice is now **Allow** or **Never**; an older `ask` setting reads as **Never**, while an earlier saved "yes" answer is kept.

## 0.1.4 (31 December 2026)

The biggest update so far, for every kind of PC.

**Made for your PC**

- **Auto mode, the new default.** yx draws a test picture and measures the processor once, which takes about a second, and picks Roblox's graphics level and the size of the picture for your PC: smooth first, then as pretty as it gets. It starts carefully, so that a heavy game still runs well. After every game it looks at what your graphics card and processor really needed, and learns. A lower level you choose in Roblox's own menu counts as a wish.
- **Quality, Balanced and Max FPS** go by the same measurement and no longer only by the size of the card's memory. "Roblox's menu" is a mode of its own now: yx changes nothing.
- **Vulkan or OpenGL: Auto chooses,** and next to every option it says what it is for. If Roblox does not start with Vulkan, yx goes on with OpenGL. On AMD and Intel cards whose games stay slow, it tries OpenGL once and compares. What was called Metal in the launcher is called Vulkan now, because that is what your PC draws with.
- **Sharpness.** For weak graphics cards and large screens: Roblox draws a smaller picture, and yx makes it large and sharpens it with a filter of its own. On Auto, the size follows your graphics card while you play, between 50 and 100 %.
- **Laptops.** yx takes the strong one of two graphics cards. On battery, it aims at 60 fps, and goes on at full speed as soon as the laptop is plugged in. When a laptop got so hot that it slowed down, Auto stays at the screen's rate the next time. Full power is only asked for when it helps.
- **Tips.** Under Speed, yx says what holds your PC back: an old driver, a screen in the wrong socket or below its best rate, heat, power saving, too little free memory, or which part is slow in your games. `yx check` and `yx report` print them, too.
- **A counter in the game.** Shift+F8 shows fps, 1 % low and how busy the graphics card is.
- `yx measure` tests your graphics card and processor again.

**New**

- **A new launcher with tabs:** Play, Graphics, Speed, Online and System, with more room, a graph of your last games, and an explanation at every option. The number keys 1 to 5 change the tab.
- **Roblox's pages open inside Roblox.** yx draws them itself: profiles, friends, followers, requests, the search for people, inventories, favorites, games, their servers and stores, and communities. You can add friends, follow, answer requests and join and leave communities there. Buying, messages, account settings and security checks stay in your browser.
- **Voice chat.** Roblox may listen after you have allowed it: yx asks once, and the answer can be changed under Online. Until then, Roblox hears silence. Works with PipeWire and ALSA. Tested with a test program, not yet in a real voice chat.
- **16 more languages.** yx speaks the language of your system, or the one you choose, and Roblox gets the language of your system.
- **Near servers before the game connects.** yx knows how far a server is before Roblox connects to it, so finding a near one takes half a second for each try, up to six. It used to take some seconds and was off at first; now it is on. It never moves you when you follow a friend, join a party, a private server or a certain server.
- **A real FreeBSD version.** yx is a FreeBSD program there now, with code of its own for the parts of the system, instead of a Linux program in FreeBSD's layer for those. To change over from yx 0.1.3, use the install line once more.

**Faster**

- **The graphics driver no longer works on the game's main thread.** That thread writes short notes, and another one plays them to the driver. In a test program with 10,000 draws in a picture, one draw takes 33 to 49 ns of the main thread instead of 76 to 262.
- **New shaders no longer stop the picture.** One that needs 680 ms to get ready used to stop everything that long; now the longest gap is 2.8 ms. What needs it appears when it is ready.
- **AMD and Intel cards keep their pictures compressed.** yx had kept every picture in a form these cards cannot compress. That cost them memory traffic, most of all with smoothed edges on AMD cards older than the RX 7000. Seen in the commands of AMD's driver, not yet on a real card.
- **Large memory pages only with 11 GB of memory or more.** They cost up to 90 MB, which hurts on small PCs.
- **A nearly full graphics card stays fast.** The pictures that Roblox draws on keep their place in the card's own memory, and new textures go into main memory instead. It used to be the other way round. Tested with a card that was made small on purpose.
- **OpenGL:** Mesa's driver may use a second thread.
- A fast mouse no longer costs Roblox so much: movements that come thousands of times a second are added up. With 8000 a second, the runtime needs a third less processor time for them.

**Fixed**

- **The desktop could close Roblox while it was loading.** Whoever moved a fast mouse in those seconds filled the line between the desktop and Roblox, and the desktop gave up on it. A thread of its own listens now.
- Max FPS chose far too much for weak PCs when "keep max distance" was on.
- A light line at the right and lower edge on desktops with a scale such as 125 %.
- The numbers in the log measure the graphics card from when it really starts.
- With a VR headset, a picture could be thrown away while the card still needed it.
- Two textures that came one after the other for the same place could end up in the wrong order on cards that copy several things at once.
- Finished shaders were made again at every start after two yx had saved theirs at the same time, or after one was damaged.
- When the graphics driver gives up, yx says so. The picture used to freeze without a word.
- Graphics chips inside the processor told Roblox that they had a memory of their own. They share the main memory, and Roblox now knows.

## 0.1.3 (31 December 2026)

**New**

- **VR, on a big screen.** Choose "Play in: VR" in the launcher, and the game stands in front of you on a screen 3.2 metres wide. The headset's controllers work like a gamepad, with vibration. It needs VR software that speaks OpenXR, such as SteamVR, Monado or WiVRn. Roblox's Mac app has no VR of its own, so you do not stand inside the world. So far tested with simulated headsets only.
- **ARM.** yx runs on 64-bit ARM Linux, with the version of Roblox made for Apple's own chips, so nothing has to be translated. It needs a processor of the kind Cortex-A55, Cortex-A76, Snapdragon X or Apple M1, or newer.
- **FreeBSD** 14 and 15, through FreeBSD's own support for Linux programs.
- **Macs.** There, yx is a launcher for Roblox's own app: the modes, the frame limit, your last game and Play links.
- **An install line for each of them,** see the [README](https://github.com/usbstarzz-ux/yx#install).
- **You choose what yx opens:** the launcher, Roblox, or both. With both, the launcher stays open beside Roblox. A right-click on yx in your menu always offers the launcher, and so does `yx launcher`.
- **Back to your last game** with one click. yx reads which one it was from Roblox's own log on your PC.
- **yx updates itself.** It takes the newest version from GitHub, checks it, and starts it the next time. Packages and builds of your own stay as they are; there yx only says that a new version is out.
- **The frame limit is 9999** instead of 1000, and a click on the limit goes through 60, 90, 120, 144, 165, 240 and 360.
- `yx report` prints what helps to find a problem, without names, addresses and links.

**Older systems**

- **Systems with glibc older than 2.38,** such as Debian 12, Ubuntu 22.04 and Rocky 9: Roblox crashed at the start there, although yx itself ran. It now starts.
- **Older graphics drivers.** Metal, the fast way, now needs Vulkan 1.3 instead of 1.4, so NVIDIA 550 and Mesa 24.0 are enough.
- **Older Linux kernels.** yx needed Linux 5.11 (from 2021). Now it does without everything that came after 5.0 (from 2019).

**Lighter**

- **Roblox's downloaded game files no longer fill your memory.** Roblox keeps them in the folder for temporary files, and yx had answered `/tmp`, which Arch, Fedora and many others hold in RAM. On the test PC that was half a gigabyte after two days, and it was gone after every restart. Now they lie on the disk, in `~/.local/share/yx/tmp`, as on a Mac.
- In Roblox's menus, yx draws twice as many pictures as your screen can show, and no more. Without that, the new frame limit would let the start page run at 3800 pictures a second and keep 1.8 processor cores busy; now it takes 0.3. In a game nothing is held back.
- With Max FPS, yx asks Linux for large memory pages. Starting Roblox takes 10 to 12 percent less processor time that way, and about 90 MB more memory.

**Fixed**

- "End process" in a system monitor did nothing, because Roblox ignores that signal. yx now asks it to quit, which takes less than half a second.
- With OpenGL on X11, the picture sometimes stayed black after the window was hidden.
- On an X11 desktop with a graphics driver that was made without X11, yx says so instead of crashing.
- When the disk is full, the launcher says so in plain words.
- The numbers yx writes after a game no longer count menus and the time its window was hidden.

## 0.1.2 (31 December 2026)

**New**

- **Quality, Balanced or Max FPS.** One click in the launcher. yx reads your graphics card, processor and memory and picks the settings for them. With Max FPS, a second bar asks whether you want to keep seeing far or scale the view down too. A second click on the same button goes back to your own settings.
- **X11 desktops.** yx no longer needs Wayland.
- **Roblox stays up to date by itself** while the launcher is open. If a new version does not start, yx goes back to the last one that did.
- **Near servers.** Set "Servers" to "Near", and yx asks for a closer server when Roblox picks one that is far away.
- **The installer helps itself.** It now also knows openSUSE, Rocky and AlmaLinux. When your system has no package for a library, yx fetches a ready-made one for itself, and where the ready-made yx does not start, the installer builds it from source.
- **Older systems.** yx needs glibc 2.28 (from 2018) instead of 2.35 (from 2022).
- A logo of its own for the menus of KDE, GNOME and the rest: the blocks.

**Fixed**

- Private servers: a click on them in a game's page left Roblox stuck or opened the browser. The list now opens inside Roblox, with Join and everything else that belongs to it.
- New users were held at 60 fps, although the launcher said "Unlimited".
- Emoji in names were empty boxes.
- yx crashed at the start on a system without keyboard layout files.
- On systems with few fonts, Debian for example, the launcher took a typewriter font and its text ran out of the window.

**Lighter**

- Less memory while Roblox runs: 547 MB instead of 586 MB on the sign-in page (the middle of 3 starts each, on a PC with an NVIDIA card). Drivers of graphics cards that are not in the PC are no longer loaded, and memory that is only needed while Roblox loads goes back to the system.

## 0.1.1 (30 December 2026)

- Roblox can be started again right after it was closed.

## 0.1.0 (30 December 2026)

- The first version.
