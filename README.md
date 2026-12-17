<div align="center">

# YOUlauncher

**A Minecraft launcher written in Rust, with its own Minecraft engine written in Rust — on PC and on Nintendo Switch.**

![Version](https://img.shields.io/badge/Windows-1.0.3-8b5cf6?logo=windows)
![Switch](https://img.shields.io/badge/Switch-1.0.2-e60012?logo=nintendoswitch)
![Rust](https://img.shields.io/badge/made%20with-Rust-dea584?logo=rust)
![Android](https://img.shields.io/badge/Android-80%20%25-3ddc84?logo=android)

🌌 **Website / Site : [b-loom.github.io/YOUlauncher](https://b-loom.github.io/YOUlauncher/)**

**[English](#english)** · **[Français](#français)**

</div>

---

<a id="english"></a>

## 🇬🇧 English

YOUlauncher plays **Minecraft 26.3 rewritten in Rust** (the Horizon engine): the game runs natively,
**without the Java virtual machine**, on **Windows** and on a **Nintendo Switch** (homebrew).
Native interface (egui), asynchronous core (Tokio): no Electron, no web page, no Python.

> [!IMPORTANT]
> **You must own Minecraft: Java Edition.** YOUlauncher ships **no Mojang file** (textures, sounds,
> game data): the Rust engine builds them from **your own copy** of the game. Without the game
> bought on your Microsoft account, you cannot play the Rust version, neither on PC nor on Switch.

> **YOUlauncher 1.0.3 (Windows) and YOUlauncher 1.0.2 for Nintendo Switch** — the launcher is
> redesigned, and Minecraft Java now runs on the Switch, with its own launcher, servers, worlds and
> resource packs shared with the PC.

> [!NOTE]
> **A big update is on the way, for Windows, Nintendo Switch and Android together.** It will bring
> new features and fixes on all three, and the very first Android version (1.0.0).

### A word from Bloom

> Hello! I'm Bloom. I created this project first because there was no Minecraft Java on the
> Switch, and then because it was a dream I had always wanted to make come true: playing Minecraft
> Java on my Switch. And here it is! A huge thank you to **Horizon** and to **Claude** (Anthropic's
> AI): without them, this project would never have existed. Thank you from the bottom of my heart
> for helping me make a dream I have had since I was little come true.

### Progress

**🖥️ Windows (PC)** — ✅ available: YOUlauncher 1.0.3

<img src="assets/readme/progress-windows.svg" width="460" alt="Windows: 100 %">

**🎮 Nintendo Switch** — ✅ available: YOUlauncher 1.0.2 for Switch (homebrew, Atmosphère)

<img src="assets/readme/progress-switch-2026-12-13.svg" width="460" alt="Nintendo Switch: 100 %">

**📱 Android** — 🛠️ almost there: started on 15/12/2026, it already runs on a phone (launcher, worlds,
servers, touch controls). Not available yet: it will come out as **1.0.0** with the next big update.

<img src="assets/readme/progress-android-2026-12-17.svg" width="460" alt="Android: 80 %">

**🐧 Linux** — ❔ planned, still to be confirmed

<img src="assets/readme/progress-linux.svg" width="460" alt="Linux: to be confirmed">

### Screenshots

**🖥️ PC (Windows)**

<table>
<tr>
<td width="50%"><img src="assets/screenshots/pc-1-launcher-home.webp" alt="Launcher home page on PC"></td>
<td width="50%"><img src="assets/screenshots/pc-2-launcher-play.png" alt="Play page with the Rust instances"></td>
</tr>
<tr>
<td width="50%"><img src="assets/screenshots/pc-3-title.webp" alt="Title screen of the Rust 26.3 engine on PC"></td>
<td width="50%"><img src="assets/screenshots/pc-4-world.webp" alt="A world in the Rust 26.3 engine on PC, 107 fps"></td>
</tr>
</table>

**🎮 Nintendo Switch**

<table>
<tr>
<td width="50%"><img src="assets/screenshots/switch-1-title.webp" alt="Title screen on the Switch"></td>
<td width="50%"><img src="assets/screenshots/switch-2-world.webp" alt="A LAN world on the Switch, with a PC player"></td>
</tr>
<tr>
<td width="50%"><img src="assets/screenshots/switch-3-hypixel.webp" alt="Hypixel on the Switch"></td>
<td width="50%"><img src="assets/screenshots/switch-4-launcher.png" alt="The YOUlauncher launcher on the Switch"></td>
</tr>
</table>

---

## 🖥️ PC (Windows)

### Versions

| Version | Released | Minecraft supported | Download | Status |
|:--|:--|:--|:--|:--|
| **YOUlauncher 1.0.3** | 15/12/2026 | Rust engine **26.3** (new Horizon) · servers 1.20.2 → 26.3 and 1.8.9 · official versions with Fabric, Quilt, Forge, NeoForge | 🟢 Available | 💜 **Latest** |
| **YOUlauncher 1.0.2** | 13/12/2026 | Rust engine **26.3** · servers 1.20.2 → 26.3 and 1.8.9 · official versions with Fabric, Quilt, Forge, NeoForge | 🟢 Available | 🟡 Update recommended (can wait) |
| **YOUlauncher 1.0.1** | 04/12/2026 | Rust engine **26.3** · servers 1.20.2 → 26.3 and 1.8.9 | 🟢 Available | 🔴 Update required |
| **YOUlauncher 1.0.0** | 30/11/2026 | Rust engine **26.3** · servers 1.20.2 → 26.3 and 1.8.9 · Vanilla, Fabric, Quilt | ⚪ Not available | 🔴 Update required |
| **YOUlauncher 0.1.0 → 0.9.0** | 21/11 → 30/11/2026 | Rust engine **26.3** (development versions) | ⚪ Not available | 🔴 Update required |

💜 latest version · 🟡 still works, update when you want · 🔴 no longer supported: update now.
YOUlauncher offers the update itself at its next start.

### Download and install

1. Open the **[Releases](../../releases/latest)** page.
2. Take **`YOUlauncher-setup-1.0.3.exe`** (installer) or **`YOUlauncher-portable-1.0.3.zip`**
   (portable: everything stays in its folder, a USB stick works too).
3. Windows 10 or 11, 64-bit.

**Already have YOUlauncher?** When a new version is out, **YOUlauncher shows a window at startup**
to download and install it in one click. Please install it: older versions are no longer fixed.

### Before playing the Rust 26.3 engine

1. In the **official Minecraft Launcher**, launch **Minecraft 26.3 once** with the account that
   owns the game, then close it.
2. In YOUlauncher, create a **Rust 26.3** instance (Play › New instance) and play. The first launch
   prepares the game's resources from your copy (2 to 5 minutes); the next ones start right away.

### Add your account

- **Microsoft account (premium)**, for online servers (Hypixel…) and your real skin. Signing in
  directly inside YOUlauncher needs an application approved by Mojang, which YOUlauncher does not
  have yet, so it goes through the **official launcher**:
  1. Close the official Minecraft Launcher.
  2. In YOUlauncher: **Accounts › Your official launcher account › Add to the official launcher**.
  3. Open the official launcher, pick the **YOUlauncher Rust 26.3** installation and click **Play**.

  The official launcher signs you in as usual and hands your session to the Rust engine. Your
  password and tokens never go through YOUlauncher.
- **Offline profile** (Accounts › Offline profile): single player, LAN and the servers that accept
  offline players. You can give it your own skin; only you see it.

### Resource packs

In the game: **Options › Resource Packs › Open Pack Folder**, drop the pack's `.zip` in it, then
turn it on in the list. Servers with their own pack (evolucraft…) load it by themselves.

### Mods

- **Horizon mods (`.hmod`)**: the **Mods** page shows Horizon's catalogue and installs a mod in one
  click into the chosen Rust instance.
- **Official versions with Fabric, Quilt, Forge or NeoForge**: the **Official versions** page lists
  the versions of your Minecraft folder and adds a mod loader; mods and modpacks come from
  [Modrinth](https://modrinth.com).

### Features

- **Minecraft 26.3 in Rust** (Horizon engine), without the JVM.
- **Servers from 1.20.2 to 26.3, and 1.8.9**: Options › YOUlauncher Options › YOUlauncher › Server
  version (or Auto), like ViaFabricPlus.
- **Homes** in single player (`/sethome`, `/home`, `/homelist`, `/delhome`), **`/spec`** without
  cheats, **Twitch chat in game**, **zoom**, **windowed fullscreen**.
- **Light or dark theme**, verified downloads, automatic Java, independent instances, servers,
  worlds, screenshots, backups.
- **The Switch** from the PC (Accounts › Nintendo Switch): send your session, resource packs and
  worlds to the console, and get your Switch worlds back.
- **Language**: follows Windows (French or English), or chosen in Settings.

---

## 🎮 Nintendo Switch

YOUlauncher for Switch is a **homebrew**: it needs a Switch that runs **custom firmware
(Atmosphère)**. It runs the same Rust 26.3 engine as on PC, with its own launcher.

> [!WARNING]
> Play on an **emuMMC** and **block Nintendo's servers** on it (Atmosphère's hosts file or 90DNS)
> before going online: a console that reaches Nintendo with homebrew can be **banned**. Modifying
> your console is at your own risk.

### Versions

| Version | Released | Minecraft supported | Download | Status |
|:--|:--|:--|:--|:--|
| **YOUlauncher 1.0.2 for Switch** | 15/12/2026 | Rust engine **26.3** (new Horizon) · servers 1.20.2 → 26.3 and 1.8.9 (Hypixel, Pika…) | 🟢 Available | 💜 **Latest** |
| **YOUlauncher 1.0.1 for Switch** | 13/12/2026 | Rust engine **26.3** · servers 1.20.2 → 26.3 and 1.8.9 (Hypixel, Pika…) | 🟢 Available | 🟡 Update recommended (can wait) |
| **YOUlauncher 1.0.0 for Switch** | 13/12/2026 | Rust engine **26.3** · servers 1.20.2 → 26.3 and 1.8.9 (Hypixel, Pika…) | ⚪ Not available (replaced by 1.0.1) | 🔴 Update required |

On the Switch: **Settings › Check for an update** installs the latest version.

### What you need

- A Switch with **Atmosphère** and the **Homebrew Menu** (hbmenu). Tested on **firmware 23.0.1**
  with **Atmosphère 1.12.3**.
- **Minecraft: Java Edition** on your account, and a **Windows PC** with YOUlauncher 1.0.3: the
  game's resources are prepared on the PC, from your copy.
- The Switch and the PC on the **same Wi-Fi** (for the account, the packs and the worlds).

### Install

1. On the PC, play the **Rust 26.3** instance once (see *Before playing* above): YOUlauncher
   prepares the resources in `%APPDATA%\YOUlauncher\horizon\resources\<version>\`.
2. Copy **the content** of that folder to the SD card, in `sdmc:/switch/YOUlauncher/resources/`
   (it must contain `horizon-resources.json`). Copy **everything**, `horizon-data.bin` included:
   with it, the game loads in about 30 s; without it, the first start reads every file one by one
   and stays several minutes on a black screen (do not turn the console off).
3. Download **`YOUlauncher-Horizon-1.0.2.nro`** from the **[Releases](../../releases/latest)** page,
   rename it **`YOUlauncher-Horizon.nro`** and put it in `sdmc:/switch/YOUlauncher/`.
4. Start the Homebrew Menu **by holding R while launching a game** (application mode, the game needs
   all its memory: not from the Album), then open **YOUlauncher**.
5. At its first start, the Switch checks that Minecraft Java Edition is on your PC: on the PC, open
   **Accounts › Nintendo Switch**, type the address and the code the Switch shows, then **Send to
   the Switch**.

### Add your account

- **Microsoft account**: on the PC, launch « YOUlauncher Rust 26.3 » once from the official
  launcher (YOUlauncher keeps the session, about 24 h). On the Switch, open **Accounts › Receive the
  session from the PC**; on the PC, **Accounts › Nintendo Switch**, type the address and the code,
  **Send to the Switch**.
- **Offline**: choose it in the Switch's **Accounts** page (single player, LAN, servers that accept
  offline players). You can switch between both without signing out.

### Resource packs and worlds

On the Switch, open **Screenshots and worlds › Exchange with the PC** (or, in the game, **Open Pack
Folder**): it shows an address and a code. On the PC, in **Accounts › Nintendo Switch**, type them,
then **Send packs…**, **Send a world…** or **Get a world…**. A % is shown on both sides. In the
game, open **Options › Resource Packs** again to turn the pack on.

### Mods

Not on the Switch for now: the console cannot load native mods (`.dll`) and cannot compile wasm mods
while the game runs. Resource packs work.

### Controls

| Controller | In game | In menus |
|---|---|---|
| Left stick | move | move the cursor |
| Right stick | look | scroll |
| ZR | break, hit | left click |
| ZL | place, use | right click |
| A | jump | left click |
| B | sneak | back |
| X | inventory | Shift |
| Y | drop the item | right click |
| L / R | previous / next item | |
| Left stick click | sprint | |
| Right stick click | change view (F5) | |
| + | pause | back |

The touch screen works as a mouse; a USB keyboard and mouse work too.

### Updates

The Switch looks for new versions itself: **Settings › Check for an update**. It downloads the new
`.nro` from this page and starts it next time. A new version is also announced on the launcher's
home page. Please install it: older versions are no longer fixed.

### Known issues

- **A black screen while the game loads is normal.** The screen can stay black for a while:
  **wait**, the game is loading. Do not turn the console off. Without `horizon-data.bin` in the
  resources, the first start can take several minutes.
- **Controllers not detected right away?** Sometimes the Joy-Con or the controller are not
  recognised as soon as the game starts: **wait a moment**, they are detected after a short while.
- On some **1.21.8 servers** (Hypixel, Pika), picking up items, clicking NPCs and some chunks
  loading can still fail.
- Tested on **firmware 23.0.1** with **Atmosphère 1.12.3**.

These issues will most likely be fixed, together with Horizon's newest versions, in the same
update as the Android version.
- The game's resources are prepared on a PC (the Switch cannot run Mojang's Java tools).
- No mods on the Switch yet.

---

## 🐞 Found a bug?

Please tell us on GitHub: **[open an issue](../../issues/new)**, with what you did, what happened,
your version (Windows 1.0.3 / Switch 1.0.2) and a screenshot if you can. **Never post** your
password, your tokens or your console's keys.

> [!CAUTION]
> **Use YOUlauncher at your own risk.** The author is **not responsible** for bans (on servers,
> on Nintendo's network or anywhere else), crashes, lost worlds or data, or any other problem caused
> by YOUlauncher. The software is provided "as is", without any warranty (see the licences).

### Credits

YOUlauncher stands on the work of these projects. Thank you to their authors.

| Project | What YOUlauncher uses | Licence |
| --- | --- | --- |
| [Horizon](https://gitlab.com/horizon-rust/horizon) — Ludovic Marie and the Horizon team | The Minecraft 26.3 engine rewritten in Rust (`engine/`), modified by YOUlauncher | LGPL-3.0-or-later |
| [Lciarallo/horizon-nx](https://github.com/Lciarallo/horizon-nx) | The Switch sound backend of cpal, the idea of sending files over FTP | GPL-3.0 |
| [KoHaku743/horizon-nx](https://github.com/KoHaku743/horizon-nx) (Horizon NX) | When to boost the CPU while loading, the distance limits measured on a console | LGPL-3.0 |
| [OverkillLabs3/horizon-nx2](https://github.com/OverkillLabs3/horizon-nx2) | Faster resizing of animated sprites | LGPL-3.0 |
| [devkitPro](https://devkitpro.org) — devkitA64, libnx, switch-mesa, switch-tools | Building the Switch homebrew, the Switch system library, OpenGL ES | ISC / MIT / GPL tools |
| [egui / eframe](https://github.com/emilk/egui), [Tokio](https://tokio.rs), [reqwest](https://github.com/seanmonstar/reqwest), [wgpu](https://wgpu.rs), [cpal](https://github.com/RustAudio/cpal) and every crate in `Cargo.lock` | Interface, async core, network, rendering, sound | MIT / Apache-2.0 |
| [Modrinth](https://modrinth.com) | Mods and modpacks API | — |
| [Claude](https://claude.ai) (Anthropic) | Helped write and test the code of this project | — |

YOUlauncher is not affiliated with or endorsed by these projects.

### Building

- Launcher: `cargo build --release` → `target\release\YOUlauncher.exe`.
- Rust engine: `packaging\build-engine.ps1` (about 1 hour the first time).
- Portable version and installer: `packaging\make-portable.ps1`, `packaging\release.ps1`.
- Switch homebrew: `switch\build.ps1` (devkitPro and Rust nightly, see [switch/README.md](switch/README.md)).

### Licence

- `crates/` (the launcher): MIT, see [LICENSE](LICENSE).
- `engine/` (the engine, derived from Horizon): LGPL-3.0-or-later, see `engine/LICENSE`.
- `switch/` (the Switch homebrew): it contains GPL-3.0 code (Lciarallo/horizon-nx), so the `.nro`
  is distributed under GPL-3.0, with its sources in this repository.

Minecraft is a trademark of Mojang AB and Microsoft. Nintendo Switch is a trademark of Nintendo.
YOUlauncher is not affiliated with or endorsed by Mojang, Microsoft or Nintendo, and ships no game
file: they come from your own copy.

---

<a id="français"></a>

## 🇫🇷 Français

YOUlauncher fait jouer à **Minecraft 26.3 réécrit en Rust** (le moteur Horizon) : le jeu tourne
nativement, **sans la machine virtuelle Java**, sur **Windows** et sur une **Nintendo Switch**
(homebrew). Interface native (egui), cœur asynchrone (Tokio) : pas d'Electron, pas de page web, pas
de Python.

> [!IMPORTANT]
> **Il faut posséder Minecraft: Java Edition.** YOUlauncher ne contient **aucun fichier de Mojang**
> (textures, sons, données du jeu) : le moteur Rust les fabrique à partir de **ta propre copie** du
> jeu. Sans le jeu acheté sur ton compte Microsoft, il est impossible de jouer à la version Rust, ni
> sur PC ni sur Switch.

> **YOUlauncher 1.0.3 (Windows) et YOUlauncher 1.0.2 pour Nintendo Switch** — le launcher est
> refait, et Minecraft Java tourne maintenant sur la Switch, avec son propre launcher, les serveurs,
> les mondes et les packs de ressources partagés avec le PC.

> [!NOTE]
> **Une grosse mise à jour arrive, pour Windows, la Nintendo Switch et Android en même temps.** Elle
> apportera des nouveautés et des corrections sur les trois, et la toute première version Android (1.0.0).

### Le mot de Bloom

> Bonjour ! Je suis Bloom. J'ai voulu créer ce projet d'abord parce qu'il n'existait pas de
> Minecraft Java sur Switch, et ensuite parce que c'est un rêve que j'ai toujours voulu réaliser :
> jouer à Minecraft Java sur ma Switch. Et voilà, ce projet est né ! Un immense merci à **Horizon**
> et à **Claude** (l'IA d'Anthropic) : sans eux, ce projet n'aurait jamais vu le jour. Merci du fond
> du cœur de m'avoir aidé à réaliser un rêve que j'ai depuis tout petit.

### Avancement

**🖥️ Windows (PC)** — ✅ disponible : YOUlauncher 1.0.3

<img src="assets/readme/progress-windows.svg" width="460" alt="Windows : 100 %">

**🎮 Nintendo Switch** — ✅ disponible : YOUlauncher 1.0.2 pour Switch (homebrew, Atmosphère)

<img src="assets/readme/progress-switch-2026-12-13.svg" width="460" alt="Nintendo Switch : 100 %">

**📱 Android** — 🛠️ presque fini : commencé le 15/12/2026, il tourne déjà sur un téléphone (launcher,
mondes, serveurs, commandes tactiles). Pas encore disponible : il sortira en **1.0.0** avec la prochaine
grosse mise à jour.

<img src="assets/readme/progress-android-2026-12-17.svg" width="460" alt="Android : 80 %">

**🐧 Linux** — ❔ prévu, reste à confirmer

<img src="assets/readme/progress-linux.svg" width="460" alt="Linux : à confirmer">

### Captures d'écran

**🖥️ PC (Windows)**

<table>
<tr>
<td width="50%"><img src="assets/screenshots/pc-1-launcher-home.webp" alt="Accueil du launcher sur PC"></td>
<td width="50%"><img src="assets/screenshots/pc-2-launcher-play.png" alt="Page Jouer avec les instances Rust"></td>
</tr>
<tr>
<td width="50%"><img src="assets/screenshots/pc-3-title.webp" alt="Écran titre du moteur Rust 26.3 sur PC"></td>
<td width="50%"><img src="assets/screenshots/pc-4-world.webp" alt="Un monde dans le moteur Rust 26.3 sur PC, 107 images/s"></td>
</tr>
</table>

**🎮 Nintendo Switch**

<table>
<tr>
<td width="50%"><img src="assets/screenshots/switch-1-title.webp" alt="Écran titre sur la Switch"></td>
<td width="50%"><img src="assets/screenshots/switch-2-world.webp" alt="Un monde en LAN sur la Switch, avec un joueur du PC"></td>
</tr>
<tr>
<td width="50%"><img src="assets/screenshots/switch-3-hypixel.webp" alt="Hypixel sur la Switch"></td>
<td width="50%"><img src="assets/screenshots/switch-4-launcher.png" alt="Le launcher YOUlauncher sur la Switch"></td>
</tr>
</table>

---

## 🖥️ PC (Windows)

### Versions

| Version | Sortie | Minecraft supporté | Téléchargement | Statut |
|:--|:--|:--|:--|:--|
| **YOUlauncher 1.0.3** | 15/12/2026 | Moteur Rust **26.3** (nouvel Horizon) · serveurs 1.20.2 → 26.3 et 1.8.9 · versions officielles avec Fabric, Quilt, Forge, NeoForge | 🟢 Disponible | 💜 **Dernière** |
| **YOUlauncher 1.0.2** | 13/12/2026 | Moteur Rust **26.3** · serveurs 1.20.2 → 26.3 et 1.8.9 · versions officielles avec Fabric, Quilt, Forge, NeoForge | 🟢 Disponible | 🟡 Mise à jour conseillée (peut attendre) |
| **YOUlauncher 1.0.1** | 04/12/2026 | Moteur Rust **26.3** · serveurs 1.20.2 → 26.3 et 1.8.9 | 🟢 Disponible | 🔴 Mise à jour obligatoire |
| **YOUlauncher 1.0.0** | 30/11/2026 | Moteur Rust **26.3** · serveurs 1.20.2 → 26.3 et 1.8.9 · Vanilla, Fabric, Quilt | ⚪ Non disponible | 🔴 Mise à jour obligatoire |
| **YOUlauncher 0.1.0 → 0.9.0** | 21/11 → 30/11/2026 | Moteur Rust **26.3** (versions de développement) | ⚪ Non disponible | 🔴 Mise à jour obligatoire |

💜 dernière version · 🟡 marche encore, mets à jour quand tu veux · 🔴 plus supportée : mets à jour
maintenant. YOUlauncher propose lui-même la mise à jour à son prochain démarrage.

### Télécharger et installer

1. Ouvre la page **[Releases](../../releases/latest)**.
2. Prends **`YOUlauncher-setup-1.0.3.exe`** (installateur) ou **`YOUlauncher-portable-1.0.3.zip`**
   (portable : tout reste dans son dossier, ça marche aussi sur une clé USB).
3. Windows 10 ou 11, 64 bits.

**Tu as déjà YOUlauncher ?** Quand une nouvelle version sort, **YOUlauncher affiche une fenêtre au
démarrage** pour la télécharger et l'installer en un clic. Installe-la : les anciennes versions ne
sont plus corrigées.

### Avant de jouer au moteur Rust 26.3

1. Dans le **launcher officiel de Minecraft**, lance **la 26.3 une fois** avec le compte qui
   possède le jeu, puis ferme-la.
2. Dans YOUlauncher, crée une instance **Rust 26.3** (Jouer › Nouvelle instance) et joue. Le premier
   lancement prépare les ressources du jeu à partir de ta copie (2 à 5 minutes) ; les suivants
   démarrent tout de suite.

### Ajouter ton compte

- **Compte Microsoft (premium)**, pour les serveurs en ligne (Hypixel…) et ton vrai skin. Se
  connecter directement dans YOUlauncher demande une application approuvée par Mojang, que
  YOUlauncher n'a pas encore : on passe donc par le **launcher officiel** :
  1. Ferme le launcher officiel de Minecraft.
  2. Dans YOUlauncher : **Comptes › Ton compte du launcher officiel › Ajouter au launcher officiel**.
  3. Ouvre le launcher officiel, choisis l'installation **YOUlauncher Rust 26.3** et clique **Jouer**.

  Le launcher officiel te connecte comme d'habitude et donne ta session au moteur Rust. Ton mot de
  passe et tes jetons ne passent jamais par YOUlauncher.
- **Profil hors ligne** (Comptes › Profil hors ligne) : solo, LAN et serveurs qui acceptent les
  joueurs hors ligne. Tu peux lui donner ton propre skin ; toi seul le vois.

### Packs de ressources

Dans le jeu : **Options › Packs de ressources › Ouvrir le dossier des packs**, dépose le `.zip` du
pack dedans, puis active-le dans la liste. Les serveurs qui ont leur propre pack (evolucraft…) le
chargent tout seuls.

### Mods

- **Mods Horizon (`.hmod`)** : la page **Mods** affiche le catalogue d'Horizon et installe un mod
  en un clic dans l'instance Rust choisie.
- **Versions officielles avec Fabric, Quilt, Forge ou NeoForge** : la page **Versions officielles**
  liste les versions de ton dossier Minecraft et y ajoute un chargeur de mods ; mods et modpacks
  viennent de [Modrinth](https://modrinth.com).

### Fonctionnalités

- **Minecraft 26.3 en Rust** (moteur Horizon), sans JVM.
- **Serveurs de 1.20.2 à 26.3, et 1.8.9** : Options › Options YOUlauncher › YOUlauncher › Version
  des serveurs (ou Auto), comme ViaFabricPlus.
- **Homes** en solo (`/sethome`, `/home`, `/homelist`, `/delhome`), **`/spec`** sans triches,
  **chat Twitch dans le jeu**, **zoom**, **plein écran fenêtré**.
- **Thème clair ou sombre**, téléchargements vérifiés, Java automatique, instances indépendantes,
  serveurs, mondes, captures, sauvegardes.
- **La Switch** depuis le PC (Comptes › Nintendo Switch) : envoie ta session, tes packs de
  ressources et tes mondes à la console, et récupère les mondes de ta Switch.
- **Langue** : suit celle de Windows (français ou anglais), ou se choisit dans Paramètres.

---

## 🎮 Nintendo Switch

YOUlauncher pour Switch est un **homebrew** : il faut une Switch avec un **firmware modifié
(Atmosphère)**. Il fait tourner le même moteur Rust 26.3 que sur PC, avec son propre launcher.

> [!WARNING]
> Joue sur une **emuMMC** et **bloque les serveurs de Nintendo** dessus (fichier hosts d'Atmosphère
> ou 90DNS) avant d'aller en ligne : une console qui contacte Nintendo avec des homebrews risque
> d'être **bannie**. Modifier ta console se fait à tes propres risques.

### Versions

| Version | Sortie | Minecraft supporté | Téléchargement | Statut |
|:--|:--|:--|:--|:--|
| **YOUlauncher 1.0.2 pour Switch** | 15/12/2026 | Moteur Rust **26.3** (nouvel Horizon) · serveurs 1.20.2 → 26.3 et 1.8.9 (Hypixel, Pika…) | 🟢 Disponible | 💜 **Dernière** |
| **YOUlauncher 1.0.1 pour Switch** | 13/12/2026 | Moteur Rust **26.3** · serveurs 1.20.2 → 26.3 et 1.8.9 (Hypixel, Pika…) | 🟢 Disponible | 🟡 Mise à jour conseillée (peut attendre) |
| **YOUlauncher 1.0.0 pour Switch** | 13/12/2026 | Moteur Rust **26.3** · serveurs 1.20.2 → 26.3 et 1.8.9 (Hypixel, Pika…) | ⚪ Non disponible (remplacée par la 1.0.1) | 🔴 Mise à jour obligatoire |

Sur la Switch : **Paramètres › Chercher une mise à jour** installe la dernière version.

### Ce qu'il faut

- Une Switch avec **Atmosphère** et le **Homebrew Menu** (hbmenu). Testé sur le **firmware 23.0.1**
  avec **Atmosphère 1.12.3**.
- **Minecraft: Java Edition** sur ton compte, et un **PC Windows** avec YOUlauncher 1.0.3 : les
  ressources du jeu sont préparées sur le PC, à partir de ta copie.
- La Switch et le PC sur le **même Wi-Fi** (pour le compte, les packs et les mondes).

### Installer

1. Sur le PC, lance une fois l'instance **Rust 26.3** (voir *Avant de jouer* plus haut) :
   YOUlauncher prépare les ressources dans `%APPDATA%\YOUlauncher\horizon\resources\<version>\`.
2. Copie **le contenu** de ce dossier sur la carte SD, dans `sdmc:/switch/YOUlauncher/resources/`
   (il doit contenir `horizon-resources.json`). Copie **tout**, `horizon-data.bin` compris :
   avec lui, le jeu se charge en 30 s environ ; sans lui, le premier lancement relit chaque fichier
   un par un et reste plusieurs minutes sur un écran noir (n'éteins pas la console).
3. Télécharge **`YOUlauncher-Horizon-1.0.2.nro`** sur la page **[Releases](../../releases/latest)**,
   renomme-le **`YOUlauncher-Horizon.nro`** et mets-le dans `sdmc:/switch/YOUlauncher/`.
4. Lance le Homebrew Menu **en maintenant R au lancement d'un jeu** (mode application : le jeu a
   besoin de toute sa mémoire ; pas depuis l'Album), puis ouvre **YOUlauncher**.
5. À son premier démarrage, la Switch vérifie que Minecraft Java Edition est sur ton PC : sur le
   PC, ouvre **Comptes › Nintendo Switch**, entre l'adresse et le code affichés par la Switch, puis
   **Envoyer à la Switch**.

### Ajouter ton compte

- **Compte Microsoft** : sur le PC, lance une fois « YOUlauncher Rust 26.3 » depuis le launcher
  officiel (YOUlauncher garde la session, environ 24 h). Sur la Switch, ouvre **Comptes › Recevoir la
  session du PC** ; sur le PC, **Comptes › Nintendo Switch**, entre l'adresse et le code, puis
  **Envoyer à la Switch**.
- **Hors ligne** : choisis-le dans la page **Comptes** de la Switch (solo, LAN, serveurs qui acceptent
  les joueurs hors ligne). Tu passes de l'un à l'autre sans te déconnecter.

### Packs de ressources et mondes

Sur la Switch, ouvre **Captures et mondes › Échanger avec le PC** (ou, dans le jeu, **Ouvrir le
dossier des packs**) : une adresse et un code s'affichent. Sur le PC, dans **Comptes › Nintendo
Switch**, entre-les, puis **Envoyer des packs…**, **Envoyer un monde…** ou **Récupérer un monde…**.
Un % s'affiche des deux côtés. Dans le jeu, rouvre **Options › Packs de ressources** pour activer
le pack.

### Mods

Pas sur la Switch pour l'instant : la console ne peut pas charger de mods natifs (`.dll`) ni
compiler de mods wasm pendant le jeu. Les packs de ressources, eux, marchent.

### Contrôles

| Manette | En jeu | Dans les menus |
|---|---|---|
| Stick gauche | se déplacer | déplacer le curseur |
| Stick droit | regarder | faire défiler |
| ZR | casser, frapper | clic gauche |
| ZL | poser, utiliser | clic droit |
| A | sauter | clic gauche |
| B | s'accroupir | retour |
| X | inventaire | Maj |
| Y | jeter l'objet | clic droit |
| L / R | objet précédent / suivant | |
| Clic stick gauche | courir | |
| Clic stick droit | changer de vue (F5) | |
| + | pause | retour |

L'écran tactile sert de souris ; un clavier et une souris USB marchent aussi.

### Mises à jour

La Switch cherche elle-même les nouvelles versions : **Paramètres › Chercher une mise à jour**. Elle
télécharge le nouveau `.nro` depuis cette page et le lance la fois suivante. Une nouvelle version
est aussi annoncée sur l'accueil du launcher. Installe-la : les anciennes versions ne sont plus
corrigées.

### Problèmes connus

- **Un écran noir pendant le chargement, c'est normal.** L'écran peut rester noir un moment :
  **attends**, le jeu charge. N'éteins pas la console. Sans `horizon-data.bin` dans les
  ressources, le premier lancement peut prendre plusieurs minutes.
- **Les manettes ne sont pas détectées tout de suite ?** Il arrive que les Joy-Con ou la manette
  ne soient pas reconnus dès le lancement du jeu : **attends un peu**, ils sont détectés après
  un court moment.
- Sur certains **serveurs 1.21.8** (Hypixel, Pika), ramasser des objets, cliquer sur les NPC et le
  chargement de certains chunks peuvent encore échouer.
- Testé sur le **firmware 23.0.1** avec **Atmosphère 1.12.3**.

Ces problèmes seront sûrement corrigés, avec les nouvelles versions d'Horizon, dans la même mise à
jour que la version Android.
- Les ressources du jeu se préparent sur un PC (la Switch ne peut pas faire tourner les outils Java
  de Mojang).
- Pas encore de mods sur la Switch.

---

## 🐞 Un bug ?

Dis-le-nous sur GitHub : **[ouvre une issue](../../issues/new)**, avec ce que tu as fait, ce qui
s'est passé, ta version (Windows 1.0.3 / Switch 1.0.2) et une capture si tu peux. **Ne poste
jamais** ton mot de passe, tes jetons ni les clés de ta console.

> [!CAUTION]
> **Tu utilises YOUlauncher à tes propres risques.** L'auteur n'est **pas responsable** des bans
> (sur des serveurs, sur le réseau de Nintendo ou ailleurs), des crashs, des mondes ou données
> perdus, ni de tout autre problème causé par YOUlauncher. Le logiciel est fourni « tel quel », sans
> aucune garantie (voir les licences).

### Crédits

YOUlauncher repose sur le travail de ces projets. Merci à leurs auteurs.

| Projet | Ce que YOUlauncher utilise | Licence |
| --- | --- | --- |
| [Horizon](https://gitlab.com/horizon-rust/horizon) — Ludovic Marie et l'équipe Horizon | Le moteur Minecraft 26.3 réécrit en Rust (`engine/`), modifié par YOUlauncher | LGPL-3.0 ou ultérieure |
| [Lciarallo/horizon-nx](https://github.com/Lciarallo/horizon-nx) | Le moteur de son de cpal pour la Switch, l'idée de l'envoi par FTP | GPL-3.0 |
| [KoHaku743/horizon-nx](https://github.com/KoHaku743/horizon-nx) (Horizon NX) | Quand accélérer le processeur pendant les chargements, les limites de distance mesurées sur console | LGPL-3.0 |
| [OverkillLabs3/horizon-nx2](https://github.com/OverkillLabs3/horizon-nx2) | Le redimensionnement plus rapide des sprites animés | LGPL-3.0 |
| [devkitPro](https://devkitpro.org) — devkitA64, libnx, switch-mesa, switch-tools | La compilation du homebrew, la bibliothèque système de la Switch, OpenGL ES | ISC / MIT / outils GPL |
| [egui / eframe](https://github.com/emilk/egui), [Tokio](https://tokio.rs), [reqwest](https://github.com/seanmonstar/reqwest), [wgpu](https://wgpu.rs), [cpal](https://github.com/RustAudio/cpal) et toutes les crates de `Cargo.lock` | Interface, cœur asynchrone, réseau, rendu, son | MIT / Apache-2.0 |
| [Modrinth](https://modrinth.com) | API des mods et modpacks | — |
| [Claude](https://claude.ai) (Anthropic) | A aidé à écrire et tester le code de ce projet | — |

YOUlauncher n'est ni affilié à ces projets ni approuvé par eux.

### Compiler

- Launcher : `cargo build --release` → `target\release\YOUlauncher.exe`.
- Moteur Rust : `packaging\build-engine.ps1` (environ 1 h la première fois).
- Version portable et installateur : `packaging\make-portable.ps1`, `packaging\release.ps1`.
- Homebrew Switch : `switch\build.ps1` (devkitPro et Rust nightly, voir [switch/README.md](switch/README.md)).

### Licence

- `crates/` (le launcher) : MIT, voir [LICENSE](LICENSE).
- `engine/` (le moteur, dérivé d'Horizon) : LGPL-3.0 ou ultérieure, voir `engine/LICENSE`.
- `switch/` (le homebrew Switch) : il contient du code GPL-3.0 (Lciarallo/horizon-nx), le `.nro` est
  donc distribué sous GPL-3.0, avec ses sources dans ce dépôt.

Minecraft est une marque de Mojang AB et Microsoft. Nintendo Switch est une marque de Nintendo.
YOUlauncher n'est ni affilié ni approuvé par Mojang, Microsoft ou Nintendo, et ne distribue aucun
fichier du jeu : ils viennent de ta propre copie.
