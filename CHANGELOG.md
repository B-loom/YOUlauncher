# Changelog

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/), versionnage sémantique.

## [0.7.0] — 2026-11-27

### Ajouté

- **Minecraft 1.19.2 en Rust** : instance « Rust 1.19.2 » (moteur « Rust 1.19.2 et serveurs
  (Leafish) »), sans Java.
  - Menu titre : Solo, Multijoueur, Options, Quitter. Une déconnexion y revient.
  - Solo : `youlauncher-world.exe`, serveur 1.19.2 écrit en Rust par YOUlauncher sur Valence 0.1.0
    (MIT, `engine-server/`), lancé sur l'ordinateur. Terrain généré par YOUlauncher, mode créatif,
    casser et poser, chat, sauvegarde. Pas encore de mobs, de survie ni d'artisanat.
  - Multijoueur : Leafish parle le protocole 1.19.2 (760) : vrais serveurs 1.19.1 et 1.19.2.
- Leafish : monde de y -64 à 319 pour toutes les versions ; tables d'entités et d'objets 1.19.2.
- `packaging\build-multi.ps1` compile aussi `engine-server` ; la version portable contient
  `youlauncher-world.exe` et la licence de Valence.

### Vérifié

- Sur le serveur 1.19.2 officiel en local : connexion, monde, déplacement, objets, inventaire, mort
  et réapparition.
- Depuis le launcher : menu titre, Solo, monde Rust affiché et sauvegardé.
- Pas vérifié en jeu : casser, poser et chat (les entrées simulées n'atteignent pas le jeu) ; un
  serveur 1.19.2 en ligne avec un compte Microsoft.

## [0.6.0] — 2026-11-26

### Ajouté

- **Vrai multijoueur en Rust** : nouveau moteur « Rust natif multijoueur » (`engine-multi/`,
  `youlauncher-multi.exe`). C'est [Leafish](https://github.com/Lea-fish/Leafish), un client
  Minecraft en Rust (MIT / Apache-2.0, fork de Stevenarella). Il rejoint les vrais serveurs de
  1.7.10 à 1.16.5, dont la 1.8.9, sans JVM.
  - Session Microsoft passée sur l'entrée standard et gardée en mémoire. Profil hors ligne :
    serveurs hors ligne seulement.
  - Un dossier par instance. « Rejoindre » de la page Serveurs connecte directement.
  - Jar et ressources 1.19.2 téléchargés chez Mojang et vérifiés par le launcher.
  - Ajout de YOUlauncher : attaque des joueurs et des mobs au clic gauche, que Leafish ne gérait
    pas.
- `packaging\build-multi.ps1`. La version portable contient `youlauncher-multi.exe` et ses
  licences.

### Modifié

- Moteur 26.3 : tous les textes du jeu qui affichaient « Horizon » affichent « YOUlauncher ». Cela
  couvre 992 textes du code et les traductions de toutes les langues. La ligne des crédits qui
  renvoyait au site d'Horizon décrit maintenant le moteur YOUlauncher.
  - Les crédits obligatoires restent : licence, auteurs dans l'écran des mods, README.
  - Les noms de dossiers ne changent pas (`horizon-mods`).
- Launcher : plus de « Horizon » dans l'interface et les messages, par exemple « Rust 26.3 » et
  « Builds publiés ».
- Le moteur 1.8.9 maison s'appelle « Rust 1.8.9 solo (prototype) ».

## [0.5.0] — 2026-11-26

### Ajouté

- **Minecraft 1.8.9 réécrit en Rust** (`crates/rust189`, `youlauncher-189.exe`), en prototype :
  solo en mode créatif, sans JVM.
  - Mondes Anvil 1.8.9 lus et écrits, avec un générateur de terrain propre à YOUlauncher.
  - Rendu OpenGL avec les textures du jar 1.8.9 du joueur.
  - Physique de 1.8.9, casser et poser des blocs, sélecteur de blocs, F3, sauvegarde automatique.
  - Pas encore : mobs, survie, redstone, liquides qui coulent, multijoueur.
- Nouveau moteur « Rust natif 1.8.9 » dans la création d'instance. Le launcher télécharge le jar
  1.8.9 officiel (hash vérifié) et lance le moteur.
- La version portable contient `youlauncher-189.exe`.

## [0.4.0] — 2026-11-26

### Ajouté

- Connexion Microsoft par le navigateur (comme les autres launchers) : la page officielle de
  Microsoft s'ouvre, le launcher récupère la connexion via un serveur local à usage unique
  (code d'autorisation + PKCE, `state` vérifié). La connexion par code reste disponible.
  L'application Azure doit avoir l'URI de redirection `http://localhost`.

## [0.3.0] — 2026-11-25

### Modifié

- Le moteur Rust devient celui de YOUlauncher : le code d'Horizon (commit `09a272d`, LGPL-3.0)
  est dans `engine/`, renommé (fenêtre « YOUlauncher », icône YOUlauncher, exécutables
  `youlauncher-game` et `youlauncher-prepare`) et compilé sans les services propres à Horizon
  (`packaging\build-engine.ps1`). Modifications listées dans `engine/NOTICE-YOULAUNCHER.md`.
- README : section « D'où vient le moteur Rust : Horizon » (crédits, licences).
- Interface : « Moteur Rust YOUlauncher » / « Rust natif · sans JVM » au lieu de « Horizon ».
- Les builds d'Horizon d'origine (`horizon-client`, `horizon-prepare`) restent reconnus.

### Ajouté

- Icône YOUlauncher (`assets\icons`, `packaging\make-icons.ps1`).
- Plus besoin de compte pour le solo du moteur Rust ; la préparation accepte une copie possédée
  attestée par le launcher officiel (une version Java Edition installée).

## [0.2.0] — 2026-11-25

### Ajouté

- **Moteur Horizon : Minecraft en Rust natif, sans JVM pendant le jeu** (docs/horizon.md).
  - Instances Horizon (Jouer › Nouvelle instance › Moteur), badge « Horizon · Rust natif » ;
    les instances Java gardent « Java Edition · JVM ».
  - Builds : import d'un dossier compilé depuis les sources ; builds publiés sur GitHub avec
    vérification SHA-256 contre `SHA256SUMS` (le dépôt est actuellement introuvable, l'erreur
    l'indique clairement).
  - Préparation unique des ressources depuis ta copie de Minecraft 26.3 (launcher officiel, ou
    Mojang pour un compte Microsoft), JSON et bibliothèques épinglés par Horizon téléchargés chez
    Mojang et vérifiés, jar serveur, Java 25 de Mojang ; progression en direct.
  - Lancement par l'API de lancement d'Horizon : session Microsoft sur l'entrée standard, ou mode
    solo sans compte d'Horizon (`--developer-single-player`) pour un profil hors ligne sur un build
    développeur. Seules les options annoncées par `--launch-api` sont passées.
  - Mods : `.hmod` classés « Mod natif Rust », `.jar` dans une instance Horizon « nécessite un
    portage ».
- Script `horizon-build\build.ps1` : compile Horizon (commit `09a272d`) avec gcc WinLibs et
  JDK 25 épinglés et vérifiés, puis assemble un dossier de jeu importable.
- `util::read_json` accepte les fichiers UTF-8 avec BOM (écrits par PowerShell).

### Vérifié

- Horizon compilé depuis les sources sur cette machine (i3-10110U, 8 Go) : `horizon-official`
  (225 Mo) et `horizon-prepare`.
- Test réel `crates/core/examples/horizon_smoke.rs` : import du build, préparation complète par
  YOUlauncher (générateur de données de Mojang, sons, ~20 min la première fois), lancement de
  `horizon-client` en solo sans compte : écran titre « Minecraft Rust Edition », **aucun processus
  Java pendant le jeu**, 525 Mo de RAM, toujours en cours après 45 s.
- Le test prépare depuis Minecraft 26.3 installé par YOUlauncher (le launcher officiel de cette
  machine n'a pas la 26.3) ; dans l'application, ce chemin est réservé aux comptes Microsoft.

### Limites

- Pas de serveurs ni de LAN en mode sans compte (règle d'Horizon) ; compte Microsoft requis.
- Le catalogue en ligne des mods Horizon n'est plus accessible (dépôt disparu).

## [0.1.0] — 2026-11-21

Premier prototype fonctionnel.

### Ajouté

- Espace de travail Rust : `youlauncher-core` (moteur) et `youlauncher` (interface egui,
  `YOUlauncher.exe`). Compilation avec la seule chaîne Rust GNU, sans Visual Studio ni Python.
- Interface sombre futuriste en français : barre latérale animée (10 pages), barre supérieure
  (compte actif avec tête de skin, notifications, téléchargements en cours, version), transitions,
  icônes vectorielles maison, polices du système (Segoe UI).
- Manifeste officiel des versions (copie hors ligne), filtres release / snapshot / historiques.
- Installation vérifiée (taille + SHA-1) : JSON de version, client, bibliothèques, natives,
  ressources (y compris formats « virtual » et « resources » des anciennes versions), configuration
  log4j de Mojang.
- Moteur de téléchargement parallèle (réglable), réutilisation des fichiers partagés, reprises
  automatiques (3 essais), pause / reprise, reprise après fermeture, historique.
- Java : détection (JAVA_HOME, PATH, dossiers usuels, runtimes du launcher officiel), choix par
  version, téléchargement des runtimes Mojang.
- Instances indépendantes Vanilla, Fabric, Quilt : création, édition (mémoire, JVM, résolution,
  Java), duplication, export / import .zip, réparation, suppression vers la corbeille.
- Lancement réel de la JVM : arguments modernes et anciens, règles, Quick Play multijoueur,
  journal en direct (jeton masqué), temps de jeu.
- Comptes Microsoft (device code officiel, Xbox Live, XSTS, profil, skin, renouvellement,
  multi-comptes, jetons dans le Gestionnaire d'identifiants) et profils hors ligne signalés.
- Mods Modrinth : recherche, installation avec dépendances obligatoires, incompatibilités,
  activation / désactivation, mises à jour, classification Java / incompatible.
- Modpacks `.mrpack` : import (sources autorisées, chemins vérifiés), export, installation Modrinth.
- Serveurs : liste, favoris, Server List Ping (joueurs, version, MOTD, icône, latence), Rejoindre.
- Mondes : lecture de `level.dat` (NBT), sauvegarde zip hors instance, restauration sans
  écrasement, duplication, export, import ; galerie de captures.
- Accueil : JOUER, statistiques, accès rapide, serveurs favoris, actualités Mojang, fond au choix.
- Paramètres complets, version portable (`portable.txt`), script `packaging/make-portable.ps1`.
- Documentation : architecture, analyse d'Horizon, connexion Microsoft, compilation, guide.

- Option `--page <nom>` pour ouvrir le launcher sur une page (`jouer`, `mods`, `parametres`…).
- Journal du jeu lisible : les événements XML log4j deviennent des lignes `[NIVEAU] message`.

### Vérifié

- 16 tests unitaires du moteur (chemins dangereux, règles, Maven, NBT, ping, UUID hors ligne…).
- Test de bout en bout réel (`crates/core/examples/smoke.rs`) avec un profil hors ligne :
  installation depuis Mojang puis démarrage jusqu'à l'initialisation de LWJGL de
  **1.20.1 vanilla** (Java 17 Mojang téléchargé), **1.20.1 Fabric** et **1.8.9** (natives
  LWJGL 2, Java 8 Mojang, anciens arguments).
- Interface : les 10 pages affichées, recherche Modrinth et actualités Mojang en direct.

### Limites connues

- Connexion Microsoft non testée de bout en bout faute de client ID approuvé (code conforme au flux
  officiel documenté ; voir docs/microsoft-auth.md).

- Forge, NeoForge, moteur Horizon, traduction, installateur, mise à jour automatique : prévus.
- La connexion Microsoft demande un client ID Azure approuvé par Mojang (docs/microsoft-auth.md).
- CurseForge non intégré (conditions de son API).
