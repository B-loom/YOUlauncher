<div align="center">

# YOUlauncher

**A Minecraft launcher written in Rust, with its own Minecraft engine written in Rust.**

![Version](https://img.shields.io/badge/version-1.0.1-8b5cf6)
![Rust](https://img.shields.io/badge/made%20with-Rust-dea584?logo=rust)
![Windows](https://img.shields.io/badge/Windows-available-0078d4?logo=windows)
![Switch](https://img.shields.io/badge/Switch-coming%20soon-e60012?logo=nintendoswitch)
![Android](https://img.shields.io/badge/Android-coming%20soon-3ddc84?logo=android)

🌌 **Website / Site : [b-loom.github.io/YOUlauncher](https://b-loom.github.io/YOUlauncher/)**

**[English](#english)** · **[Français](#français)**

</div>

---

<a id="english"></a>

## 🇬🇧 English

YOUlauncher plays **Minecraft 26.3 rewritten in Rust**: the game runs natively, **without the Java
virtual machine**. It also launches other Rust Minecraft clients (in beta). Official Minecraft: Java
Edition versions are not offered: play them with Mojang's official launcher and your account. Native interface (egui), asynchronous core (Tokio): no
Electron, no web page, no Python.

> **YOUlauncher 1.0.1** — Minecraft: Java Edition versions removed (1.0.0 is withdrawn). The launcher will keep getting better: more
> settings, a full English interface, more Rust versions. **The Nintendo Switch and Android versions
> are coming very soon.**

### Progress

**🖥️ Windows (PC)** — ✅ available now, in this repository

<img src="assets/readme/progress-windows.svg" width="460" alt="Windows: 100 %">

**🎮 Nintendo Switch** — 🚧 separate project, **90 % → 95 %** (updated 12/12/2026): a homebrew (Atmosphère) that runs the Rust 26.3 engine on a real console

- the game runs smoothly: no freeze, the controller works, back to the HOME menu without an error;
- **the YOUlauncher launcher on the Switch**, before the game;
- **TV mode (dock)** works, up to 60 frames per second, with a sharper picture;
- **servers**: with the PC's Microsoft session or offline, chosen in the Account page without
  signing out; servers with a big resource pack (evolucraft) load it;
- **worlds and resource packs between the PC and the Switch** over the Wi-Fi, with a % on both sides;
- the game follows the console's language (French, English, Spanish…).

Coming next, probably finished on Sunday 13/12/2026: the Switch launcher in the console's language
and a smoother game on servers with a big pack.

<img src="assets/readme/progress-switch-2026-12-12.svg" width="460" alt="Nintendo Switch: 95 %">

**📱 Android** — 🔜 not started yet, coming soon

<img src="assets/readme/progress-android.svg" width="460" alt="Android: 0 %">

**🐧 Linux** — ❔ planned, still to be confirmed

<img src="assets/readme/progress-linux.svg" width="460" alt="Linux: to be confirmed">

### Screenshots

<table>
<tr>
<td width="50%"><img src="assets/screenshots/launcher-home.png" alt="Launcher home page"></td>
<td width="50%"><img src="assets/screenshots/launcher-play.png" alt="Play page with the Horizon instance"></td>
</tr>
<tr>
<td width="50%"><img src="assets/screenshots/game-title.webp" alt="Title screen of the Rust 26.3 engine"></td>
<td width="50%"><img src="assets/screenshots/game-world.webp" alt="A world in the Rust 26.3 engine, 118 fps"></td>
</tr>
<tr>
<td colspan="2" align="center"><img src="assets/screenshots/game-multiplayer.webp" width="70%" alt="Multiplayer server list"></td>
</tr>
</table>

<sub>Captured on Windows, with YOUlauncher 1.0.0 and the Horizon Rust 26.3 engine.</sub>

### Download

1. Open the **[Releases](../../releases)** page.
2. Take **`YOUlauncher-setup-1.0.1.exe`** (installer) or **`YOUlauncher-portable-1.0.1.zip`**
   (portable: everything stays in its folder, a USB stick works too).
3. Windows 10 or 11, 64-bit.

When a new version is released, **YOUlauncher shows a window at startup** to download and install
it in one click. A portable copy keeps its settings, accounts and worlds: the new version takes them
over on its first start.

### Before playing the Rust 26.3 engine

The Rust engine ships **no Mojang file** (textures, sounds, game data): nobody may redistribute them.
On its first launch it builds them **from your own copy of Minecraft 26.3**:

1. In the **official Minecraft Launcher**, launch **Minecraft 26.3 once** with an account that owns
   the game, then close it.
2. In YOUlauncher, create a **Rust 26.3** instance (Play › Horizon › New instance) and play. The
   first launch prepares the resources (2 to 5 minutes); the next ones start right away.

### Playing with a premium (paid) account

To join online servers (Hypixel, etc.) and have your skin seen by everyone, the game needs your
**Microsoft account**. Signing in **directly inside YOUlauncher** needs an application approved by
Mojang (the way Lunar Client has one); YOUlauncher's is not approved yet. Until then, go through
the **official launcher**, which signs you in itself:

1. Close the official Minecraft Launcher.
2. In YOUlauncher: **Accounts › Your official launcher account › Add to the official launcher**.
3. Open the official launcher, pick the **YOUlauncher Rust 26.3** installation and click **Play**.

The official launcher signs you in as usual and hands your session to YOUlauncher's Rust engine,
exactly as it hands it to the normal game. You get online servers and your real skin, on the same
worlds and settings as your YOUlauncher instance. Your password and tokens never go through
YOUlauncher.

**Without a Microsoft account**, an **offline profile** (Accounts › Offline profile) plays single
player, LAN and the servers that accept offline players. Its skin is only seen by you.

### Features

- **Minecraft 26.3 in Rust** (engine based on Horizon), without the JVM.
- **Servers from 1.20.2 to 26.3**, and 1.8.9, with the 26.3 engine: pick the version in
  Options › YOUlauncher Options › YOUlauncher › Server version (or Auto), like ViaFabricPlus.
- **Homes** in single player: `/sethome`, `/home`, `/homelist`, `/delhome`.
- **`/spec`**: spectator mode without cheats, to show your world on stream.
- **Twitch chat in game** (Options › YOUlauncher Options › Streamer, then `/twitch <channel>`): only
  you see it, in single player and on servers.
- **Zoom** (V, YOUlauncher category in Controls), **windowed fullscreen** (no more black screen),
  **your own skin** on an offline profile.
- **Other Rust clients**: Leafish (servers 1.7.10 to 1.19.2), PommeMC, RustCraft.
- **Verified downloads**, automatic Java, independent instances, servers, worlds (import from the
  official launcher or another version), screenshots, backups.
- **Language**: follows Windows (French or English), or chosen in Settings. The English interface
  is still being finished: a few sentences are still in French.

> [!WARNING]
> **The other clients are betas: expect A LOT of bugs and crashes.** PommeMC, RustCraft, Leafish
> and YOUlauncher 1.8.9 (the tabs next to Rust 26.3 on the Play page) have not been improved or
> really tested yet. **Play with the Rust 26.3 engine (Horizon) first**: it is the version
> YOUlauncher is built around and the one that is tested.
> **These clients are removed in YOUlauncher 1.0.2.**

### Coming in 1.0.2

- A **redesigned launcher** (icon bar, big Play button, light or dark theme) and a **new logo**.
- **Official versions** with Fabric, Quilt, Forge or NeoForge, and **Horizon mods** in one click.
- Your **worlds, servers and settings kept** at every update, and a news window after each one.
- PommeMC, RustCraft, Leafish and YOUlauncher 1.8.9 **removed**.

> [!CAUTION]
> **Use YOUlauncher at your own risk.** The author is **not responsible** for bans (on servers or
> anywhere else), crashes, lost worlds or data, or any other problem caused by YOUlauncher or the
> clients it launches. The software is provided "as is", without any warranty (see the licences).

### Credits

YOUlauncher stands on the work of these projects. Thank you to their authors.

| Project | What YOUlauncher uses | Licence |
| --- | --- | --- |
| [Horizon](https://github.com/horizon-rust/horizon) — Ludovic Marie and the Horizon team | The Minecraft 26.3 engine rewritten in Rust (`engine/`), modified by YOUlauncher | LGPL-3.0-or-later |
| [Leafish](https://github.com/Lea-fish/Leafish) — Thinkofdeath, iceiix, terrarier2111 and contributors (fork of [Stevenarella](https://github.com/iceiix/stevenarella)) | The Rust multiplayer client (`engine-multi/`) | MIT or Apache-2.0 |
| [Valence](https://github.com/valence-rs/valence) — Ryan Johnson and contributors | The Rust 1.19.2 single-player server (`engine-server/`) | MIT |
| [PommeMC](https://github.com/PommeMC/Client) — the PommeMC team (with SteelMC) | A Rust 26.3 client, launched as a separate program | GPL-3.0 |
| [RustCraft](https://github.com/RustCraftMC/RustCraft-Public) — the RustCraft team | A Rust 1.8.9 client, launched as a separate program (build it yourself: `packaging\build-rustcraft.ps1`) | Non-commercial licence |
| [egui / eframe](https://github.com/emilk/egui), [Tokio](https://tokio.rs), [reqwest](https://github.com/seanmonstar/reqwest), [wgpu](https://wgpu.rs) and every crate in `Cargo.lock` | Interface, async core, network, rendering | MIT / Apache-2.0 |
| [Modrinth](https://modrinth.com) | Mods and modpacks API | — |

YOUlauncher is not affiliated with or endorsed by these projects.

### Building

- Launcher: `cargo build --release` → `target\release\YOUlauncher.exe`.
- Rust engine: `packaging\build-engine.ps1` (about 1 hour the first time).
- Portable version: `packaging\make-portable.ps1`; installer and GitHub release:
  `packaging\release.ps1`.
- Microsoft sign-in inside YOUlauncher: an Azure application approved by Mojang,
  [docs/microsoft-auth.md](docs/microsoft-auth.md).

### Licence

- `crates/` (the launcher): MIT, see [LICENSE](LICENSE).
- `engine/` (the engine, derived from Horizon): LGPL-3.0-or-later, see `engine/LICENSE`.
- `engine-multi/` (Leafish): MIT or Apache-2.0. `engine-server/` (Valence): MIT.

Minecraft is a trademark of Mojang AB and Microsoft. YOUlauncher is not affiliated with or endorsed
by Mojang or Microsoft, and ships no game file: they come from Mojang or from your own copy.

---

<a id="français"></a>

## 🇫🇷 Français

YOUlauncher fait jouer à **Minecraft 26.3 réécrit en Rust** : le jeu tourne nativement, **sans la
machine virtuelle Java**. Il lance aussi d'autres clients Minecraft en Rust (en bêta). Les versions
officielles de Minecraft: Java Edition ne sont pas proposées : joue-y avec le launcher officiel de
Mojang et ton compte. Interface native (egui), cœur
asynchrone (Tokio) : pas d'Electron, pas de page web, pas de Python.

> **YOUlauncher 1.0.1** — versions de Minecraft: Java Edition retirées (la 1.0.0 est retirée). Le launcher va continuer de s'améliorer : plus
> de réglages, une interface anglaise complète, d'autres versions en Rust. **Les versions Nintendo
> Switch et Android arrivent très bientôt.**

### Avancement

**🖥️ Windows (PC)** — ✅ disponible maintenant, dans ce dépôt

<img src="assets/readme/progress-windows.svg" width="460" alt="Windows : 100 %">

**🎮 Nintendo Switch** — 🚧 projet à part, **90 % → 95 %** (mis à jour le 12/12/2026) : un homebrew (Atmosphère) qui fait tourner le moteur Rust 26.3 sur une vraie console

- le jeu est fluide : plus de gel, la manette marche, retour au menu HOME sans erreur ;
- **le launcher YOUlauncher sur la Switch**, avant le jeu ;
- le **mode TV (dock)** marche, jusqu'à 60 images par seconde, avec une image plus nette ;
- **les serveurs** : avec la session Microsoft du PC ou hors ligne, au choix dans la page Compte sans
  se déconnecter ; les serveurs avec un gros pack de ressources (evolucraft) le chargent ;
- **mondes et packs de ressources entre le PC et la Switch** par le Wi-Fi, avec un % des deux côtés ;
- le jeu suit la langue de la console (français, anglais, espagnol…).

Prochainement, sûrement fini le dimanche 13/12/2026 : le launcher de la Switch dans la langue de la
console et un jeu plus fluide sur les serveurs avec un gros pack.

<img src="assets/readme/progress-switch-2026-12-12.svg" width="460" alt="Nintendo Switch : 95 %">

**📱 Android** — 🔜 pas encore commencé, bientôt

<img src="assets/readme/progress-android.svg" width="460" alt="Android : 0 %">

**🐧 Linux** — ❔ prévu, reste à confirmer

<img src="assets/readme/progress-linux.svg" width="460" alt="Linux : à confirmer">

### Captures d'écran

<table>
<tr>
<td width="50%"><img src="assets/screenshots/launcher-home.png" alt="Accueil du launcher"></td>
<td width="50%"><img src="assets/screenshots/launcher-play.png" alt="Page Jouer avec l'instance Horizon"></td>
</tr>
<tr>
<td width="50%"><img src="assets/screenshots/game-title.webp" alt="Écran titre du moteur Rust 26.3"></td>
<td width="50%"><img src="assets/screenshots/game-world.webp" alt="Un monde dans le moteur Rust 26.3, 118 images/s"></td>
</tr>
<tr>
<td colspan="2" align="center"><img src="assets/screenshots/game-multiplayer.webp" width="70%" alt="Liste des serveurs multijoueur"></td>
</tr>
</table>

<sub>Capturées sur Windows, avec YOUlauncher 1.0.0 et le moteur Horizon Rust 26.3.</sub>

### Télécharger

1. Ouvre la page **[Releases](../../releases)**.
2. Prends **`YOUlauncher-setup-1.0.1.exe`** (installateur) ou **`YOUlauncher-portable-1.0.1.zip`**
   (portable : tout reste dans son dossier, ça marche aussi sur une clé USB).
3. Windows 10 ou 11, 64 bits.

Quand une nouvelle version sort, **YOUlauncher affiche une fenêtre au démarrage** pour la
télécharger et l'installer en un clic. Une copie portable garde ses réglages, comptes et mondes : la
nouvelle version les reprend à son premier démarrage.

### Avant de jouer au moteur Rust 26.3

Le moteur Rust ne contient **aucun fichier de Mojang** (textures, sons, données du jeu) : personne
n'a le droit de les redistribuer. À son premier lancement, il les prépare **à partir de ta propre
copie de Minecraft 26.3** :

1. Dans le **launcher officiel de Minecraft**, lance **la 26.3 une fois** avec un compte qui possède
   le jeu, puis ferme-la.
2. Dans YOUlauncher, crée une instance **Rust 26.3** (Jouer › Horizon › Nouvelle instance) et joue.
   Le premier lancement prépare les ressources (2 à 5 minutes) ; les suivants démarrent tout de suite.

### Jouer avec un compte premium (payant)

Pour rejoindre les serveurs en ligne (Hypixel, etc.) et que ton skin soit vu par tout le monde, le
jeu a besoin de ton **compte Microsoft**. La connexion **directement dans YOUlauncher** demande une
application approuvée par Mojang (comme celle de Lunar Client) ; celle de YOUlauncher ne l'est pas
encore. En attendant, passe par le **launcher officiel**, qui te connecte lui-même :

1. Ferme le launcher officiel de Minecraft.
2. Dans YOUlauncher : **Comptes › Ton compte du launcher officiel › Ajouter au launcher officiel**.
3. Ouvre le launcher officiel, choisis l'installation **YOUlauncher Rust 26.3** et clique **Jouer**.

Le launcher officiel te connecte comme d'habitude et donne ta session au moteur Rust de YOUlauncher,
exactement comme il la donne au jeu normal. Tu as les serveurs en ligne et ton vrai skin, sur les
mêmes mondes et réglages que ton instance YOUlauncher. Ton mot de passe et tes jetons ne passent
jamais par YOUlauncher.

**Sans compte Microsoft**, un **profil hors ligne** (Comptes › Profil hors ligne) joue en solo, en
LAN et sur les serveurs qui acceptent les joueurs hors ligne. Son skin n'est vu que par toi.

### Fonctionnalités

- **Minecraft 26.3 en Rust** (moteur basé sur Horizon), sans JVM.
- **Serveurs de 1.20.2 à 26.3**, et 1.8.9, avec le moteur 26.3 : choisis la version dans
  Options › Options YOUlauncher › YOUlauncher › Version des serveurs (ou Auto), comme ViaFabricPlus.
- **Homes** en solo : `/sethome`, `/home`, `/homelist`, `/delhome`.
- **`/spec`** : mode spectateur sans triches, pour montrer ton monde en live.
- **Chat Twitch dans le jeu** (Options › Options YOUlauncher › Streamer, puis `/twitch <chaîne>`) :
  toi seul le vois, en solo comme sur un serveur.
- **Zoom** (V, catégorie YOUlauncher dans Contrôles), **plein écran fenêtré** (fini l'écran noir),
  **ton propre skin** sur un profil hors ligne.
- **D'autres clients en Rust** : Leafish (serveurs 1.7.10 à 1.19.2), PommeMC, RustCraft.
- **Téléchargements vérifiés**, Java automatique, instances indépendantes, serveurs, mondes (import
  depuis le launcher officiel ou une autre version), captures, sauvegardes.
- **Langue** : suit celle de Windows (français ou anglais), ou se choisit dans Paramètres.
  L'interface anglaise est encore en cours : quelques phrases restent en français.

> [!WARNING]
> **Les autres clients sont des bêtas : attends-toi à ÉNORMÉMENT de bugs et de crashs.** PommeMC,
> RustCraft, Leafish et YOUlauncher 1.8.9 (les onglets à côté de Rust 26.3 dans la page Jouer)
> n'ont pas encore été améliorés ni vraiment testés. **Joue surtout avec le moteur Rust 26.3
> (Horizon)** : c'est la version autour de laquelle YOUlauncher est construit, et celle qui est
> testée. **Ces clients sont supprimés dans YOUlauncher 1.0.2.**

### À venir dans la 1.0.2

- Un **launcher refait** (barre d'icônes, grand bouton Jouer, thème clair ou sombre) et un
  **nouveau logo**.
- Les **versions officielles** avec Fabric, Quilt, Forge ou NeoForge, et les **mods Horizon** en un
  clic.
- Tes **mondes, serveurs et réglages gardés** à chaque mise à jour, et une fenêtre des nouveautés.
- PommeMC, RustCraft, Leafish et YOUlauncher 1.8.9 **supprimés**.

> [!CAUTION]
> **Tu utilises YOUlauncher à tes propres risques.** L'auteur n'est **pas responsable** des bans
> (sur des serveurs ou ailleurs), des crashs, des mondes ou données perdus, ni de tout autre problème
> causé par YOUlauncher ou par les clients qu'il lance. Le logiciel est fourni « tel quel », sans
> aucune garantie (voir les licences).

### Crédits

YOUlauncher repose sur le travail de ces projets. Merci à leurs auteurs.

| Projet | Ce que YOUlauncher utilise | Licence |
| --- | --- | --- |
| [Horizon](https://github.com/horizon-rust/horizon) — Ludovic Marie et l'équipe Horizon | Le moteur Minecraft 26.3 réécrit en Rust (`engine/`), modifié par YOUlauncher | LGPL-3.0 ou ultérieure |
| [Leafish](https://github.com/Lea-fish/Leafish) — Thinkofdeath, iceiix, terrarier2111 et contributeurs (fork de [Stevenarella](https://github.com/iceiix/stevenarella)) | Le client multijoueur en Rust (`engine-multi/`) | MIT ou Apache-2.0 |
| [Valence](https://github.com/valence-rs/valence) — Ryan Johnson et contributeurs | Le serveur solo 1.19.2 en Rust (`engine-server/`) | MIT |
| [PommeMC](https://github.com/PommeMC/Client) — l'équipe PommeMC (avec SteelMC) | Un client 26.3 en Rust, lancé comme programme à part | GPL-3.0 |
| [RustCraft](https://github.com/RustCraftMC/RustCraft-Public) — l'équipe RustCraft | Un client 1.8.9 en Rust, lancé comme programme à part (à compiler soi-même : `packaging\build-rustcraft.ps1`) | Licence non commerciale |
| [egui / eframe](https://github.com/emilk/egui), [Tokio](https://tokio.rs), [reqwest](https://github.com/seanmonstar/reqwest), [wgpu](https://wgpu.rs) et toutes les crates de `Cargo.lock` | Interface, cœur asynchrone, réseau, rendu | MIT / Apache-2.0 |
| [Modrinth](https://modrinth.com) | API des mods et modpacks | — |

YOUlauncher n'est ni affilié à ces projets ni approuvé par eux.

### Compiler

- Launcher : `cargo build --release` → `target\release\YOUlauncher.exe`.
- Moteur Rust : `packaging\build-engine.ps1` (environ 1 h la première fois).
- Version portable : `packaging\make-portable.ps1` ; installateur et release GitHub :
  `packaging\release.ps1`.
- Connexion Microsoft dans YOUlauncher : une application Azure approuvée par Mojang,
  [docs/microsoft-auth.md](docs/microsoft-auth.md).

### Licence

- `crates/` (le launcher) : MIT, voir [LICENSE](LICENSE).
- `engine/` (le moteur, dérivé d'Horizon) : LGPL-3.0 ou ultérieure, voir `engine/LICENSE`.
- `engine-multi/` (Leafish) : MIT ou Apache-2.0. `engine-server/` (Valence) : MIT.

Minecraft est une marque de Mojang AB et Microsoft. YOUlauncher n'est ni affilié ni approuvé par
Mojang ou Microsoft, et ne distribue aucun fichier du jeu : ils viennent de Mojang ou de ta copie.
