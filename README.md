# YOUlauncher

Launcher Minecraft natif écrit en **Rust**, avec son propre **moteur de jeu en Rust** :
Minecraft 26.3 (moteur basé sur Horizon), un vrai client multijoueur en Rust pour les serveurs
1.7.10 à 1.16.5 (Leafish) et Minecraft 1.8.9 en solo (moteur écrit par YOUlauncher, prototype)
tournent nativement, sans machine virtuelle Java pendant la partie. Interface native (egui),
moteur asynchrone (Tokio), aucun Python, aucun Electron, aucune interface web.

> État : **0.7.0.** Moteurs Rust (26.3 ; **1.19.2 avec menu, solo et serveurs** ; serveurs 1.7.10 à
> 1.16.5 ; 1.8.9 solo en prototype) + toutes les versions de Minecraft: Java Edition (JVM).

## D'où vient le moteur Rust : Horizon

Le moteur de jeu de YOUlauncher (`engine/`) est une **version modifiée d'[Horizon](https://github.com/horizon-rust/horizon)**,
« Minecraft: Java Edition 26.3 rewritten from scratch in Rust », créé par **Ludovic Marie** et
développé par l'**équipe Horizon** et ses contributeurs. Tout le travail de réécriture du jeu en
Rust (génération des mondes, blocs, entités, rendu, réseau, vérification contre le jeu vanilla)
est le leur. YOUlauncher l'intègre, le renomme et le lance.

- Licence d'Horizon : **GNU LGPL v3 ou ultérieure** (`engine/LICENSE`), le code antérieur au
  passage à la LGPL restant aussi sous MIT (`engine/LICENSES/MIT.txt`). Les dépendances gardent
  leurs licences (`engine/THIRD_PARTY_NOTICES.md`).
- Version reprise : commit `09a272d` du 21/11/2026. Le dépôt d'origine est introuvable sur GitHub
  depuis le 25/11/2026.
- Modifications faites par YOUlauncher (nom et icône de la fenêtre et de l'exécutable, compilation
  sans les services propres à Horizon) : `engine/NOTICE-YOULAUNCHER.md`.
- Le moteur garde la LGPL : ses sources complètes sont dans `engine/`. Le reste de YOUlauncher
  (`crates/`) est sous MIT.

YOUlauncher n'est ni affilié à l'équipe Horizon ni approuvé par elle.

## Façons de jouer

| | Rust 26.3 (Horizon) | Rust multijoueur (Leafish) | Rust 1.8.9 solo (prototype) | Minecraft: Java Edition |
| --- | --- | --- | --- | --- |
| Pendant le jeu | natif Rust, **sans JVM** | natif Rust, **sans JVM** | natif Rust, **sans JVM** | JVM (Java 8 à 25) |
| Versions | **26.3** | serveurs **1.7.10 à 1.16.5**, dont 1.8.9 | **1.8.9** | **toutes** celles du manifeste officiel |
| Contenu | le jeu complet | le vrai jeu du serveur (Hypixel, etc.) ; pas de solo | créatif : explorer, construire | le jeu complet |
| Mods | mods natifs (`.hmod`) | non | non | `.jar` Fabric / Quilt |
| Comptes | Microsoft (solo + serveurs) ; sans compte : solo | Microsoft ; hors ligne : serveurs hors ligne | solo, avec ou sans compte | Microsoft ou hors ligne |

Chaque version de Minecraft a sa propre génération de monde, ses blocs et son protocole : un
moteur Rust se réécrit version par version. Horizon couvre la 26.3. Leafish rejoint les serveurs
de 1.7.10 à 1.16.5 : c'est le serveur qui fait tourner le jeu. YOUlauncher écrit le solo 1.8.9
(voir plus bas). Les autres versions se jouent avec Minecraft: Java Edition, que YOUlauncher
prépare et lance. Il ne fait jamais passer une version Java pour du Rust : chaque instance
affiche « Rust natif · sans JVM » ou « Java Edition · JVM ».

## Multijoueur en Rust : Leafish

`engine-multi/` (`youlauncher-multi.exe`) est **[Leafish](https://github.com/Lea-fish/Leafish)**,
un client Minecraft écrit en Rust, fork de Stevenarella. Auteurs : Thinkofdeath, iceiix,
terrarier2111 et leurs contributeurs. Licence : MIT ou Apache-2.0. YOUlauncher n'est pas affilié
au projet Leafish. Changements de YOUlauncher (`engine-multi/NOTICE-YOULAUNCHER.md`) :

- session Microsoft transmise par le launcher, gardée en mémoire ;
- un dossier par instance ;
- « Rejoindre » direct depuis la page Serveurs ;
- attaque des joueurs et des mobs, qui manquait.

Détails et limites : [docs/multi.md](docs/multi.md).

Une seule étape utilise Java côté moteur Rust : la première préparation, qui construit les
textures, sons et données depuis ta propre copie de Minecraft 26.3 avec le générateur officiel de
Mojang. Ensuite, plus de Java. Détails : [docs/horizon.md](docs/horizon.md).

## Minecraft 1.19.2 en Rust

L'instance « Rust 1.19.2 » s'ouvre sur un menu titre (Solo, Multijoueur, Options, Quitter). Le
client est Leafish, étendu par YOUlauncher au protocole 1.19.2. Le Solo lance sur l'ordinateur
`youlauncher-world`, un serveur 1.19.2 écrit en Rust sur [Valence](https://github.com/valence-rs/valence)
(MIT, Ryan Johnson et ses contributeurs ; `engine-server/`). Son monde est généré par YOUlauncher
(pas par Mojang), en mode créatif, sans mobs ni survie pour l'instant. Les vrais serveurs 1.19.2
se rejoignent depuis Multijoueur. Détails et limites : [docs/rust-1.19.2.md](docs/rust-1.19.2.md).

## Minecraft 1.8.9 en Rust (prototype)

`crates/rust189` (`youlauncher-189.exe`) est une réécriture de Minecraft 1.8.9 en Rust par
YOUlauncher, indépendante d'Horizon. Ce qui marche aujourd'hui :

- **Mondes :**
  - format Anvil de 1.8.9 : ouvrir ceux de Minecraft 1.8.9, en créer de nouveaux ;
  - générateur de YOUlauncher, pas celui de Mojang : plaines, forêts, déserts, neige, océans,
    minerais, arbres ;
  - sauvegarde automatique toutes les 2 minutes et en quittant.
- **Rendu :** 3D OpenGL avec les textures de **ta** copie de Minecraft 1.8.9 (rien de Mojang n'est
  distribué), ombres simples, brouillard, distance d'affichage réglable.
- **Déplacements :** constantes de 1.8.9 (marche, course, saut de 1,252 bloc, vol créatif, nage),
  collisions, marches de 0,6 bloc.
- **Construction :** casser, poser, copier un bloc ; barre d'objets, sélecteur de plus de
  150 blocs ; écran F3.

**Pas encore :**
- mobs et entités ;
- survie : vie, faim, inventaire, craft ;
- redstone ;
- eau et lave qui coulent ;
- lumière des torches ;
- sons ;
- multijoueur ;
- formes exactes des escaliers, barrières et portes, qui sont dessinés en cubes et signalés
  « forme simplifiée ».

Détails et étapes suivantes : [docs/rust189.md](docs/rust189.md).

## Fonctionnalités

- **Toutes les versions de Minecraft: Java Edition** (releases, snapshots, alpha et bêta
  historiques) : installation, lancement, suppression.
- **Moteur Rust** : import du moteur compilé, préparation unique, lancement natif ; builds publiés
  par Horizon (SHA-256 vérifié) si son dépôt revient.
- **Téléchargements vérifiés** depuis Mojang (taille + SHA-1), parallèles, pause / reprise même
  après fermeture, historique.
- **Java automatique** pour Java Edition : détection et runtimes officiels de Mojang.
- **Instances indépendantes** : Vanilla, Fabric, Quilt, moteur Rust ; mémoire, JVM, résolution.
- **Comptes** : Microsoft officiel (dans le navigateur ou par code, jetons dans le Gestionnaire d'identifiants) et
  profils hors ligne signalés comme non authentifiés.
- **Mods Modrinth**, **modpacks `.mrpack`**, **serveurs** (ping réel), **mondes et captures**.

## Compiler

- Launcher : `cargo build --release` → `target\release\YOUlauncher.exe` ([docs/build.md](docs/build.md)).
- Moteur Rust : `packaging\build-engine.ps1` (gcc WinLibs et JDK 25 épinglés ; environ 1 h la
  première fois sur un i3 / 8 Go).
- Compte Microsoft : client ID Azure approuvé par Mojang, [docs/microsoft-auth.md](docs/microsoft-auth.md).
- Architecture : [docs/architecture.md](docs/architecture.md). Analyse d'Horizon :
  [docs/horizon-analysis.md](docs/horizon-analysis.md).

## Licence

- `crates/` (le launcher) : MIT, voir [LICENSE](LICENSE).
- `engine/` (le moteur, dérivé d'Horizon) : LGPL-3.0-or-later, voir `engine/LICENSE`.
- `engine-multi/` (le client multijoueur, Leafish) : MIT ou Apache-2.0, voir
  `engine-multi/LICENSE-MIT` et `engine-multi/LICENSE-APACHE`.
- `engine-server/` (le monde solo 1.19.2) et `engine-server/valence/` (Valence) : MIT, voir
  `engine-server/valence/LICENSE.txt`.

Minecraft est une marque de Mojang AB et Microsoft. YOUlauncher n'est ni affilié ni approuvé par
Mojang ou Microsoft, et ne distribue aucun fichier du jeu : ils viennent de Mojang ou de ta copie.
