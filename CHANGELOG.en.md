# Changelog

English translation of [CHANGELOG.md](CHANGELOG.md) (the French original).
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), semantic versioning.

## [1.0.4] — 2026-12-19

- **YOUlauncher comes to Android** (1.0.0): the Rust 26.3 game on your phone, with the resources
  prepared on your PC from your Minecraft.
- **Tutorial** at first start (Windows, Switch, Android): a small window in the corner that opens
  each page it talks about (playing, accounts, the Switch and the phone, updates). It opens again
  from Settings.
- **Built-in title bar** on Windows: the window has the launcher's style (drag, double click to
  maximize, edges to resize).
- **Accounts > Console and phone**: a real **Nintendo Switch** or **Android** choice, and two new
  buttons, **Send everything** (all worlds and packs of a game folder) and **Get everything** (all
  worlds of the other device), with the address and code. Each device refuses what is sent to the
  other one (Switch or Android), and the Microsoft account signed in to YOUlauncher is now sent
  directly, without the official launcher.
- **Send the resources** of the game to the Switch too, and **Open the Switch's files**: the
  Switch's game folder in File Explorer, as with a USB cable.
- **First start**: if the game's preparation looks stuck for 30 seconds, a small window explains
  that this is normal (Minecraft's resources are prepared only once).
- **Server version: 26.3** by default (instead of Auto, still available), also for those who had
  Auto saved.
- **LAN**: a world opened to LAN on the PC now shows on the Switch and Android, and the other way
  round (the PC announces and listens on all its network cards, and also broadcasts the
  announcement on each network, each card sending its own; Android keeps Wi-Fi multicast open,
  the Switch listens even without multicast).
- **Several offline names** on the Switch and Android: add, pick or remove a name.
- **LAN multiplayer**: a player with a Microsoft account who opens their world to LAN now lets
  offline players join (YOUlauncher setting, on by default).
- **World creation**: a **YOUlauncher** tab groups Homes and the `/spec` command (which can now be
  turned off for a world).
- **YOUlauncher logo** (the real logo, small) next to YOUlauncher players' names, also on the
  Switch and Android, and always next to your own name (player list, third person), even offline.
  In a LAN world, the host tells who plays with YOUlauncher: the logo shows next to their names,
  even offline (on the host too).
- **Engine update**: a rebuilt engine now replaces the old one in the data folder, even with the
  same version number, in its own folder (no second copy; prepared resources stay).
- **Easter egg**: type "badapple" on the game's main menu (Windows).
- **Empty areas on some servers** (Pika...) at a small render distance: the game builds the chunks
  around you, no longer around the centre the server announces and never moves.
- **Graphics settings with a controller**: left and right change sliders directly.
- **Empty areas on 1.21.8 servers (Pika...)**: the game keeps its own biomes instead of the
  server's, written in the old format and misread (water and ground drawn as sky).
- **Advancements and hints**: shown below the frames-per-second counter, no longer behind it.
- **Required updates**: a version can now be marked required; the launcher then asks to install it
  before playing (from this version on).

### Nintendo Switch: YOUlauncher 1.0.3

- **Fullbright** is back in Video settings, even on another player's server.
- **Credits can be left** with B, + or a touch of the screen.
- **"Open world folder"** no longer shows an error: it opens the exchange window with the PC, and
  only that world's folder also opens in the PC's File Explorer (`ftp://`). Closing the window
  ends the PC's access.
- **Game resources** received from the PC over Wi-Fi (Exchange with the PC), without taking out the
  SD card.
- **Buttons easier to touch** on the touch screen, and a touch that moves a little still counts as
  a press.
- **Minecraft news** on Home (the official patch notes), instead of the build's news.
- **Applet mode**: a screen explains how to start YOUlauncher with all the memory (hold R while
  starting a game), and starting from the Album no longer crashes.
- **Controller ready sooner**: the game's menu can be used with the controller while loading ends,
  without waiting.
- **Game menus in the PC's style** (Options in rows, check boxes).
- **Empty areas fixed** on some servers (Pika...), on 1.21.8 as on 26.3.
- **"The game is starting..."** now shows while the game gets ready.
- **LAN world** with the PC and Android, both ways.
- Several offline names, tutorial, required updates.

### Android: YOUlauncher 1.0.0

- First public version: the launcher (play, servers, worlds, accounts, settings), the Rust 26.3
  game with touch buttons, file exchange with the PC over Wi-Fi.
- **Credits can be left** with the ✕ button.
- **Full screen**: no navigation bar and no black strip around the camera any more.
- **The keyboard no longer hides** the field you type in.
- **Game menus in the PC's style** (Options in rows, check boxes).
- **No empty areas** on servers like Pika, and **LAN world** with the PC and the Switch.
- Minecraft news, several offline names, tutorial, required updates.

## [1.0.3] — 2026-12-15

- **Engine updated with Horizon's big update** (gitlab.com/horizon-rust/horizon, commit
  `5a6fe87`, close to 1,000 changes): faster rendering (less work for empty sections, better
  automatic tuning of far terrain), faster world generation, many fixes for servers, mobs, LAN
  multiplayer and mods, new controller button art. Every YOUlauncher change is kept.
- Recommended update for everyone; **required for 1.0.1 and older versions**.

### Nintendo Switch: YOUlauncher 1.0.2

- **The same up-to-date Horizon engine** as on PC, with its fixes and faster rendering.
- Tested on **firmware 23.0.1** with **Atmosphère 1.12.3**.
- Recommended update (1.0.1 can wait).

**Good to know**

- **A black screen while the game loads is normal**: wait, the game is loading. Do not turn the
  console off.
- **Controllers not detected right away?** Wait a moment, they are detected after a short while.
- These issues, and those of some 1.21.8 servers (Hypixel, Pika), will most likely be fixed,
  together with Horizon's newest versions, in the same update as the Android version.

## [1.0.2] — 2026-12-13

### Nintendo Switch: YOUlauncher 1.0.1

- **First start in 30 s**: the `horizon-data.bin` copied from the PC with the resources works
  directly on the Switch (it used to refuse it and read the 23,000 files one by one: several
  minutes on a black screen).
- **A message** during a long first loading (without `horizon-data.bin`): do not turn the
  console off.
- **The “The game is starting…” screen stays until the game shows** (it used to vanish after a
  second, leaving a black screen while the shaders were prepared). A black screen at start anyway:
  wait, the game is loading.
- **The new logo** in the Homebrew Menu.

### Nintendo Switch: YOUlauncher 1.0.0

First public version of YOUlauncher for Nintendo Switch, to download with this release
(`YOUlauncher-Horizon-1.0.0.nro`). It is a homebrew: you need a Switch running Atmosphère, and
**Minecraft: Java Edition on your account** (the game's resources are prepared on the PC, from your
copy). How to install it: see the README.

- **Minecraft Java on the Switch**: the Horizon engine (Minecraft 26.3 rewritten in Rust) runs on
  the console, with sound, the controller and the touch screen.
- **The YOUlauncher launcher on the Switch**, before the game, like on PC: Play, Servers,
  Screenshots and worlds, Accounts and Settings, in the console's language (French, English,
  Spanish, German, Italian, Portuguese).
- **Servers**: with the Microsoft session sent by the PC, or offline, chosen in the Accounts page
  without signing out. Servers with a big resource pack load it.
- **Up to 60 frames per second**, handheld and on the TV, with three qualities: Smooth, Balanced,
  Sharp picture.
- **Worlds and resource packs** exchanged between the PC and the Switch over Wi-Fi, with a code and
  a % on both sides.
- **Worlds, servers and settings kept** at every update.
- **Updates from the Switch**: Settings › Check for an update.
- Still to fix: on some 1.21.8 servers (Hypixel, Pika), picking up items, clicking NPCs and some
  chunks loading can fail.

### Windows: added

- **Redesigned launcher**: icon bar on the left, a home page with a large banner, a big Play
  button and the instance picker, news as cards. **Light or dark theme** (Settings › Appearance),
  applied at once.
- **New logo**, also on the executable, the desktop shortcut and the Start menu (the shortcut had
  none).
- **First-launch settings**: on its first start, YOUlauncher asks for the theme, the official
  launcher's Minecraft folder, whether to add Horizon 26.3 to it automatically, the language, the
  notifications and the animations. Open them again in Settings › Official launcher.
- **Official versions page**: the versions already downloaded in your Minecraft folder, with
  **Fabric, Quilt, Forge or NeoForge** to add to a complete vanilla version. Fabric and Quilt add
  their profile; Forge and NeoForge download and run their official installer. The installation
  appears in the official launcher, which starts the game with your account. A new version is
  always downloaded by the official launcher (it checks that you own the game): a button opens
  it.
- **Horizon mods in the launcher**: the Mods page shows Horizon's catalogue of `.hmod` mods (the
  one the game downloaded and verified) and installs them in the instance, each file checked
  against its SHA-256.
- **"Long installation" window**: the first install of the Rust 26.3 engine (and the preparation
  of its resources on the first launch) warns that it takes a while.
- Settings: theme, Minecraft folder, adding Horizon 26.3 to the official launcher automatically.
- **Rust engine installed on its own**: it ships beside the executable (`engine\`) and YOUlauncher
  installs it into its data folder at start, wherever that is. Rust 26.3 instances of an older
  YOUlauncher engine move to the new one. No more "Import the Rust engine…".
- **What's new after each update**: on a new version's first start, a window shows what changed
  (this section of the CHANGELOG, in French or English).
- **Worlds, servers and settings kept at each update**: the installer updates in place without
  touching the data; a new portable copy takes over the previous one's, and its Rust 26.3
  instances move to the bundled engine (before, they looked for the old one, left in the other
  copy).
- **Accounts > Nintendo Switch**: sends the Switch, over the Wi-Fi, the Microsoft session the
  official launcher gives "YOUlauncher Rust 26.3" (kept in Windows' Credential Manager, valid for
  about 24 h): online servers on the Switch. At the Switch's first start it also sends the proof
  that Minecraft Java Edition is on the PC (the versions the official launcher downloaded and its
  Minecraft profile), without adding an account, and the player's skin for their head in the
  Switch launcher.
- **Account skin heads**: the left bar and Accounts show the skin's head: a Microsoft account's,
  an offline profile's chosen skin, else the skin of the Minecraft account with that name.

### Fixed

- Engine 26.3: in single player, the integrated server no longer imposes a timeout on its own
  player, like vanilla. On a slow machine, entering the world ended with "Connection lost: end of
  stream".
- 1.21.8 servers: items with entity data (Hypixel) no longer break reading the inventory.
- `/twitch` answered "unknown command".
- The in-game mod catalogue (Horizon's signed registry) gave a 404 error.
- Resource packs of servers on a version other than 26.3 (Evolucraft…): custom items showed as
  their base item. Packs made before 1.21.4 pick their models by `custom_model_data` in
  `models/item/*.json` (`overrides`), which 26.3 no longer reads; the engine now converts them
  into an item definition.
- Light theme: bold text was white on white; the ✓ and ▾ symbols showed as boxes.

### Changed

- Engine: animated sprites are resized about 12 times faster (same result), idea from
  OverkillLabs3/horizon-nx2.
- Engine updated to the latest Horizon (gitlab.com/horizon-rust/horizon, commit `7fc2a3d`).
- Controllers: the game logs the name, the ids and the mapping of each connected controller, and
  the buttons it does not recognise (to fix PS5 controllers that are not recognised).

### Removed

- **PommeMC, RustCraft, Leafish and YOUlauncher 1.8.9**: YOUlauncher focuses on the Rust 26.3
  engine (Horizon). The folders of instances already created stay on the disk.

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
