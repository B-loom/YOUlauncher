# Changelog

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/), versionnage sémantique.

## [Non publié] — 2026-12-12

### En bref

- Sûrement fini le dimanche 13/12/2026.

- Le launcher YOUlauncher sur la Switch, avant le jeu.
- Rejoindre des serveurs : avec la session du PC ou sans compte.
- Jusqu'à 60 images/s et une image plus nette, en portable et sur la TV (dock).
- X et Y à leur place ; plus d'options du PC dans les menus du jeu.
- Mondes, serveurs et réglages gardés à chaque mise à jour.
- Mondes et packs de ressources entre le PC et la Switch, par le Wi-Fi, avec un % des deux côtés ;
  un pack envoyé pendant la partie s'affiche dans une fenêtre du jeu avec l'adresse et le code.
- Compte Microsoft ou hors ligne au choix dans la page Compte, sans se déconnecter.
- Le jeu suit la langue de la console (français, anglais, espagnol…).
- Les serveurs avec un gros pack de ressources (evolucraft) le chargent sans planter.
- Ensuite : le launcher de la Switch dans la langue de la console, un jeu plus fluide sur les
  serveurs avec un gros pack.

### Ajouté

- **YOUlauncher Horizon pour Nintendo Switch** (`switch/`), première étape : homebrew `.nro` et
  `.nsp` (ExeFS) pour Atmosphère, en Rust avec `std` (cible `aarch64-nintendo-switch-libnx`,
  `libc` portée sur libnx et vérifiée à la compilation contre ses en-têtes), fenêtre OpenGL ES 3.2
  (720p portable, 1080p docké), sticks, boutons et écran tactile. `switch\build.ps1` produit
  `dist\YOUlauncher-Horizon.nro` et `.nsp`. Testé dans Ryujinx (std, rendu à 60 images/s,
  tactile, puis sticks et boutons), puis sur une vraie Switch (Atmosphère, emuMMC).
- Switch : le homebrew lance le moteur Horizon complet (rendu wgpu sur OpenGL ES, ressources
  préparées sur le PC et copiées sur la carte SD, préréglage graphique « Full Performance » par
  défaut). Vérifié dans l'émulateur Ryujinx : écran titre et options en français, création d'un
  monde, monde affiché, déplacement, caméra, saut, inventaire et menu pause à la manette, boutons
  au toucher, sauvegarde puis rechargement du monde. Très lent dans Ryujinx sur ce PC (0,5 à
  1 image/s en jeu, monde prêt en 14 min). Sur une vraie Switch : le monde s'affiche environ
  1 min 10 s après le lancement et tourne à environ 55 images/s en mode portable (56,2 de moyenne
  sur 30 min). Clavier et souris USB non testés (`switch/README.md`).
- Switch : **le monde ne se fige plus**. Le gel venait d'un envoi au GPU refusé (« Timeout » :
  GPU occupé) : la bibliothèque graphique tournait alors en boucle sans fin. L'envoi est maintenant
  réessayé : 30 min dans un monde sans gel sur la console, 34 envois réessayés, aucun perdu.
- Switch : **quitter le jeu** depuis son menu revient au menu HOME de la console, sans le message
  « une erreur est survenue ».
- Switch : **la manette** marche dans le monde et dans les menus (vérifié sur la console : herbe
  cassée, artisanat). Un clic droit sur le résultat d'artisanat ne fait plus planter le jeu.
- Switch : le journal du jeu ne le fait plus planter quand le PC n'écoute plus : il va alors dans
  `console.log` sur la carte SD (le précédent est gardé en `.prev.log`).
- Switch (build 42) : **le launcher YOUlauncher sur la console**, avant le jeu (egui, comme sur
  PC) : pages Jouer, Nouveautés (ouverte toute seule après une mise à jour), Compte (session
  Microsoft reçue du PC pour les serveurs en ligne ; sans elle, serveurs sans compte et réseau
  local) et Réglages (qualité Fluide, Équilibré ou Image nette). À la manette ou au toucher.
- Switch (build 42) : jusqu'à 60 images/s (au lieu de 30) et image plus nette : la qualité
  « Équilibré » calcule une image 720p, que la Switch agrandit sur la TV (en 1080p, le jeu n'y
  tenait que 26 images/s), à la résolution la plus haute que le GPU tient, bords lissés ; de 40 à
  60 images/s selon la scène. « Image nette » garde le 1080p sur la TV. Les options du PC
  (souris, clavier, plein écran, HDR) quittent les menus du jeu. X et Y font l'action de leur
  place ; l'image reste entière quand on pose la console sur le dock ; nouvelle version du moteur
  Horizon. Mondes, serveurs et réglages gardés à chaque mise à jour.
- Switch : les allocations de Rust passent par un cache par thread devant le `malloc` de newlib,
  qui n'a qu'un verrou : `malloc`+`free` sur 3 threads passe de 5,5 µs à 88 ns dans Ryujinx, et
  le monde est prêt en 824 s au lieu de 1059 s. Sur la console, avec une réserve de 1536 Mio
  découpée par taille de bloc, et le verrou de newlib qui attend en tournant au lieu d'endormir le
  thread : ressources chargées en 42,5 s au lieu de 291 s, données de génération du monde en 6 s
  au lieu de 343 s, monde affiché en 1 min 10 s environ au lieu de 10 min.
- Switch : `switch\test-console.ps1` teste le jeu sur une vraie console depuis le PC (nxlink,
  journal renvoyé au PC, modes Monde, Benchmark et Titre), sans rien installer sur la console ;
  sans PC, les mêmes options se lisent dans `sdmc:/switch/YOUlauncher/args.txt`. Le mode Monde
  donne au jeu la limite de temps du script (`--timeout-seconds`) : la limite de 120 s du moteur
  était plus courte que l'entrée dans un monde.
- Switch : **le son**. cpal a maintenant un moteur pour la Switch (service audout de libnx, 48 kHz
  stéréo), repris de Lciarallo/horizon-nx (GPL-3.0). Vérifié dans Ryujinx : la sortie s'ouvre
  (« audio output Nintendo Switch (48000 Hz, 2 channels, i16) ») et les sons du monde sont
  décodés.
- Switch : le processeur passe en mode « chargement » de Nintendo (1785 MHz, GPU au minimum)
  pendant les chargements, comme Horizon NX (KoHaku743/horizon-nx) : dès le démarrage, jusqu'au
  premier geste dans les menus ou jusqu'au monde affiché, et de nouveau pendant le chargement d'un
  monde. Un fichier vide `sdmc:/switch/YOUlauncher/no-boost` le désactive. Vérifié dans Ryujinx
  (qui accepte le mode et le coupe à l'affichage du monde) ; le gain de temps reste à mesurer sur
  console.
- Switch : tout le jeu tourne aux fréquences les plus hautes que Nintendo donne à un jeu (CPU
  1785 MHz, GPU 460,8 MHz en portable et 768 MHz sur la station, mémoire 1600 MHz), sans
  overclock ; à partir de 80 °C, les fréquences habituelles jusqu'à 70 °C. Un fichier vide
  `sdmc:/switch/YOUlauncher/no-max-clocks` garde les fréquences habituelles. Vérifié sur la
  console en portable : 1785 MHz et 460,8 MHz dès le démarrage, SoC à 41-43 °C.
- Switch : `switch\console.ps1` pilote le jeu sur la console depuis le PC par le Wi-Fi : fichiers,
  captures d'écran, commandes du jeu, profilage, et relevé de ce que fait chaque thread du jeu.
  Utilisé sur la console.
- Switch : `switch\envoyer-ftp.ps1` copie les ressources et le `.nro` sur la carte SD par le Wi-Fi
  (ftpd ou sphaira sur la console), sans renvoyer ce qui y est déjà. Vérifié contre un serveur FTP
  de test sur le PC.
- Switch : distances de rendu et de simulation limitées à 12 (mesure de Horizon NX : à 30, le GPU
  est perdu).
- Moteur : les sprites animés sont redimensionnés environ 12 fois plus vite (même résultat), idée
  de OverkillLabs3/horizon-nx2.

### Corrigé

- Moteur 26.3 : en solo, le serveur intégré n'impose plus de délai à son propre joueur (liaison
  en mémoire sans délai de lecture, pas de déconnexion faute de keep-alive), comme vanilla. Sur
  une machine lente, l'entrée dans le monde finissait par « Connexion perdue : fin du flux ».
- Switch : la sauvegarde des progrès et des statistiques d'un joueur ne finit plus en erreur
  (« No such file or directory ») : le moteur ne synchronise plus le dossier après le renommage,
  libnx ne sachant pas ouvrir un dossier. Les fichiers étaient écrits malgré l'erreur.
- Switch : sur la console, le jeu ne manque plus de mémoire pour créer ses threads au bout d'une à
  deux minutes (« Not enough space (os error 12) ») : les threads détachés sont maintenant
  nettoyés, `pthread_detach` ne faisant rien sous libnx. Vérifié : 30 min sur la console sans
  cette erreur.
- Switch (build 42) : rejoindre un serveur ne coupe plus la connexion tout de suite (« Bad file
  number (os error 9) ») : Horizon OS ne sait pas copier une socket, la lecture et l'écriture de la
  connexion en partagent maintenant une seule.

## [1.0.1] — 2026-12-04

### Retiré

- **Minecraft: Java Edition** n'est plus proposé : plus d'onglet Officiel, plus de pages
  Versions et Modpacks, plus de téléchargement des versions officielles (Vanilla, Fabric, Quilt).
  Sans compte Microsoft, YOUlauncher les téléchargeait et les lançait avec un profil hors ligne,
  ce qu'il ne doit pas faire. Les instances Java Edition déjà créées ne sont plus listées et ne
  démarrent plus ; leurs dossiers sont gardés tels quels. Pour les versions officielles, utilise le
  launcher officiel de Mojang avec ton compte.
- La version 1.0.0 est retirée des téléchargements.

### Modifié

- Paramètres : la section du moteur Rust (builds installés, importer un moteur, builds publiés)
  est maintenant ici, la page Versions ayant disparu.
- Mises à jour : les notes de version sont publiées en anglais puis en français ; la fenêtre de
  mise à jour n'affiche que la langue du launcher.

## [1.0.0] — 2026-11-30

### Ajouté

- Moteur 26.3 : page **Streamer** (Options > Paramètres Horizon > Streamer) : **Chat Twitch dans
  le jeu**. Les messages de la chaîne choisie arrivent dans le chat Minecraft
  (`[Twitch] pseudo: message`, couleurs des pseudos de Twitch), visibles par toi seul, en solo
  comme sur un serveur. La chaîne se choisit avec `/twitch <chaîne>` dans le chat (`/twitch off`
  l'arrête), une commande du jeu jamais envoyée au serveur. Lecture anonyme du chat public de
  Twitch : aucun compte, rien n'est jamais envoyé. Testé sur une chaîne en direct.
- Moteur 26.3 : la touche **Zoom** a sa catégorie **YOUlauncher** dans Commandes > Touches.
- Moteur 26.3 : les serveurs de **1.20.2 à 26.2** se rejoignent (traduction du protocole du moteur,
  désactivée par défaut chez Horizon ; `HORIZON_OLDER_SERVERS=0` la coupe). Avant, un serveur ou
  un proxy qui ne va que jusqu'à la 26.1.2 répondait « Client incompatible ». Testé : un proxy
  Velocity 1.7.2-26.1.2 est rejoint en 26.1 (puis demande un compte Microsoft, mode en ligne).
- Moteur 26.3 : Options > Paramètres Horizon > YOUlauncher > **Version des serveurs** (Auto, 26.3,
  26.2, 26.1, 1.21.11 … 1.20.2, 1.8.9), comme ViaFabricPlus : la version dans laquelle tous les
  serveurs sont rejoints, gardée dans `horizon-extras.txt`. En Auto, un refus qui nomme une version
  (« Outdated server! I'm still on 1.21.8 ») est retenu pour ce serveur
  (`youlauncher-server-versions.txt`) et la prochaine connexion l'utilise. Testé : le choix 1.21.8
  est enregistré et la connexion part en 1.21.8.
- Moteur 26.3 : Options > Paramètres Horizon > **YOUlauncher** > **Plein écran fenêtré** (activé
  par défaut) : le plein écran remplit l'écran avec une fenêtre sans bordure (un pixel de plus que
  l'écran) au lieu d'un plein écran du système, pour que l'écran ne devienne plus noir au passage
  (carte graphique AMD intégrée, capture OBS). Le plein écran exclusif n'est pas touché.
- Comptes : **Ton compte du launcher officiel** : « Ajouter au launcher officiel » crée dans le
  launcher officiel de Minecraft une installation « YOUlauncher Rust 26.3 ». Le launcher officiel
  te connecte avec ton compte Microsoft et la lance : le moteur Rust 26.3, sur ton instance de
  YOUlauncher, avec ta vraie session (serveurs en ligne, ton skin). Son « Java » est
  `youlauncher-java-bridge.exe` (`crates/bridge`), qui reçoit la session comme tout jeu et la passe
  au moteur par un fichier effacé dès sa lecture. `launcher_profiles.json` est sauvegardé avant
  (`launcher_profiles.json.youlauncher-backup`). Testé avec une session simulée ; à confirmer avec
  un vrai compte.
- Comptes : un profil hors ligne peut avoir **son skin** (« Choisir un skin… », PNG 64×64, bras
  fins au choix), gardé dans `data\skins\`. Le jeu le montre sur ton joueur (F5, inventaire) ; les
  autres joueurs ne voient un skin que s'il vient d'un compte Microsoft (serveurs de Mojang).
- Version portable : au premier démarrage d'une nouvelle version, YOUlauncher reprend les données
  de la version portable la plus récente posée dans le même dossier (réglages, comptes, instances
  et mondes) ; l'ancienne version ne change pas.
- Sans compte Microsoft, un profil hors ligne rejoint aussi les serveurs qui acceptent les joueurs
  hors ligne et le LAN (avant : solo seulement).

### Modifié

- Moteur 26.3 : les homes du propriétaire du monde sont les mêmes quel que soit son pseudo
  (profil hors ligne ou compte Microsoft) ; ceux d'avant, notés sous d'anciens pseudos, sont
  repris au premier `/home`. Les progrès (succès, statistiques) suivent déjà le monde.

### Corrigé

- Moteur 26.3 : la page Options n'avait pas de bouton vers les Paramètres Horizon (le moteur est
  compilé sans les extras d'Horizon, qui mettaient à sa place « Données de télémétrie », grisé) :
  « Options YOUlauncher… » y est maintenant, d'où s'ouvrent les pages YOUlauncher et Streamer.
- Moteur 26.3 : `/home`, `/sethome`, `/delhome`, `/homes`, `/homelist` et `/spec` apparaissaient
  en rouge (« commande inconnue ») dans le chat, qui ne les connaissait pas.

## [0.9.0] — 2026-11-30

### Ajouté

- Moteur 26.3 : `/home` sans nom liste tes homes (`/home nom` y téléporte) ; nouvelle commande
  `/homelist` : chaque home avec sa dimension et ses coordonnées. L'option Homes est activée par
  défaut à la création d'un monde.
- Moteur 26.3 : `/spec` passe le propriétaire du monde en spectateur et le ramène à son mode
  d'avant, même sans triches (pour montrer le monde en live). Les invités LAN ne peuvent pas.
- Moteur 26.3 : touche **Zoom** (V par défaut, modifiable dans Commandes) : maintenue, la vue est
  grossie 4 fois en douceur et la souris ralentie.
- Moteur 26.3 : en solo sans compte Microsoft, le jeu prend le pseudo du profil hors ligne choisi
  dans Comptes (avant, un pseudo aléatoire).
- Captures et mondes : **Importer d'ailleurs…** copie dans l'instance un monde du launcher
  officiel, d'une autre version de YOUlauncher (installée ou portable) ou d'une autre instance ;
  l'original ne change pas.

## [0.8.0] — 2026-11-30

### Ajouté

- Moteur 26.3 : option **Homes** dans Créer un monde (onglet Jeu). Un monde créé avec elle a
  `/sethome [nom]`, `/home [nom]`, `/delhome [nom]` et `/homes` pour tous les joueurs, même sans
  triches : 20 homes par joueur, dans toutes les dimensions, enregistrés dans
  `youlauncher_homes.json` du monde. Testé en jeu : création du monde, enregistrement, liste,
  téléportation, suppression, home inconnu.
- Version portable : le moteur Rust 26.3 est déjà installé, et ses ressources préparées par la
  version installée sur le même PC sont réutilisées (plus de préparation de 5 min sur une clé ou
  un disque USB).

### Corrigé

- Moteur 26.3 : le jeu se figeait plusieurs secondes en solo (sauvegarde automatique, changement
  de dimension), surtout sur un disque USB ou pendant un enregistrement OBS sur le même disque. Le
  serveur intégré forçait l'écriture sur le disque de chaque fichier de région à chaque
  sauvegarde ; comme le jeu officiel, il ne le fait plus pendant la partie, seulement à la
  fermeture du monde. Mesuré sur un disque USB chargé : plus long tick du serveur 29,2 s → 0,75 s,
  plus longue image 10,1 s → 0,32 s.
- Page Jouer : un clic sur le texte d'un onglet de client ne changeait pas d'onglet.
- `make-portable.ps1` ne supprime plus le dossier portable de `dist\` : ses mondes et instances
  sont gardés, seuls les programmes sont remplacés.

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
