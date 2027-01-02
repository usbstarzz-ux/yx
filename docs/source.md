# What each file does

The code has no comments. This is what is worth knowing before changing a file; `docs/mac.md` has the rules, the tests and the settings for trying things.

## Start, and what every part uses

| File | What |
|---|---|
| `main.rs` | The command line: Mac and Windows programs, `--check`, and the launcher for everything else. On a Mac there is only the launcher. |
| `programs.rs` | Decides whether a file is a Mac or a Windows program and starts the right side. |
| `files.rs` | The folders of yx: data, settings, the home that programs see, the one for sockets while it runs, and the one for temporary files. Mac programs get a private one on the disk (`own_temporary`), because Roblox keeps hundreds of megabytes there, and `/tmp` often lies in RAM. A `TMPDIR` the user has set stays. Files only the user may read are written here, too. |
| `library.rs` | Opens system libraries, first the system's own, then those the installer put into `~/.local/share/yx/lib`. |
| `gl.rs` | The system's OpenGL through EGL, for the Mac and the Windows side. |
| `gl_list.rs` | OpenGL functions, generated from the system headers: name (arguments) result |
| `json.rs` | A small JSON reader for the answers of servers that yx itself asks for, and for the note that says which VR software is in use. Programs get `mac/net/json.rs`. |
| `order.rs` | The memory orders for atomics. Mac programs for Intel expect that processor's strict order of writes. On ARM, "relaxed" is therefore the strictest one everywhere, so nothing depends on somebody remembering it. |
| `sys/mod.rs` | The system calls that every part shares, declared by hand: what Linux and FreeBSD have in common, bells (eventfd), timers and waiting on an address. It takes the rest from one of the next two. |
| `sys/linux/`, `sys/freebsd/` | The same names in both: numbers, layouts and functions that differ, such as epoll and kqueue behind one `Queue`, locks between threads, the stack of a thread, large pages and processor cores. Also the versions for Linux kernels that lack a call. Code outside of `sys` and `mac/host` should never ask which system it is. |
| `sys/facts.rs`, `sys/linux/facts.rs`, `sys/freebsd/facts.rs` | What the system knows about programs, threads, memory and the processor, in one form for both: from `/proc` on Linux, from sysctl on FreeBSD. |
| `sys/stand_in.rs` | Functions that Rust's standard library or Linux's C library has under another name than FreeBSD's. Only in the FreeBSD build. |
| `sys/mail.rs` | Messages with files attached to them, and who is at the other end of a socket. Wayland, ports and D-Bus use it. |
| `util.rs` | Strings, raw memory access and the table macro for Windows functions. |
| `net/curl.rs` | HTTP through the system's libcurl, loaded when first needed. One thread moves everything: it sleeps in curl_multi_poll while nothing happens and ends after two quiet minutes. Certificates are always checked. |
| `net/game.rs` | Name and link of a Roblox game, from Roblox's public address for it. |
| `graphics/draw.rs` | Drawing without the graphics card: areas, pictures and text on 32-bit pixels. Used for dialogs, cursors and small images. |
| `graphics/pen.rs` | A pen that thinks in points, for the launcher and the pages yx draws itself. Text is planned for Liberation Sans; wider fonts are made smaller, so it fits with any. |
| `words/mod.rs`, `words/*.txt` | The texts that people read, in every language, see [A new language](#a-new-language). `say!("… {}", value)` takes a text by its English words and puts the values in. The choice comes from the settings (`YX_LANGUAGE` for a program that runs), otherwise from the system. A language whose letters no installed font has is not chosen by itself: yx draws its text without shaping, one letter after another, so Arabic, Hindi or Thai would come out wrong and are not there. Chinese and Japanese lines may break between any two letters. |
| `heat.rs` | Whether the processor or the graphics card is being slowed down because of heat, from the kernel's counters and temperatures and from NVIDIA's own library. The log gets the share of time, and `picked.rs` and `tips.rs` make something of it. |
| `power.rs` | Whether the PC has a battery and whether it runs down, from `/sys/class/power_supply` or from FreeBSD's kernel (`power/freebsd.rs`). `YX_SUPPLIES` names another folder for tests. |
| `graphics/codec.rs` | Picture files. PNG is read and written here; JPEG and WebP go through the system's libraries when they are installed. |
| `graphics/font/mod.rs` | Letters: FreeType on Linux, CoreText on a Mac. |
| `graphics/font/freetype.rs` | Letters through the system's FreeType, with fontconfig to find the files. Loaded when text is first drawn. After the desktop's own choice come well-known families, because some systems answer "sans-serif" with a typewriter font. |
| `apple/objc.rs`, `apple/font.rs`, `apple/picture.rs` | Only for the launcher on a Mac: sending messages to Apple's own classes, text through CoreText, and pictures for a window. |

## Windows programs

| File | What |
|---|---|
| `windows/audio.rs` | Sound output: the part of WASAPI that games use, played through ALSA. YX_AUDIO picks another ALSA device, or "file:/path" writes the raw sound to a file. |
| `windows/crt.rs` | The C runtime (ucrtbase): stdio, strings, maths, start and exit. |
| `windows/d3d.rs` | DirectX 11 and DXGI on top of the OpenGL 4.6 driver. |
| `windows/d3d_list.rs` | Method names of each interface, in order (from the public headers) |
| `windows/dxbc.rs` | DirectX shader programs (DXBC, shader model 4 and 5) -> GLSL. Registers hold raw bits (uvec4); every instruction reads them as the type it needs. |
| `windows/files.rs` | Files and folders. C: is a private folder, Z: is the whole Linux disk. |
| `windows/gui.rs` | user32 and gdi32: windows, messages, input and simple drawing. |
| `windows/kernel.rs` | kernel32 and ntdll: memory, time, threads, waiting, modules, environment. |
| `windows/objects.rs` | Handles and everything a program can wait for. |
| `windows/pe.rs` | Loads PE32+ files (.exe, .dll) into memory and connects their imports. |
| `windows/seh.rs` | Windows exceptions: finding handlers, unwinding the stack, and turning Linux crash signals into them. |
| `windows/thread.rs` | Windows thread data (TEB), thread-local storage and thread start/end. |
| `windows/wayland.rs` | A small Wayland client written directly on the socket: windows, pictures, mouse and keyboard. |
| `windows/wgl.rs` | opengl32 and the WGL extensions. Windows calls go to the Linux graphics driver (EGL); each window gets an off-screen picture that is copied to the screen on SwapBuffers. |

## Launcher

| File | What |
|---|---|
| `launcher/mod.rs` | The launcher's commands. It keeps the official, unchanged Roblox app up to date and starts it. `yx` opens its window; `yx play`, or a Play link from the website, goes straight to the app and shows the window only when there is a wait. |
| `launcher/art.rs` | Black and white, the name as a drawing, and the logo: the blocks as an SVG and as pictures for the menus. |
| `launcher/board.rs` | What the launcher is doing at the moment, shared between its window and the work behind it: looking for an update, downloading, starting, restarting after an update of its own, and what the button does. |
| `launcher/picked.rs` | Puts it all together: takes the settings and the `Facts` (hardware, measured speed, history of games, what was chosen by hand in Roblox) and answers with `Picked`: Vulkan or OpenGL, level, size of the picture and goal, each with the reason in words. Everything the window, the report and the start of Roblox say about the choice comes from here, so they cannot disagree. It also decides whether OpenGL is worth a try: after three slow games in a row with nothing left to lower, only with Mesa's drivers, at most twice, and it stays only if it was 15 % faster in the same game. |
| `launcher/auto.rs` | The choice itself, as plain arithmetic without looking at the system, so that a table of typical PCs can test it. See [How Auto chooses](#how-auto-chooses). |
| `launcher/measure.rs` | How fast this PC is, against the one yx is made on (1.0). The card's part runs `yx measure` as a program of its own, because a broken driver must not take the launcher with it; the processor's part is a sum with jumps and memory accesses, the best of twelve rounds. The result lies in `~/.local/share/yx/measured` until the card or its driver changes. |
| `launcher/history.rs` | The last 40 games in `~/.local/share/yx/games`: how long, how many pictures, 1 % low, time of the card and the processor for a picture, size, level. Read from the end of yx's own log after each game. Games shorter than a minute don't count. |
| `launcher/tips.rs` | What holds this PC back and what to do about it, at most four, the most important first. `State` holds what was looked up for it, so the tests need no such PC. |
| `launcher/linux/check.rs` | `yx check`: which system libraries are missing, and whether there is a desktop and a graphics card that will do. `yx check all` asks for Wayland and X11 at once. The installer uses the exit code: 0 all there, 1 Roblox cannot start, 2 no desktop or card, 3 something will not work. |
| `launcher/linux/desk.rs` | yx in the desktop's menu, and as the program that opens the Play links of Roblox's website. It also writes the logo into the icon folders. |
| `launcher/hardware.rs` | What the computer is made of, in words, and how strong its card is. `class` sorts cards by their own memory; a card that shares the RAM counts as weak. `launcher/linux/hardware.rs` and `launcher/macos/hardware.rs` ask the system. |
| `launcher/roblox.rs` | The official Roblox app for Macs, the one for Intel or the one for ARM, exactly as Roblox's own servers hand it out: which version is current, which one is here, and the way from one to the other. The new app is complete and checked before the old one goes away. The version before stays until the new one has shown its window. If that fails, `go_back` puts the old one back and notes the bad one, so it is not tried again. |
| `launcher/settings.rs` | The settings file. The frame rate is 60 by default; older files that said unlimited become 60 too. |
| `launcher/tune.rs` | The modes. Writes the level and the style into Roblox's own settings file, and the file with fast flags, only from the list Roblox allows. What the user had before is noted in `tuned` and comes back with the mode "Roblox's menu". If the level in Roblox's file is not the one yx wrote, it was chosen by hand, and it counts. A flags file that yx did not write is never touched. |
| `launcher/wall.rs` | The launcher's picture: a wall of small lamps, black and white, on which blocks fall onto a heap. The heap turns with the mouse, opens up when that is on the button, and circles while there is work to do. |
| `launcher/window/mod.rs` | The launcher's window, 920 by 580 points: tabs on the left, pages that scroll, keys (1 to 5, tab, arrows, enter), the wheel. It draws while something moves, at most 60 pictures a second, and sleeps once it has been still for four seconds. |
| `launcher/window/pages.rs` | What each tab shows. A page is only a list of calls to the painter, from top to bottom, with the state (`Shown`) as its input. |
| `launcher/window/paint.rs` | The parts of a page: cards, rows of choices, switches, remarks, facts. The painter keeps the place where the next part goes and remembers what can be clicked. |
| `launcher/window/graph.rs` | The small graph of the last games under Speed. |
| `launcher/window/pictures.rs` | Not a real test: draws the launcher going through its tabs, and its wall, picture by picture, for the README. The PC and the games in it are made up. `tests/release/pictures.py` makes the moving pictures out of them. |
| `launcher/zip.rs` | Unpacks a .zip file into a new folder, several files at a time. Every file is checked against its checksum. |
| `launcher/last.rs` | The last game and how it ran, read from the logs that Roblox and yx leave on the computer. |
| `launcher/renew.rs` | yx updates itself: asks GitHub for the newest release at most every few hours, takes the program for this system, compares its checksum, starts it once to see that it runs, and only then puts it in the place of the old one. Only for a yx that came from a release: packages and builds of one's own are left alone. |
| `launcher/report.rs` | `yx report`: versions, system, card, settings, what was picked, tips and the end of the log, with addresses, links, names and long numbers blanked out. |
| `launcher/sha256.rs` | The checksum of a file. |
| `launcher/linux/`, `launcher/macos/` | What differs between the systems, with the same functions in both: `pane` (the window and its input), `player` (starting and ending Roblox), `desk` (menu and Play links), `hardware`, `check`, `report`, `program` (putting a new yx in place). FreeBSD uses the folder `linux`, too, with answers of its own in `linux/freebsd.rs`. |
| `launcher/linux/cards.rs` | Which of several graphics cards is the strong one, by its slot, and what OpenGL has to be told to take it. Also whether a screen hangs on the weaker one. |
| `launcher/typical.rs` | Only a test: 17 typical PCs, from an office PC without Vulkan to a gaming PC with 240 Hz, and what every mode picks for them. Look here first after a change to `auto.rs` or `picked.rs`. How fast their cards are is an estimate. |
| `launcher/macos/bundle.rs`, `launcher/macos/test_events.rs` | The app that yx is on a Mac, and clicks from a pipe for the tests there. |

## Mac runtime

| File | What |
|---|---|
| `mac/mod.rs` | Runs macOS programs: those for Intel on an x86-64 computer, those for Apple's own chips on an ARM one. macOS and Linux share most of the calling convention, so many functions can be handed straight to the Linux C library; the rest is translated in `system`. |
| `mac/dispatch.rs` | Grand Central Dispatch: queues, groups, semaphores, timers and sources, data. For the other modules: `on_main` and `on_queue` run a Rust closure later; `main_fd` becomes readable when the main thread has work and `main_drain` does that work; `data_bytes` reads a dispatch_data object. Dispatch objects keep their fields at +16. Global queues hand their work to one small pool of threads. |
| `mac/ext.rs` | Linux C library functions that `system` wraps under the same name. |
| `mac/objc.rs` | Objective-C: classes, messages, reference counts, weak references, blocks and properties. |
| `mac/opengl.rs` | OpenGL.framework, CGL, NSOpenGLPixelFormat and NSOpenGLContext. Programs get the graphics driver's own functions: macOS and Linux call them in the same way. A context draws into the Wayland surface of its view, or into an off-screen picture when there is no window. |
| `mac/system.rs` | libSystem: files, threads, locks, time and the small differences between macOS and Linux. |
| `mac/trace.rs` | Finding out what a program asks of us: YX_TRACE=file puts a small gate in front of every function that programs get from us. The gate counts calls between the test commands `trace on` and `trace off NAME`; the counts go to file.NAME, one line per function and calling place. Without the variable nothing is put in between. |
| `mac/unwind.rs` | Exceptions: walks the stack frame by frame and asks each function's personality function what to do. Nothing is prepared at the start: a frame's description is looked up in the file's own tables when an exception passes through. Mac functions have a compact word (`__unwind_info`), Linux ones and a few Mac ones DWARF instructions. The `_Unwind_*` names below serve Mac programs, `cxx` and Rust's own library; system libraries keep the system's unwinder. |
| `mac/boost.rs` | While a game runs, asks the desktop's power service for full speed and tells GameMode, if they are there: with `YX_FULL_POWER=on` at once, with `needed` (Auto on a laptop) only after the game was slower than the screen twice in a row. Both are released when the program ends and while a laptop runs on its battery. `YX_BATTERY=save` keeps the picture rate at 60 on battery. `YX_LARGE_PAGES=on` puts the program into large pages: less processor time, 70 to 90 MB more memory. `YX_BOOST=1` stands for full power and large pages. |
| `mac/host/` | Where the systems differ for a Mac program: `mod.rs` has the plain forms in between (`About` a file, `Disk`, `Terminal`, …), and `linux/` and `freebsd/` turn the numbers and layouts of the system into them. The rest of `mac/posix` only knows the plain forms and the ones of macOS. FreeBSD is a relative of macOS, so many numbers there are the same and go straight through. |
| `mac/pages.rs` | Large memory pages for programs that want full speed: 2 MB instead of 4 KB, so the processor looks up addresses less often. |

## Processors

`mac/cpu/intel` and `mac/cpu/arm` have the same files with the same functions; `mac/cpu/mod.rs` picks one and keeps the memory for small pieces of code that are made at run time.

| File | What |
|---|---|
| `arguments.rs`, `long.rs`, `names.rs` | Functions with any number of arguments. On ARM, macOS puts all of them on the stack and Linux the first ones into registers, so lists are written anew before Linux gets them. `long double` is 80 bits on Intel and 64 bits in Mac programs for ARM. |
| `message.rs`, `block.rs`, `stubs.rs`, `trace.rs`, `caller.rs`, `called.rs` | Assembly for objc_msgSend, for the small functions made at run time, and for C++ functions whose result or `this` lies in another register. |
| `jump.rs`, `leave.rs`, `tries.rs`, `unwind.rs` | setjmp, contexts, calls that an exception may leave, and steps through the stack. |
| `signals.rs`, `crash.rs`, `linux.rs` | Registers as macOS and Linux write them down when a signal comes. |
| `missing.rs` (ARM) | Instructions that Apple's chips have and other ARM processors lack. The kernel stops at them, and yx computes their result. |
| `string.rs` | Where std::string keeps its length. It differs between the two. |
| `clock.rs`, `facts.rs` | The processor's own clock, its name and what it can do. |

## Foundation and CoreFoundation

| File | What |
|---|---|
| `mac/foundation/mod.rs` | CoreFoundation and Foundation. Both use the same objects: CFStringRef is an NSString, CFRetain is objc_retain. |
| `mac/foundation/archive.rs` | Keyed archives: a binary property list with a flat list of objects that point at each other by number. |
| `mac/foundation/array.rs` | NSArray, NSMutableArray, NSEnumerator and CFArray. |
| `mac/foundation/bundle.rs` | NSBundle and CFBundle: one object per folder. Info.plist, resources and translated texts, read when first needed. |
| `mac/foundation/charset.rs` | NSCharacterSet. |
| `mac/foundation/data.rs` | NSData, NSMutableData and CFData. |
| `mac/foundation/date.rs` | NSDate, time zones, calendars (Gregorian only), date and number formatters, NSLocale. |
| `mac/foundation/dict.rs` | NSDictionary, NSMutableDictionary and CFDictionary. Also the table behind the sets. |
| `mac/foundation/events.rs` | FSEventStream: changes in folders and everything below them, from inotify. Nothing is watched before FSEventStreamStart. |
| `mac/foundation/exception.rs` | NSException, NSError, NSAutoreleasePool and NSAssertionHandler. |
| `mac/foundation/files.rs` | NSFileManager, the standard folders, and what NSURL knows about files. The user's home is `home()`. |
| `mac/foundation/format.rs` | Format texts of NSString (%@ and the C ones) and NSLog. |
| `mac/foundation/keyboard.rs` | Carbon's keyboard layouts. The table that programs hand on to UCKeyTranslate is made from the layout in use and has our own form, not Apple's 'uchr'. |
| `mac/foundation/kvc.rs` | Reading and changing properties by name, and telling others about changes (KVC and KVO). The first observer of a property wraps its setter, in the class itself: calls for objects without observers go straight on. What is observed hangs on the object (as an associated object), so it goes away together with it. |
| `mac/foundation/notify.rs` | Notifications inside the program, and between programs that run in yx (through sockets in the runtime directory). |
| `mac/foundation/number.rs` | NSNumber, NSValue and the two booleans. |
| `mac/foundation/plist.rs` | Property lists: XML, binary and the old text form (also `.strings` files). |
| `mac/foundation/process.rs` | NSProcessInfo, NSUserDefaults and CFPreferences, UUIDs, the version of the system. |
| `mac/foundation/runloop.rs` | Run loops. NSRunLoop and CFRunLoop are the same object, one per thread, made when first asked for. A pass runs waiting blocks and performs, signalled sources, then sleeps in ppoll until something is readable, a timer is due or `wake` is called. There are no periodic wakeups. For the other modules: `watch`, `unwatch`, `watch_shared`, `run_mode`, `stop_main`, `timer`. The main queue of `dispatch` is served by the main loop in its common modes, here and nowhere else. |
| `mac/foundation/set.rs` | NSSet, NSCountedSet, NSOrderedSet, NSIndexSet and CFSet. |
| `mac/foundation/string.rs` | NSString. Text is kept as bytes when it is plain ASCII and as UTF-16 otherwise, so positions always count UTF-16 units. |
| `mac/foundation/task.rs` | Open files, pipes, other programs, predicates, background activities, Apple events and a few rectangles. |
| `mac/foundation/thread.rs` | NSThread, the lock classes, NSOperation and its queues (which run on Grand Central Dispatch). |
| `mac/foundation/types.rs` | Uniform type identifiers: the common ones, with their file endings, MIME types and parents. |
| `mac/foundation/url.rs` | NSURL with its helpers, requests as plain data holders, CFURL. |

## Windows and input (AppKit)

| File | What |
|---|---|
| `mac/appkit/mod.rs` | AppKit: windows, views, events and menus on Wayland. |
| `mac/appkit/app.rs` | NSApplication: start, the event loop, activation, modal windows, actions and the end of the program. |
| `mac/appkit/base.rs` | Small helpers for the classes: references held in fields, simple properties, lists and notifications. |
| `mac/appkit/control.rs` | Buttons, text fields, boxes, stacks and progress bars: simple and light, for the few dialogs a game shows itself. |
| `mac/appkit/desk.rs` | The desktop around the program: clipboard, opening links and files, other programs, and file types (UTType). |
| `mac/appkit/dialog.rs` | NSAlert as a small window of our own, and NSOpenPanel and NSSavePanel through the desktop's file dialog (XDG portal). |
| `mac/appkit/door.rs` | A running program takes what later starts of it bring: a link, or just the wish to see its window. It listens on a socket in the user's own runtime folder. It also tells whoever started it when its first window is on the screen. A program that ends before it answers is asked again, so Roblox can be started right after it was closed; only one that stays silent counts as stuck. |
| `mac/appkit/event.rs` | NSEvent and the event queue: what the desktop reports becomes AppKit events, in order and with its own times. |
| `mac/appkit/keys.rs` | Keyboard: Linux keys to macOS key codes and flags; letters come from libxkbcommon with the user's own layout and dead keys. |
| `mac/appkit/layer.rs` | QuartzCore: CALayer as data with simple drawing, timing functions, transactions. CAMetalLayer belongs to Metal. |
| `mac/appkit/layout.rs` | NSLayoutConstraint: places views by rules between their edges, sizes and centers. |
| `mac/appkit/link.rs` | CADisplayLink: calls a program once per picture of the screen. |
| `mac/appkit/look.rs` | NSColor, NSFont, NSImage, NSCursor, NSAppearance and what drawing code needs. |
| `mac/appkit/menu.rs` | NSMenu and NSMenuItem. This desktop has no menu bar: menus are kept as data, and their shortcuts work. |
| `mac/appkit/nib.rs` | Reads window files (.nib), the program's main one and those it loads by name: a binary property list in which every object names its class and its fields (NSKeyedArchiver), with a list of connections between the objects. |
| `mac/appkit/run.rs` | Connects Foundation's run loop with the desktop: events come in and windows are drawn in every loop of the main thread, also in those the program runs itself. Nothing wakes up without a reason. On Wayland the events come from a thread of their own (`collect` in `wl.rs`): a desktop drops a program that does not read what it sends, and the main thread of a game reads nothing for seconds while it loads. A fast mouse fills the socket within half a second. The thread reads at most every half millisecond, so a mouse with 8000 reports a second does not wake the game as often; the movements in between are added up. |
| `mac/appkit/screen.rs` | NSScreen, and the display and mouse functions of CoreGraphics. Everything comes from the desktop; what it does not tell is left out. |
| `mac/appkit/styled.rs` | Text with attributes (NSAttributedString): font, color, link and so on for parts of it. Also measures and draws strings with attributes; a whole text is drawn in one font and color, those of its start. |
| `mac/appkit/text.rs` | NSTextView: text entry with selection, marked text of input methods and shortcuts. Also turns keys into editing commands. |
| `mac/appkit/ui.rs` | Screens, windows, mouse and keyboard of the Wayland desktop as plain data. Events are collected in `out`; `event` turns them into AppKit events after the lock is released, because programs call back into us. Lengths are in points (Wayland's logical size) with the origin at the top left; `px` says when they are pixels. |
| `mac/appkit/ui/x11.rs` | The same for X11, through the system's libX11 and libXi. The mouse is grabbed without `owner_events`, because raw motion would otherwise arrive twice. Requests are flushed at once: a program that only polls would leave them in the buffer. |
| `mac/appkit/view.rs` | NSResponder, NSView and NSTrackingArea: the tree of views, coordinates, and drawing without the graphics card. |
| `mac/appkit/window.rs` | NSWindow and NSPanel. A window's frame and its content are the same area: the title bar belongs to the desktop. `Grid` finds the factor between points and pixels. Macs know only 1 and 2; Linux desktops also use 1.25 or 1.5, and a smaller picture makes any factor possible. Roblox keeps the factor as a 32-bit number, cuts the picture's size off to whole pixels and its own interface to whole points, which would leave a light line at the edge. So the content view gets a size that ends a hair after the last pixel. |
| `mac/appkit/wl.rs` | Wayland through the system's libwayland-client. Loaded when it is first needed; Vulkan and EGL draw on the same surfaces. |

## Drawing without the graphics card (CoreGraphics, CoreText, ImageIO)

| File | What |
|---|---|
| `mac/graphics/mod.rs` | CoreGraphics, CoreText and ImageIO, as far as programs on this side need them. |
| `mac/graphics/cg.rs` | CoreGraphics objects: color spaces, colors, pictures, data providers and drawing contexts. |
| `mac/graphics/io.rs` | ImageIO: reading and writing picture files (PNG, JPEG, WebP). |

## Metal

| File | What |
|---|---|
| `mac/metal/mod.rs` | Metal on Vulkan 1.3 or newer, with descriptor heaps where the driver has them. The way of a draw: objc_msgSend goes straight to a method in `render`, which writes into the encoder's own tables and records into its own Vulkan command buffer. Nothing is locked or allocated on that path. Textures and samplers are numbers in one global descriptor heap; a draw pushes the numbers and buffer addresses that changed (`Render::flush`). |
| `mac/metal/classic.rs` | For drivers without descriptor heaps (NVIDIA before 595, Mesa before 26.2): one descriptor set holds all textures and samplers, and shaders find theirs in it by the same numbers. The numbers lie in the push constants, where a heap would look for them, so everything else stays as it is; only the finished SPIR-V is rewritten here. |
| `mac/metal/desc.rs` | Descriptor objects: plain data behind properties. The encoders and pipelines read the Rust fields directly. |
| `mac/metal/device.rs` | The device object: finds the card, answers what it can do, and makes everything else. |
| `mac/metal/drivers.rs` | Which graphics drivers get loaded. On a PC with only NVIDIA cards and NVIDIA's own kernel driver, the others stay out: Mesa and LLVM would take memory for nothing. |
| `mac/metal/encode.rs` | Command queues, command buffers, and the encoders for copies and compute. Drawing is in `render`. |
| `mac/metal/finish.rs`, `finish.metal` | The last step before a picture is shown. On a weak card Roblox draws a smaller picture and this step makes it as large as the window: a bicubic filter for the colours, a little smoothing along edges, then sharpening that never leaves the brightness of the neighbours, so no halos appear. It also writes the counter (Shift+F8). Without a smaller picture and without the counter there is no such step and Roblox draws straight into the window's picture. |
| `mac/metal/format.rs` | Pixel and vertex formats. |
| `mac/metal/layer.rs` | CAMetalLayer: a swapchain on the layer's Wayland surface. `nextDrawable` waits for a free picture; the submit thread shows it. The swapchain is made anew when the drawable size, the format or the kind of synchronisation changes, and goes away with its last drawable. `enough_pictures` holds pictures back that nobody would notice: 30 a second for a window out of sight, and twice the screen's rate in Roblox's menus, which would otherwise be drawn thousands of times a second. In a game nothing is held back. |
| `mac/metal/live.rs` | What the last half second was like: pictures a second, the slowest of a hundred, how busy the card was. The counter shows it, and `Sharpness` decides by it. It makes the picture smaller only when the card is the slow part and the goal is missed twice in a row, and larger again only when the larger picture would leave a quarter of the time free for a while. If that was too much, it waits longer before the next try, so the size does not swing. A slow processor never costs sharpness: a smaller picture would not help it. |
| `mac/metal/memory.rs` | Memory: large blocks from the driver, cut into pieces of whole 256-byte units. Every buffer block is one big Vulkan buffer, so making a Metal buffer creates nothing in the driver. Buffers of 1 MB and more in main memory get blocks of their own, and blocks there that stay empty for two seconds go back to the system. When the card is nearly full, new textures go into main memory, so that an eighth of the card (64 to 256 MB) stays free for the pictures that are drawn on. When the driver has no large block left, a small one on the card is tried before main memory. |
| `mac/metal/measure.rs`, `measure.metal` | `yx measure`: draws a picture like one of a game (hills with shadows, glass, glow, tone mapping) at 1920x1080 for less than a second and says how long the card needs for it. The launcher uses it to choose a first quality. |
| `mac/metal/live.rs` | Numbers of the last half second while the game runs. `Sharpness` moves the size of the picture between 50 and 100 % towards the goal (`YX_GOAL`), in few steps and with a pause after each, because every change makes Roblox build its pictures anew. The counter on Shift+F8 shows the same numbers. |
| `mac/metal/own.rs` | What yx's own drawing with Metal shares: libraries, pipelines and passes made from Rust. Used by `finish.rs` and `measure.rs`. |
| `mac/metal/pace.rs` | Low delay: the next picture starts just in time instead of standing in line for the card. Programs limit how many pictures wait for the card by listening for finished ones. When the card is the slow part, one or two always wait, and each shows what the player did that much earlier. Here the news that a picture is finished comes a little later: just early enough that the work for the next one arrives before the card runs dry. No thread is stopped that could hold a lock. How early that is, the last pictures say (`need`): the time from the news until the next work was there, plus the error in the guess of when the card would be done. When the processor or the screen is the slow part, nothing is held back. |
| `mac/metal/pipeline.rs` | Pipelines, what they are made of, and the cache on disk that makes them quick the second time. |
| `mac/metal/render.rs` | Drawing. What a pass draws is always kept, also when Metal is told that nobody cares: Roblox says so about its scene and goes on using it. Setters filter what is already set and either record at once (state) or mark a table entry (resources); a draw pushes the marked entries and records one command. |
| `mac/metal/resource.rs` | Buffers, textures, samplers, heaps and the descriptor heap that shaders find textures in. |
| `mac/metal/shader.rs` | Shader libraries, functions, and the classes of everything made of them. Push data (256 bytes): buffer addresses where the translator put them, then one word per texture and sampler. The vertex stage owns bytes 0..96, the fragment stage the rest, compute everything. What does not fit goes into a table. |
| `mac/metal/stats.rs` | Numbers for the log, so that a game can be judged afterwards: every five minutes how many pictures a second there were, how even they came and what the slow part was, and for one picture where the card's time went. In between it costs a few additions per picture. Menus and the time a window was hidden are left out (`aside`). |
| `mac/metal/track.rs` | What a picture that is drawn on was used for last, and in which layout it lies. Cards from AMD and Intel can keep such pictures compressed only in a layout made for drawing or for reading, so encoders say what they are going to do with a picture (`Use`) and `sync.rs` puts the change between the passes. A picture that is read while it is drawn on, written by shaders or has several levels stays in the general layout, which allows everything. NVIDIA's cards see no difference, so nothing changes there. |
| `mac/metal/sync.rs` | What happens after `commit`. One thread hands the work to the driver and puts barriers between encoders, another one waits for the card and calls the completion handlers. Both start with the first commit and sleep when there is nothing. Barriers: the encoders only note what they touch; the order is known here. Textures that shaders or render passes write are followed exactly (`Track`). Everything else is written by copies or compute shaders and read by anyone: such writes are made visible to all readers once, before the next encoder that draws or computes; and a copy waits for earlier readers with the help of `Stamps` (the number of the last encoder that used it). |
| `mac/metal/tape.rs` | Drawing without the driver. The game's main thread does not call Vulkan for each draw: the encoders write short notes one after another into a `Tape`, and the thread that hands the work to the driver plays them. That takes a third to a fifth of the time on the game's thread. A big pass is played while the game still writes the next one. Command buffers of both kinds are plain numbers; an odd one is a tape. A pipeline that is still being compiled is noted as `BindLater`: in the picture's main pass (colour and depth, as large as the window) the draws that need it are left out until it is ready, everywhere else the playing thread waits for it, because such a picture may be drawn only once. On a processor with fewer than four threads the encoders call the driver themselves. `YX_TAPE=on` or `off` decides it by hand. |

## Vulkan

| File | What |
|---|---|
| `mac/vk/mod.rs` | The Vulkan functions we use, declared by hand and loaded at run time from libvulkan.so.1. Names are Vulkan's without "Vk"/"vk". Handles: `usize` for instance, device, queue and command buffer, `u64` (H) for the rest. `cargo test vulkan_header` compares every structure's size and type number with the system's header. |

## VR

Roblox's Mac app has no VR code, so it cannot draw a world for two eyes. yx shows its picture on a large screen in the headset.

| File | What |
|---|---|
| `mac/vr/mod.rs` | The headset. Vulkan is set up the way the VR software wants it (`Headset`), on the card the headset hangs on. One thread keeps the headset's own rhythm. For each of its pictures, the game's newest one is copied once, straight from the game's commands (`draw`), into a picture of the headset: no waiting, and no copy for pictures nobody would see. Behind the screen lies a dark picture for both eyes, because some VR software expects one from every program. The queue of the graphics card belongs to both threads, so `queue` is a lock while VR runs and costs nothing otherwise. The screen stands where the player looked at the start, and again after both sticks were pressed for a second. |
| `mac/vr/controls.rs` | The controllers in the hands as one gamepad, `Pad::worn` in `mac/iokit/pads.rs`. Bindings for Touch, Index, Vive, Windows Mixed Reality and simple controllers; other ones get them from the VR software. |
| `mac/vr/openxr.rs` | The OpenXR functions that yx uses, declared by hand. It finds the VR software through its `active_runtime.json` and asks it directly, without the usual loader library. `cargo test official_header` compares every structure's size and type number with the official header. |

## Metal shaders to SPIR-V

| File | What |
|---|---|
| `mac/air/mod.rs` | Turns compiled Metal shaders (AIR, which is LLVM bitcode, inside a .metallib) into SPIR-V for Vulkan 1.3. |
| `mac/air/bits.rs` | Reads LLVM bitcode (https://llvm.org/docs/BitCodeFormat.html): old files with typed pointers, as Metal writes them for macOS 10.11, and newer ones with a string table and plain pointers. |
| `mac/air/calls.rs` | Metal's own functions ("air.…") and the few of LLVM's that shaders contain. |
| `mac/air/emit.rs` | Writes one function as SPIR-V: registers, memory, control flow. Calls of Metal's own functions are in `calls`. |
| `mac/air/entry.rs` | What the shader is given and gives back: reads Metal's description of the arguments and makes the variables. |
| `mac/air/flow.rs` | Shapes the graph of blocks so that SPIR-V's structured control flow can express it. Afterwards every cycle has one entry (its header) and every loop leaves to at most one block. What is left, selections and jumps over several levels, is solved while the code is written (see `emit::run`). |
| `mac/air/ir.rs` | The program as the translator sees it: LLVM's types, values and blocks, nothing more than shaders need. |
| `mac/air/msl.rs` | Compiles Metal Shading Language that a program hands over as text into the form that finished libraries are read into (`ir`): kernel, vertex and fragment functions with helper functions, structs, numbers, vectors, matrices, buffers, textures, if, loops and Metal's usual functions. It works in one pass, without a syntax tree. What it does not know (templates, switch, samplers written into the shader, macros with arguments, ...) is an error that names the line, never a guess. |
| `mac/air/spv.rs` | Writes SPIR-V words. Types and constants exist once each; code that nothing reads is dropped at the end. |

## System functions (libSystem)

| File | What |
|---|---|
| `mac/posix/mod.rs` | The rest of libSystem: everything where macOS and Linux differ in numbers, flags or layout. |
| `mac/posix/files.rs` | Files, folders, terminals, limits, users, extended attributes, memory maps. |
| `mac/posix/info.rs` | What the machine is: sysctl, host and process numbers. All of it real, read from /proc and /sys when asked. Names that would identify the machine (hw.uuid, kern.uuid, serial numbers) do not exist here. |
| `mac/posix/jump.rs` | setjmp, contexts, and functions that need to see the registers or a variable number of arguments. |
| `mac/posix/kq.rs` | kqueue on top of epoll: the queue number is the epoll file itself. Files are watched directly; timers, user events, processes, signals, changes of a file and mach ports each get a small file of their own. |
| `mac/posix/mach.rs` | Mach: ports and messages inside this process, semaphores, clocks, memory, threads. |
| `mac/posix/net.rs` | Sockets and names: other family and option numbers, a length byte in every address, other message layouts. |
| `mac/posix/ports.rs` | Port rights, also between processes. A right that leaves the process is one end of a socket pair: the receive right keeps the other end. So the kernel itself says when all senders or the receiver are gone, also after a crash, and nobody has to wait in the background. Named services are sockets in the user's own runtime folder. |
| `mac/posix/signal.rs` | Signals: other numbers, other sets, other details for the handler. |
| `mac/posix/spawn.rs` | Starting programs. Mac programs start through this one again; UUIDs live here too. |
| `mac/posix/text.rs` | Text: standard I/O files, checked string functions, character tables, language settings, the system log. |

## Sound

| File | What |
|---|---|
| `mac/audio/mod.rs` | CoreAudio, AudioUnit and AudioToolbox: sound devices and their properties, callbacks for sound, and format conversion. Sound goes to PipeWire, or to ALSA when there is no PipeWire. YX_AUDIO picks an ALSA device instead; "null" keeps quiet and "file:/path" writes the raw sound to a file. |
| `mac/audio/convert.rs` | AudioConverter for uncompressed sound: sample type, channels and sample rate. Compressed formats are reported as not supported. |
| `mac/audio/hal.rs` | CoreAudio devices with their properties and callbacks, and the output AudioUnit |
| `mac/audio/pipewire.rs` | Talks to PipeWire through libpipewire: which devices exist, which one is the default, and streams. Everything is told to us by events, so nothing runs while nothing changes. Structures follow the public headers (libpipewire 0.3). |
| `mac/audio/stream.rs` | One running sound stream: calls the program for a fixed number of frames each time and hands the result to the system, which may want another amount. Recording goes the other way round; without a yes for the microphone it records silence. Ends in PipeWire, ALSA, OSS, a file or nowhere. |
| `mac/audio/alsa.rs`, `mac/audio/oss.rs` | Sound without PipeWire: ALSA on Linux, and OSS on FreeBSD, where a sound device is a file that is read and written. |

## Video

| File | What |
|---|---|
| `mac/media/mod.rs` | Pictures and video: CoreVideo buffers and IOSurface (`pixels`), CoreMedia times and samples (`samples`), VideoToolbox on the system's libavcodec (`decode`), AVFoundation capture without cameras (`capture`), the microphone (`microphone`). |
| `mac/media/capture.rs` | AVFoundation's devices: microphones are there, with the same answer to "may I" as everywhere (`microphone.rs`). There are no cameras, so those lists are empty and a session never runs. |
| `mac/media/microphone.rs` | Whether a program may listen: the wish from the launcher, or the question that yx asks once. See [Voice chat](#voice-chat). |
| `mac/media/decode.rs` | VideoToolbox: decoding on the processor with the system's libavcodec, loaded when the first session is made. There is no encoder and no hardware decoder here, and the questions about them are answered so. |
| `mac/media/pixels.rs` | CoreVideo pixel buffers, pools and Metal textures made from them; IOSurface as plain memory of this program. |
| `mac/media/samples.rs` | CoreMedia: times, blocks of data, descriptions of a video format and samples made of all of them. |

## Network

| File | What |
|---|---|
| `mac/net/mod.rs` | NSURLSession and friends (`session`, on `curl`), cookies (`cookies`), the keychain (`keychain`, through the desktop's password store on `dbus`), SystemConfiguration and Network (`links`, straight from the kernel). `far`: how far away the game server is. |
| `mac/net/cookies.rs` | Cookies: what servers set, which ones go with a request, and a file so that the user stays logged in, like on a Mac. The file can hold a login, so only the user can read it, and no value is ever printed. |
| `mac/net/dbus.rs` | A small D-Bus client: enough to call the desktop's services (passwords, notifications) and to hear their signals. |
| `mac/net/far.rs` | How far away the game server is. Roblox chooses it, by times that the app measures itself: one small question (STUN) to each of its locations. Those times and the first answer of a game server are read along here; nothing is sent, held back or changed. The log gets both numbers, and the player a word when the server is clearly farther away than the nearest location. It also knows whether a game is running at all (`only_menus`): five packets a second that belong to neither a name lookup nor a location are one, and ten seconds without any end it. |
| `mac/net/games.rs` | Asks Roblox's public addresses for a game's servers: public ones, those with friends, private ones. The last two need the login the app stored; it goes to Roblox only and is never printed. |
| `mac/net/json.rs` | NSJSONSerialization: JSON to Foundation objects and back. |
| `mac/net/keychain.rs` | The keychain (SecItem...) for passwords. They go to the desktop's password store (Secret Service: GNOME Keyring, KWallet, KeePassXC) when one is running, otherwise into ~/.local/share/yx/keychain/passwords, a file only the user can read but which is not encrypted. YX_KEYCHAIN=file always takes the file. These are logins: values never appear in a message or a log. |
| `mac/net/links.rs` | SystemConfiguration and Network: which way out the computer has, asked from the kernel (netlink). Someone who wants to hear about changes gets them from one thread that sleeps in the kernel until something changes. |
| `mac/net/near.rs` | Near servers. Roblox's app measures the time to each of its locations before a game (`far.rs` reads those times along). The address of a chosen server names its location, so its distance is known before the app connects. When it is far away, yx asks for another public server through Roblox's link, half a second after the last one at the earliest, at most six for one game, and goes back to the nearest it saw. Servers it knows from the last six hours (`~/.local/share/yx/servers`) and servers with a good signal come first, servers known to be far are left out. Only a server that Roblox picked by itself is changed (the app's log names the kind of the join): never when you follow a friend, join a party or a private server, or when friends are on the server or the list of friends cannot be read. |
| `mac/net/session.rs` | NSURLSession with its tasks, the old NSURLConnection, and the answers they give. Requests go out with exactly the headers the program set (plus the cookies it stored). Not here: caching, login questions, web sockets. |
| `mac/net/stream.rs` | NSStream, NSInputStream and NSOutputStream over memory and files. The program may have its own subclasses (Crashpad does). |

## Devices and controllers

| File | What |
|---|---|
| `mac/iokit/mod.rs` | IOKit: the part of the registry that programs ask for (computer, screen, controllers), notifications, batteries. Facts come from the kernel. Serial numbers and identities of the computer are answered with "not there". |
| `mac/iokit/ff.rs` | ForceFeedback: effects of joysticks and wheels, handed to the kernel. Not tried with a real device yet. |
| `mac/iokit/gc.rs` | GameController: controllers whose Linux driver knows the layout (Xbox, PlayStation, Switch and compatible), and CoreHaptics for their two motors. Programs may ask for values at any time, or leave a block that is called on the main queue after a change. |
| `mac/iokit/hid.rs` | HID manager, devices, elements and values for joysticks and controllers. Values come from the kernel's input events, raw reports from hidraw, which only opens if the user has the right to it. Callbacks run on the run loop the program chose. |
| `mac/iokit/pads.rs`, `pads/linux.rs`, `pads/freebsd.rs` | Game controllers of the PC: what is plugged in (/sys/class/input, on FreeBSD the devices themselves), what is pressed (/dev/input), rumble. One thread sleeps until a controller sends something or a file appears in /dev/input. It starts when a program first asks. Nothing is grabbed, and mice and keyboards are never opened. YX_INPUT names a folder with recorded "sys" and "dev" for tests. The controllers of a VR headset come from `mac/vr` and are kept apart (`worn`). |

## C++ library

| File | What |
|---|---|
| `mac/cxx/mod.rs` | libc++, the C++ support library and Objective-C exceptions, with the memory layouts of Apple's library (ABI version 1, namespace std::__1). |
| `mac/cxx/demangle.rs` | Turns mangled C++ names (Itanium ABI) back into readable ones. Expressions inside template arguments are only understood in their simple forms; such a name counts as not valid, like any unknown one. |
| `mac/cxx/errors.rs` | The standard exception classes and error categories. |
| `mac/cxx/except.rs` | Throwing, catching and cleaning up: the `__cxa_*` functions, the personality function that reads the compiler's tables, `terminate`, `exception_ptr`, and Objective-C exceptions, which travel the same way. |
| `mac/cxx/extra.rs` | Sorting, prime numbers, random numbers, the parts of <regex> that live in the library, and small things. |
| `mac/cxx/files.rs` | std::filesystem. A path is a plain string; its parts are found when they are asked for. |
| `mac/cxx/format.rs` | Numbers as text and back, for streams: like printf and strtod in the "C" locale, whatever locale the program chose. |
| `mac/cxx/locale.rs` | Locales and their facets (number and time formats, character classes, encodings). |
| `mac/cxx/stream.rs` | Streams: ios_base, streambuf, istream, ostream, and cin, cout, cerr, clog. |
| `mac/cxx/text.rs` | std::string and std::wstring: three words. Short text sits inside (byte 0 is the length * 2); long text is { room \| 1, length, address }, where room counts the closing 0 and is even. |
| `mac/cxx/thread.rs` | Locks, threads, shared_ptr counts, futures and clocks. Locks are the pthread ones of `system`. |
| `mac/cxx/types.rs` | Type descriptions (RTTI) after the Itanium C++ ABI, matching of thrown types, and dynamic_cast. |

## Roblox's web pages

Roblox opens profiles, friends, inventories, servers and more as web pages. yx draws these itself from Roblox's public web services, with the login the app has stored.

| File | What |
|---|---|
| `mac/site/address.rs` | Which page an address means (`Where`), and the address of a page for the browser. An address it does not know is not ours and goes to the browser. |
| `mac/site/service.rs` | Questions to Roblox's web services, with the app's cookies and the token Roblox wants for changes. Refusals, checks and pauses that Roblox asks for become plain sentences; none of them is worked around. |
| `mac/site/picture.rs` | Small pictures of people, games and things: asks for many at once, loads a few side by side, keeps them small and forgets all but a few. |
| `mac/site/block.rs` | The parts of a page (`Block`: head, title, text, rows, grids, buttons, text fields) and how they are drawn. |
| `mac/site/view.rs` | The view: scrolling, clicks, back, search, typing into fields, and what a click does (`Action`, `Deed`). Removing a friend and leaving a community ask twice. |
| `mac/site/login.rs`, `home.rs`, `catalog.rs`, `find.rs` | Signing in, the Play home screen, the catalog and item pages, and searching games, people and items. |
| `mac/site/user.rs`, `people.rs`, `things.rs`, `game.rs`, `group.rs`, `servers.rs` | The other pages: profiles, people, inventories, games, communities and servers. |

## Small frameworks

| File | What |
|---|---|
| `mac/misc/mod.rs` | Small frameworks. Most of them stand for hardware or services of Apple that this PC does not have; they say so and never pretend. |
| `mac/misc/absent.rs` | Machine learning, contacts, photos, login items and DeviceCheck: not here, and the program is told so. |
| `mac/misc/notes.rs` | UserNotifications through the notification service of the desktop. One sleeping thread per notification that is still on the screen. |
| `mac/misc/web.rs` | WebKit without a browser engine. If yx draws the page itself (`site::Where::read`), that page is shown. Any other one opens in the user's own browser as soon as it would be seen, and the view says so. The user types their own Roblox name and password into yx's sign-in page; security checks and every other page are for the user, in a real browser. |

## How things work together

### How Auto chooses

1. **The PC.** `measure.rs` says how fast the card and the processor are, `hardware.rs` how much memory there is and what the screen is like.
2. **The goal.** Pictures a second, from the mode and the screen: Auto 60 to 120, Quality 60, Balanced 60 to 90, Max FPS 90 to 360. On battery never more than 60.
3. **What a picture costs.** `card_time` and `processor_time` say what a level needs on the PC yx is made on, in a middling game at 1920×1080. That is divided by the speed of this PC. A heavy game is assumed to need two and a half times as much, until something is known about the game.
4. **The choice.** Of all levels and sizes that need at most 70 % of the time for a picture, the prettiest one wins (`LOOKS`, `SHARPNESS`). The 30 % are for crowded moments. Besides, even a heavy game must still come to 60 pictures a second. At the start the picture is not made smaller than 65 %, and never smaller than 540 lines. A level that worked before stays until it needs more than 85 %, so the choice does not swing.
5. **Limits.** Little memory lowers the highest level, and so does a level that was once chosen by hand.
6. **Learning.** After a game, `learn` compares what a picture really cost with what was assumed. The last twenty games count by their length, and heavy games more than light ones. A game that was played for three minutes or more counts for itself alone.

While the game runs, only the size of the picture moves (`live.rs`). Roblox reads its level at the start.

### A new language

1. Copy `src/words/en.txt` to `src/words/CODE.txt` and translate it line by line. Line 20 there belongs to line 20 here, so no line may be added, removed or left out. `{}` is a place for a value: keep each of them. If your language needs another order, write `{0}`, `{1}` and so on, counted as in the English line.
2. Add `"CODE" "Name"` to `languages!` in `src/words/mod.rs`, with the language's own name.
3. `cargo test words` checks that every line is there and has its places for values. The names of the tabs and buttons have little room, so keep them short.

A new text in the code: write `say!("English words")` and add the same words as a line to every file.

### A new page

1. Give `Where` in `mac/site/address.rs` a name for it, and teach `find` and `address` its address, with a line in the tests.
2. Write a function `fn(&Where, &Service, &str) -> Answer`. It asks through `service.get("host", "/path")` and answers with blocks. If there is more to load, it says so with `next`, and gets that back as its last argument.
3. Add it to `loaders` in `mac/site/mod.rs`. A page may have several functions. They run side by side, each on a thread of its own, and each part appears when it is ready. If the first one fails, the page says why; the others are left out silently.
4. Something new that a click does belongs into `Deed` in `block.rs` and into `carry_out` in `view.rs`. It may only happen after a click, and through the way Roblox's website uses.

### Voice chat

Roblox asks for the microphone in two ways, through CoreAudio's devices and through an AudioUnit, and asks AVCaptureDevice whether it may. `media/microphone.rs` keeps the answer: from the launcher (`YX_MICROPHONE`), or from the question that was asked once (`~/.local/share/yx/microphone`). Until there is a yes, a stream that wants to listen runs on silence, with the right timing. When the yes comes, it changes over to the real microphone without a new start.

## Good to know

### `mac/objc.rs`

How the other modules use it:

- `classes! { class NSLock: NSObject [LockVars] { - "lock" "v@:" fn(me: Id, s: Sel) { ... } } }` makes `register()`. The type in [] holds the Rust fields (`()` for none): made with Default, dropped with the object, read with `iv::<T>(me)`.
- `extend! { register_more, NSObject { - "name" "v@:" fn(me: Id, s: Sel) { ... } } }` adds methods to an existing class.
- `msg!(object, "selector:", (Type) -> Result, value)` sends a message, also when the result is a large struct.
- Every object has 16 bytes in front of it: flags (+0) and the reference count (+8).

### `mac/foundation/mod.rs`

For the other modules. Results are autoreleased, except those of `foundation::copy`, `string::make`, `cg::color`, `cg::image` and `cg::context`: they belong to the caller. The text of `system::give` is freed by the caller.

- `array`, `items`, `dict`, `number`, `integer`, `boolean`, `data`, `bytes`, `error` convert between Rust and Foundation.
- `type_id("CGImage")` gives a class its CFTypeID. `cls!("NSString")` is a class looked up once, `is!(o, "NSString")` a kind check.
- Memory the program frees, or gives us to free, goes through `mac::malloc` and `mac::free`; the inside of our objects does not.
- `raise(name, reason)` throws an NSException. Never call it, or any method of the program, while holding a lock.

### `mac/metal/mod.rs`

- `memory`: blocks of graphics memory. `resource`: buffers, textures, samplers, heaps. `classic`: one large descriptor set instead of the heaps.
- `shader`: libraries and functions. `pipeline`: pipelines and the cache on disk. `desc`: descriptor objects. `format`: pixel and vertex formats.
- `render`, `encode`: command buffers and encoders. `sync`: barriers, submission, completion, freeing.
- `layer`: CAMetalLayer and its drawables. `pace`: starts pictures just in time, for a low delay.
- `stats`: numbers about a game, for the log.

The settings for trying things are in `docs/mac.md` under "Handy".

### `mac/air/mod.rs`

What the user of a `Function` has to know:

- Entry point "main", one stage per module, scalar block layout. S below is descriptor set 0 for vertex and compute, 1 for fragment. The same name and options always give the same code.
- Every buffer has 8 bytes in the push constants (`push_offset`), from `push_base` on in the order of `buffers`. With `uniform` false the shader reads its 64-bit address there. With `uniform` true (only when asked for in `Options`, and possible) the shader reads it as a uniform block at set S, binding 64 + index, and leaves the slot alone. Several uniform variables may share that binding: they are views of the same bytes.
- Textures and samplers are separate, in set S: bindings count from 0, textures first (an array of textures is one binding), then samplers.
- Varyings keep Metal's `user(locnN)` as location N. Other names get a place from their text: the same for the same name in every shader of a library, and across libraries unless two names of one library want the same place.
- Compute: Metal names the threadgroup size at dispatch, so it is given with the specialization constants 0, 1 and 2 (x, y, z). `local` is the size the shader itself demands, or zeros if it leaves it open.
- y points up in Metal's clip space: the caller uses a negative viewport. Depth is 0..1 in both.
- `half` is calculated in 32 bits (memory keeps 16): desktop cards gain nothing from 16-bit registers.

### `mac/cxx/mod.rs`

How it is built:

- `symbols! { list; "mangled" | "other name" fn name(..) -> .. { .. } }` makes functions and the `list` that offers them.
- Vtables and type descriptions are plain statics (`Shared<[Pointer; N]>`), ready before anything runs.
- A C++ exception thrown here (`except::throw_*`) unwinds through our own Rust frames without running their destructors: hold no lock and no Rust-owned memory when calling something that may throw. `except::attempt` catches.
