# Changelog

English translation of [CHANGELOG.md](CHANGELOG.md) (the French original).
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), semantic versioning.

## [Unreleased] — 2026-12-12

### In short

- Probably finished on Sunday 13/12/2026.

- The YOUlauncher launcher on the Switch, before the game.
- Joining servers: with the PC's session or without an account.
- Up to 60 fps and a sharper picture, handheld and on the TV (dock).
- X and Y in their place; no more PC options in the game's menus.
- Worlds, servers and settings kept at every update.
- Worlds and resource packs between the PC and the Switch, over the Wi-Fi, with a % on both
  sides; a pack sent during a game shows in a window of the game with the address and the code.
- Microsoft account or offline, chosen in the Account page, without signing out.
- The game follows the console's language (French, English, Spanish…).
- Servers with a big resource pack (evolucraft) load it without crashing.
- Next: the Switch launcher in the console's language, a smoother game on servers with a big
  pack.

### Added

- **YOUlauncher Horizon for Nintendo Switch** (`switch/`), first step: `.nro` and `.nsp` (ExeFS)
  homebrew for Atmosphère, in Rust with `std` (target `aarch64-nintendo-switch-libnx`, `libc`
  ported to libnx and checked at compile time against its headers), OpenGL ES 3.2 window (720p
  handheld, 1080p docked), sticks, buttons and touch screen. `switch\build.ps1` produces
  `dist\YOUlauncher-Horizon.nro` and `.nsp`. Tested in Ryujinx (std, rendering at 60 fps, touch,
  then sticks and buttons), then on a real Switch (Atmosphère, emuMMC).
- Switch: the homebrew runs the full Horizon engine (wgpu rendering on OpenGL ES, assets prepared
  on the PC and copied to the SD card, "Full Performance" graphics preset by default). Checked in
  the Ryujinx emulator: title screen and options in French, world creation, world displayed,
  movement, camera, jumping, inventory and pause menu with the controller, touch buttons, saving
  then reloading the world. Very slow in Ryujinx on this PC (0.5 to 1 fps in game, world ready in
  14 min). On a real Switch: the world shows about 1 min 10 s after launch and runs at about
  55 fps in handheld mode (56.2 on average over 30 min). USB keyboard and mouse not tested
  (`switch/README.md`).
- Switch: **the world no longer freezes**. The freeze came from a refused GPU submission
  ("Timeout": GPU busy), after which the graphics library looped forever. The submission is now
  retried: 30 min in a world with no freeze on the console, 34 submissions retried, none lost.
- Switch: **quitting the game** from its menu goes back to the console's HOME menu, without the
  "an error has occurred" message.
- Switch: **the controller** works in the world and in the menus (checked on the console: grass
  broken, crafting). A right click on the crafting result no longer crashes the game.
- Switch: the game's log no longer crashes it when the PC stops listening: it then goes to
  `console.log` on the SD card (the previous one is kept as `.prev.log`).
- Switch (build 42): **the YOUlauncher launcher on the console**, before the game (egui, as on the
  PC): Play, News (opened by itself after an update), Account (Microsoft session received from
  the PC for online servers; without it, offline servers and LAN) and Settings (Fluid, Balanced or
  Sharp quality). With the controller or the touch screen.
- Switch (build 42): up to 60 fps (instead of 30) and a sharper picture: the "Équilibré" quality
  draws a 720p frame, which the Switch scales up on the TV (at 1080p the game held only 26 fps
  there), at the highest resolution the GPU keeps up with, edges smoothed; 40 to 60 fps depending
  on the scene. "Image nette" keeps 1080p on the TV. The PC's options (mouse, keyboard,
  fullscreen, HDR) leave the game's menus. X and Y do
  their place's action; the picture stays whole when the console goes on the dock; new Horizon
  engine version. Worlds, servers and settings kept at each update.
- Switch: Rust's allocations go through a per-thread cache in front of newlib's `malloc`, which
  has a single lock: `malloc`+`free` on 3 threads goes from 5.5 µs to 88 ns in Ryujinx, and the
  world is ready in 824 s instead of 1059 s. On the console, with a 1536 MiB reserve split by block
  size, and newlib's lock spinning instead of putting the thread to sleep: assets loaded in 42.5 s
  instead of 291 s, world generation data in 6 s instead of 343 s, world shown in about 1 min 10 s
  instead of 10 min.
- Switch: `switch\test-console.ps1` tests the game on a real console from the PC (nxlink, log sent
  back to the PC, World, Benchmark and Title modes), without installing anything on the console;
  without a PC, the same options are read from `sdmc:/switch/YOUlauncher/args.txt`. World mode
  gives the game the script's time limit (`--timeout-seconds`): the engine's 120 s limit was
  shorter than entering a world.
- Switch: **sound**. cpal now has a Switch backend (libnx's audout service, 48 kHz stereo), taken
  from Lciarallo/horizon-nx (GPL-3.0). Checked in Ryujinx: the output opens ("audio output
  Nintendo Switch (48000 Hz, 2 channels, i16)") and the world's sounds are decoded.
- Switch: the CPU switches to Nintendo's "loading" mode (1785 MHz, GPU at minimum) while loading,
  like Horizon NX (KoHaku743/horizon-nx): from startup until the first input in the menus or until
  the world is displayed, and again while a world loads. An empty file
  `sdmc:/switch/YOUlauncher/no-boost` turns it off. Checked in Ryujinx (which accepts the mode and
  drops it when the world appears); the time saved is still to be measured on a console.
- Switch: the whole game runs at the highest clocks Nintendo gives a game (CPU 1785 MHz, GPU
  460.8 MHz handheld and 768 MHz docked, memory 1600 MHz), with no overclock; from 80 °C, the usual
  clocks until 70 °C. An empty file `sdmc:/switch/YOUlauncher/no-max-clocks` keeps the usual
  clocks. Checked on the console in handheld mode: 1785 MHz and 460.8 MHz from startup, SoC at
  41-43 °C.
- Switch: `switch\console.ps1` drives the game on the console from the PC over Wi-Fi: files,
  screenshots, game commands, profiling, and a record of what each of the game's threads is doing.
  Used on the console.
- Switch: `switch\envoyer-ftp.ps1` copies the assets and the `.nro` to the SD card over Wi-Fi
  (ftpd or sphaira on the console), without resending what is already there. Checked against a
  test FTP server on the PC.
- Switch: render and simulation distances capped at 12 (Horizon NX's measurement: at 30, the GPU
  is lost).
- Engine: animated sprites are resized about 12 times faster (same result), idea from
  OverkillLabs3/horizon-nx2.

### Fixed

- Engine 26.3: in single player, the integrated server no longer imposes a timeout on its own
  player (in-memory link with no read timeout, no disconnection for a missing keep-alive), like
  vanilla. On a slow machine, entering the world ended with "Connection lost: end of stream".
- Switch: saving a player's advancements and statistics no longer ends in an error ("No such file
  or directory"): the engine no longer syncs the folder after the rename, since libnx cannot open
  a folder. The files were written despite the error.
- Switch: on the console, the game no longer runs out of memory to create its threads after one to
  two minutes ("Not enough space (os error 12)"): detached threads are now cleaned up, since
  `pthread_detach` does nothing on libnx. Checked: 30 min on the console without that error.
- Switch (build 42): joining a server no longer drops the connection at once ("Bad file number
  (os error 9)"): Horizon OS cannot copy a socket, so the connection's reading and writing now
  share one.

## [1.0.1] — 2026-12-04

### Removed

- **Minecraft: Java Edition** is no longer offered: no more Official tab, no more Versions and
  Modpacks pages, no more downloading of official versions (Vanilla, Fabric, Quilt). Without a
  Microsoft account, YOUlauncher downloaded and launched them with an offline profile, which it
  must not do. Java Edition instances already created are no longer listed and no longer start;
  their folders are kept as they are. For official versions, use Mojang's official launcher with
  your account.
- Version 1.0.0 is withdrawn from downloads.

### Changed

- Settings: the Rust engine section (installed builds, import an engine, published builds) is now
  here, since the Versions page is gone.
- Updates: release notes are published in English, then French; the update window only shows the
  launcher's language.

## [1.0.0] — 2026-11-30

### Added

- Engine 26.3: **Streamer** page (Options > Horizon Settings > Streamer): **Twitch chat in game**.
  Messages from the chosen channel appear in the Minecraft chat (`[Twitch] name: message`, with
  Twitch's name colours), visible only to you, in single player as on a server. Pick the channel
  with `/twitch <channel>` in the chat (`/twitch off` stops it), a game command never sent to the
  server. Anonymous reading of Twitch's public chat: no account, nothing is ever sent. Tested on a
  live channel.
- Engine 26.3: the **Zoom** key has its own **YOUlauncher** category in Controls > Key Binds.
- Engine 26.3: servers from **1.20.2 to 26.2** can be joined (the engine's protocol translation,
  off by default in Horizon; `HORIZON_OLDER_SERVERS=0` turns it off). Before, a server or proxy
  that only goes up to 26.1.2 answered "Incompatible client". Tested: a Velocity 1.7.2-26.1.2 proxy
  is joined as 26.1 (it then asks for a Microsoft account, online mode).
- Engine 26.3: Options > Horizon Settings > YOUlauncher > **Server version** (Auto, 26.3, 26.2,
  26.1, 1.21.11 … 1.20.2, 1.8.9), like ViaFabricPlus: the version every server is joined with,
  kept in `horizon-extras.txt`. In Auto, a refusal that names a version ("Outdated server! I'm
  still on 1.21.8") is remembered for that server (`youlauncher-server-versions.txt`) and the next
  connection uses it. Tested: choosing 1.21.8 is saved and the connection goes out as 1.21.8.
- Engine 26.3: Options > Horizon Settings > **YOUlauncher** > **Windowed fullscreen** (on by
  default): fullscreen fills the screen with a borderless window (one pixel larger than the
  screen) instead of a system fullscreen, so the screen no longer turns black when switching
  (integrated AMD graphics, OBS capture). Exclusive fullscreen is unchanged.
- Accounts: **Your official launcher account**: "Add to the official launcher" creates a
  "YOUlauncher Rust 26.3" installation in the official Minecraft launcher. The official launcher
  signs you in with your Microsoft account and starts it: the Rust 26.3 engine, on your
  YOUlauncher instance, with your real session (online servers, your skin). Its "Java" is
  `youlauncher-java-bridge.exe` (`crates/bridge`), which receives the session like any game and
  passes it to the engine through a file deleted as soon as it is read. `launcher_profiles.json`
  is backed up first (`launcher_profiles.json.youlauncher-backup`). Tested with a simulated
  session; to be confirmed with a real account.
- Accounts: an offline profile can have **its own skin** ("Choose a skin…", 64×64 PNG, optional
  slim arms), kept in `data\skins\`. The game shows it on your player (F5, inventory); other
  players only see a skin if it comes from a Microsoft account (Mojang's servers).
- Portable version: on the first start of a new version, YOUlauncher takes over the data of the
  newest portable version sitting in the same folder (settings, accounts, instances and worlds);
  the old version is not changed.
- Without a Microsoft account, an offline profile can also join servers that accept offline
  players, and LAN (before: single player only).

### Changed

- Engine 26.3: the world owner's homes are the same whatever their name (offline profile or
  Microsoft account); older ones, saved under previous names, are taken over at the first
  `/home`. Advancements (achievements, statistics) already follow the world.

### Fixed

- Engine 26.3: the Options page had no button to Horizon Settings (the engine is built without
  Horizon's extras, which put a greyed-out "Telemetry Data" there instead): "YOUlauncher
  Options…" is now there, opening the YOUlauncher and Streamer pages.
- Engine 26.3: `/home`, `/sethome`, `/delhome`, `/homes`, `/homelist` and `/spec` showed up in red
  ("unknown command") in the chat, which did not know them.

## [0.9.0] — 2026-11-30

### Added

- Engine 26.3: `/home` without a name lists your homes (`/home name` teleports there); new
  `/homelist` command: each home with its dimension and coordinates. The Homes option is on by
  default when creating a world.
- Engine 26.3: `/spec` switches the world owner to spectator and back to their previous mode, even
  without cheats (to show the world on stream). LAN guests cannot.
- Engine 26.3: **Zoom** key (V by default, rebindable in Controls): held down, the view zooms in
  4 times smoothly and the mouse slows down.
- Engine 26.3: in single player without a Microsoft account, the game uses the name of the offline
  profile chosen in Accounts (before, a random name).
- Screenshots and worlds: **Import from elsewhere…** copies into the instance a world from the
  official launcher, from another YOUlauncher version (installed or portable) or from another
  instance; the original is not changed.

## [0.8.0] — 2026-11-30

### Added

- Engine 26.3: **Homes** option in Create World (Game tab). A world created with it has
  `/sethome [name]`, `/home [name]`, `/delhome [name]` and `/homes` for every player, even without
  cheats: 20 homes per player, in every dimension, saved in the world's `youlauncher_homes.json`.
  Tested in game: world creation, saving, listing, teleporting, deleting, unknown home.
- Portable version: the Rust 26.3 engine is already installed, and its assets prepared by the
  installed version on the same PC are reused (no more 5-minute preparation on a USB stick or
  drive).

### Fixed

- Engine 26.3: the game froze for several seconds in single player (autosave, changing
  dimension), especially on a USB drive or while OBS was recording to the same drive. The
  integrated server forced every region file to disk at each save; like the official game, it no
  longer does so during play, only when the world closes. Measured on a busy USB drive: longest
  server tick 29.2 s → 0.75 s, longest frame 10.1 s → 0.32 s.
- Play page: clicking the text of a client tab did not switch tabs.
- `make-portable.ps1` no longer deletes the portable folder in `dist\`: its worlds and instances
  are kept, only the programs are replaced.

## [0.7.0] — 2026-11-27

### Added

- **Minecraft 1.19.2 in Rust**: "Rust 1.19.2" instance ("Rust 1.19.2 and servers (Leafish)"
  engine), without Java.
  - Title menu: Singleplayer, Multiplayer, Options, Quit. A disconnection returns there.
  - Singleplayer: `youlauncher-world.exe`, a 1.19.2 server written in Rust by YOUlauncher on
    Valence 0.1.0 (MIT, `engine-server/`), run on the computer. Terrain generated by YOUlauncher,
    creative mode, breaking and placing, chat, saving. No mobs, survival or crafting yet.
  - Multiplayer: Leafish speaks the 1.19.2 protocol (760): real 1.19.1 and 1.19.2 servers.
- Leafish: world from y -64 to 319 for every version; 1.19.2 entity and item tables.
- `packaging\build-multi.ps1` also builds `engine-server`; the portable version contains
  `youlauncher-world.exe` and Valence's licence.

### Verified

- On the official 1.19.2 server locally: connection, world, movement, items, inventory, death and
  respawn.
- From the launcher: title menu, Singleplayer, Rust world displayed and saved.
- Not verified in game: breaking, placing and chat (simulated input does not reach the game); an
  online 1.19.2 server with a Microsoft account.

## [0.6.0] — 2026-11-26

### Added

- **Real multiplayer in Rust**: new "Native Rust multiplayer" engine (`engine-multi/`,
  `youlauncher-multi.exe`). It is [Leafish](https://github.com/Lea-fish/Leafish), a Minecraft
  client in Rust (MIT / Apache-2.0, fork of Stevenarella). It joins real servers from 1.7.10 to
  1.16.5, including 1.8.9, without a JVM.
  - Microsoft session passed on standard input and kept in memory. Offline profile: offline
    servers only.
  - One folder per instance. "Join" on the Servers page connects directly.
  - 1.19.2 jar and assets downloaded from Mojang and verified by the launcher.
  - Added by YOUlauncher: attacking players and mobs with left click, which Leafish did not
    handle.
- `packaging\build-multi.ps1`. The portable version contains `youlauncher-multi.exe` and its
  licences.

### Changed

- Engine 26.3: every game text that showed "Horizon" now shows "YOUlauncher". This covers 992
  texts in the code and the translations of every language. The credits line that linked to
  Horizon's website now describes the YOUlauncher engine.
  - The required credits stay: licence, authors in the mods screen, README.
  - Folder names do not change (`horizon-mods`).
- Launcher: no more "Horizon" in the interface and messages, for example "Rust 26.3" and
  "Published builds".
- The home-made 1.8.9 engine is called "Rust 1.8.9 single player (prototype)".

## [0.5.0] — 2026-11-26

### Added

- **Minecraft 1.8.9 rewritten in Rust** (`crates/rust189`, `youlauncher-189.exe`), as a prototype:
  single player in creative mode, without a JVM.
  - 1.8.9 Anvil worlds read and written, with YOUlauncher's own terrain generator.
  - OpenGL rendering with the textures from the player's 1.8.9 jar.
  - 1.8.9 physics, breaking and placing blocks, block picker, F3, autosave.
  - Not yet: mobs, survival, redstone, flowing liquids, multiplayer.
- New "Native Rust 1.8.9" engine in instance creation. The launcher downloads the official 1.8.9
  jar (hash verified) and starts the engine.
- The portable version contains `youlauncher-189.exe`.

## [0.4.0] — 2026-11-26

### Added

- Microsoft sign-in through the browser (like other launchers): Microsoft's official page opens,
  the launcher receives the sign-in through a single-use local server (authorization code + PKCE,
  `state` checked). Sign-in by code is still available. The Azure application needs the redirect
  URI `http://localhost`.

## [0.3.0] — 2026-11-25

### Changed

- The Rust engine becomes YOUlauncher's: Horizon's code (commit `09a272d`, LGPL-3.0) is in
  `engine/`, renamed ("YOUlauncher" window, YOUlauncher icon, `youlauncher-game` and
  `youlauncher-prepare` executables) and built without Horizon's own services
  (`packaging\build-engine.ps1`). Changes listed in `engine/NOTICE-YOULAUNCHER.md`.
- README: "Where the Rust engine comes from: Horizon" section (credits, licences).
- Interface: "YOUlauncher Rust engine" / "Native Rust · no JVM" instead of "Horizon".
- Original Horizon builds (`horizon-client`, `horizon-prepare`) are still recognised.

### Added

- YOUlauncher icon (`assets\icons`, `packaging\make-icons.ps1`).
- No account needed any more for the Rust engine's single player; preparation accepts an owned
  copy attested by the official launcher (an installed Java Edition version).

## [0.2.0] — 2026-11-25

### Added

- **Horizon engine: native Rust Minecraft, no JVM while playing** (docs/horizon.md).
  - Horizon instances (Play › New instance › Engine), "Horizon · Native Rust" badge; Java
    instances keep "Java Edition · JVM".
  - Builds: import of a folder compiled from source; builds published on GitHub with SHA-256
    verification against `SHA256SUMS` (the repository currently cannot be found, and the error
    says so clearly).
  - One-time preparation of the assets from your copy of Minecraft 26.3 (official launcher, or
    Mojang for a Microsoft account), JSON and libraries pinned by Horizon downloaded from Mojang and
    verified, server jar, Mojang's Java 25; live progress.
  - Launch through Horizon's launch API: Microsoft session on standard input, or Horizon's
    accountless single-player mode (`--developer-single-player`) for an offline profile on a
    developer build. Only the options announced by `--launch-api` are passed.
  - Mods: `.hmod` listed as "Native Rust mod", `.jar` in a Horizon instance "needs a port".
- `horizon-build\build.ps1` script: builds Horizon (commit `09a272d`) with pinned and verified
  WinLibs gcc and JDK 25, then assembles an importable game folder.
- `util::read_json` accepts UTF-8 files with a BOM (written by PowerShell).

### Verified

- Horizon built from source on this machine (i3-10110U, 8 GB): `horizon-official` (225 MB) and
  `horizon-prepare`.
- Real test `crates/core/examples/horizon_smoke.rs`: build import, full preparation by YOUlauncher
  (Mojang's data generator, sounds, ~20 min the first time), `horizon-client` started in single
  player without an account: "Minecraft Rust Edition" title screen, **no Java process while
  playing**, 525 MB of RAM, still running after 45 s.
- The test prepares from Minecraft 26.3 installed by YOUlauncher (this machine's official
  launcher does not have 26.3); in the application, this path is reserved for Microsoft accounts.

### Limitations

- No servers or LAN in accountless mode (Horizon's rule); Microsoft account required.
- Horizon's online mod catalogue is no longer reachable (repository gone).

## [0.1.0] — 2026-11-21

First working prototype.

### Added

- Rust workspace: `youlauncher-core` (engine) and `youlauncher` (egui interface,
  `YOUlauncher.exe`). Builds with the Rust GNU toolchain alone, without Visual Studio or Python.
- Dark futuristic interface in French: animated sidebar (10 pages), top bar (active account with
  skin head, notifications, downloads in progress, version), transitions, home-made vector icons,
  system fonts (Segoe UI).
- Official version manifest (offline copy), release / snapshot / historical filters.
- Verified installation (size + SHA-1): version JSON, client, libraries, natives, assets
  (including the "virtual" and "resources" formats of old versions), Mojang's log4j
  configuration.
- Parallel download engine (adjustable), reuse of shared files, automatic retries (3 attempts),
  pause / resume, resume after closing, history.
- Java: detection (JAVA_HOME, PATH, usual folders, official launcher runtimes), choice per
  version, download of Mojang's runtimes.
- Independent Vanilla, Fabric, Quilt instances: creation, editing (memory, JVM, resolution,
  Java), duplication, .zip export / import, repair, deletion to the Recycle Bin.
- Real JVM launch: modern and legacy arguments, rules, multiplayer Quick Play, live log (token
  hidden), play time.
- Microsoft accounts (official device code, Xbox Live, XSTS, profile, skin, refresh, multiple
  accounts, tokens in Credential Manager) and flagged offline profiles.
- Modrinth mods: search, installation with required dependencies, incompatibilities,
  enable / disable, updates, Java / incompatible classification.
- `.mrpack` modpacks: import (allowed sources, paths checked), export, Modrinth installation.
- Servers: list, favourites, Server List Ping (players, version, MOTD, icon, latency), Join.
- Worlds: reading `level.dat` (NBT), zip backup outside the instance, restore without
  overwriting, duplication, export, import; screenshot gallery.
- Home: PLAY, statistics, quick access, favourite servers, Mojang news, background of your choice.
- Full settings, portable version (`portable.txt`), `packaging/make-portable.ps1` script.
- Documentation: architecture, Horizon analysis, Microsoft sign-in, building, guide.

- `--page <name>` option to open the launcher on a page (`jouer`, `mods`, `parametres`…).
- Readable game log: log4j XML events become `[LEVEL] message` lines.

### Verified

- 16 engine unit tests (dangerous paths, rules, Maven, NBT, ping, offline UUID…).
- Real end-to-end test (`crates/core/examples/smoke.rs`) with an offline profile: installation
  from Mojang then startup up to LWJGL initialisation of **1.20.1 vanilla** (Mojang's Java 17
  downloaded), **1.20.1 Fabric** and **1.8.9** (LWJGL 2 natives, Mojang's Java 8, legacy
  arguments).
- Interface: all 10 pages displayed, live Modrinth search and Mojang news.

### Known limitations

- Microsoft sign-in not tested end to end for lack of an approved client ID (code follows the
  documented official flow; see docs/microsoft-auth.md).

- Forge, NeoForge, Horizon engine, translation, installer, automatic updates: planned.
- Microsoft sign-in needs an Azure client ID approved by Mojang (docs/microsoft-auth.md).
- CurseForge not integrated (its API's terms).
