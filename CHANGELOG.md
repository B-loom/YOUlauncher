# Changelog

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/), versionnage sémantique.

## [1.0.4] — 2026-12-19

- **YOUlauncher arrive sur Android** (1.0.0) : le jeu Rust 26.3 sur ton téléphone, avec les
  ressources préparées sur ton PC depuis ton Minecraft.
- **Tutoriel** au premier lancement (Windows, Switch, Android) : une petite fenêtre dans le coin
  qui ouvre chaque page dont elle parle (jouer, comptes, la Switch et le téléphone, les mises à
  jour). Il se rouvre dans Paramètres.
- **Barre de titre intégrée** sur Windows : la fenêtre a le style du launcher (glisser, double clic
  pour agrandir, bords pour redimensionner).
- **Comptes > Console et téléphone** : un vrai choix **Nintendo Switch** ou **Android**, et deux
  nouveaux boutons **Tout envoyer** (tous les mondes et packs d'un dossier du jeu) et **Tout
  récupérer** (tous les mondes de l'autre appareil), avec l'adresse et le code. Chaque appareil
  refuse ce qui est envoyé à l'autre (Switch ou Android), et le compte Microsoft connecté dans
  YOUlauncher s'envoie maintenant directement, sans passer par le launcher officiel.
- **Envoyer les ressources** du jeu à la Switch aussi, et **Ouvrir les fichiers de la Switch** :
  le dossier du jeu de la Switch dans l'Explorateur de fichiers, comme avec un câble USB.
- **Premier lancement** : si la préparation du jeu semble figée 30 secondes, une petite fenêtre
  explique que c'est normal (les ressources de Minecraft se préparent une seule fois).
- **Version du serveur : 26.3** par défaut (au lieu d'Auto, toujours au choix), aussi pour ceux
  qui avaient déjà Auto enregistré.
- **LAN** : un monde ouvert en LAN sur le PC se voit maintenant depuis la Switch et Android, et
  inversement (le PC annonce et écoute sur toutes ses cartes réseau, et l'annonce passe aussi en
  diffusion sur chaque réseau, chaque carte envoyant son annonce par elle-même ; Android garde le
  multicast du Wi-Fi ouvert, la Switch écoute même sans multicast).
- **Plusieurs pseudos hors ligne** sur la Switch et Android : ajoute, choisis ou retire un pseudo.
- **Multijoueur en LAN** : un joueur avec un compte Microsoft qui ouvre son monde en LAN laisse
  maintenant entrer les joueurs hors ligne (réglage YOUlauncher, activé par défaut).
- **Création de monde** : un onglet **YOUlauncher** regroupe les Homes et la commande `/spec`
  (qu'on peut maintenant désactiver pour un monde).
- **Logo YOUlauncher** (le vrai logo, en petit) à côté du nom des joueurs YOUlauncher, aussi sur la
  Switch et Android, et toujours à côté de ton propre pseudo (liste des joueurs, vue de dos), même
  hors ligne. Dans un monde en LAN, l'hôte dit qui joue avec YOUlauncher : le logo s'affiche à
  côté de leur pseudo, même hors ligne (chez l'hôte aussi).
- **Mise à jour du moteur** : un moteur recompilé remplace bien l'ancien dans le dossier de
  données, même s'il porte le même numéro de version, dans son propre dossier (pas de deuxième
  copie ; les ressources préparées restent).
- **Easter egg** : tape « badapple » sur le menu principal du jeu (Windows).
- **Zones vides sur certains serveurs** (Pika…) avec une petite distance d'affichage : le jeu
  construit les chunks autour de toi, et plus autour du centre que le serveur annonce sans le déplacer.
- **Options graphiques à la manette** : gauche et droite règlent directement les curseurs.
- **Zones vides sur les serveurs 1.21.8 (Pika…)** : le jeu garde ses propres biomes au lieu de
  ceux du serveur, écrits dans l'ancien format et mal lus (eau et sol affichés comme du ciel).
- **Succès et astuces** : affichés sous le compteur d'images par seconde, plus derrière.
- **Mises à jour obligatoires** : une version peut maintenant être marquée obligatoire ; le
  launcher demande alors de l'installer avant de jouer (à partir de cette version).

### Nintendo Switch : YOUlauncher 1.0.3

- **Fullbright** de retour dans Options vidéo, même sur le serveur d'un autre joueur.
- **Les crédits se quittent** avec B, + ou un toucher de l'écran.
- **« Ouvrir le dossier du monde »** n'affiche plus d'erreur : il ouvre la fenêtre d'échange avec
  le PC, et le dossier de ce monde seulement s'ouvre aussi dans l'Explorateur de fichiers du PC
  (`ftp://`). Fermer la fenêtre coupe l'accès du PC.
- **Ressources du jeu** reçues du PC par le Wi-Fi (Échanger avec le PC), sans sortir la carte SD.
- **Boutons plus faciles à toucher** à l'écran tactile, et un toucher qui bouge un peu compte
  quand même comme un appui.
- **Actualités Minecraft** sur l'accueil (les notes de version officielles), à la place des
  nouveautés de la build.
- **Mode applet** : un écran explique comment lancer YOUlauncher avec toute la mémoire (maintenir R
  en lançant un jeu), sans plus planter au lancement depuis l'Album.
- **Manette active plus tôt** : le menu du jeu se parcourt à la manette pendant la fin du
  chargement, sans attendre.
- **Menus du jeu au style du PC** (Options en rangées, cases à cocher).
- **Zones vides corrigées** sur certains serveurs (Pika…), en 1.21.8 comme en 26.3.
- **« Le jeu se lance… »** s'affiche bien pendant la préparation du jeu.
- **Monde en LAN** avec le PC et Android, dans les deux sens.
- Plusieurs pseudos hors ligne, tutoriel, mises à jour obligatoires.

### Android : YOUlauncher 1.0.0

- Première version publique : le launcher (jouer, serveurs, mondes, comptes, paramètres), le jeu
  Rust 26.3 avec des boutons tactiles, l'échange de fichiers avec le PC par le Wi-Fi.
- **Les crédits se quittent** avec le bouton ✕.
- **Plein écran** : plus de barre de navigation ni de bande noire autour de la caméra.
- **Le clavier ne cache plus** le champ où tu écris.
- **Menus du jeu au style du PC** (Options en rangées, cases à cocher).
- **Pas de zones vides** sur les serveurs comme Pika, et **monde en LAN** avec le PC et la Switch.
- Actualités Minecraft, plusieurs pseudos hors ligne, tutoriel, mises à jour obligatoires.

## [1.0.3] — 2026-12-15

- **Moteur mis à jour avec la grosse mise à jour d'Horizon** (gitlab.com/horizon-rust/horizon,
  commit `5a6fe87`, près de 1 000 changements) : rendu plus rapide (moins de travail pour les
  sections vides, meilleur réglage automatique du terrain lointain), génération du monde plus
  rapide, nombreuses corrections pour les serveurs, les mobs, le multijoueur en LAN et les mods,
  nouveaux dessins des boutons de manette. Toutes les modifications de YOUlauncher sont gardées.
- Mise à jour conseillée pour tous ; **obligatoire pour la 1.0.1 et les versions d'avant**.

### Nintendo Switch : YOUlauncher 1.0.2

- **Le même moteur Horizon à jour** que sur PC, avec ses corrections et son rendu plus rapide.
- Testée sur le **firmware 23.0.1** avec **Atmosphère 1.12.3**.
- Mise à jour conseillée (la 1.0.1 peut attendre).

**Bon à savoir**

- **Un écran noir pendant le chargement, c'est normal** : attends, le jeu charge. N'éteins pas la
  console.
- **Les manettes ne sont pas détectées tout de suite ?** Attends un peu, elles sont détectées après
  un court moment.
- Ces problèmes, et ceux de certains serveurs 1.21.8 (Hypixel, Pika), seront sûrement corrigés,
  avec les nouvelles versions d'Horizon, dans la même mise à jour que la version Android.

## [1.0.2] — 2026-12-13

### Nintendo Switch : YOUlauncher 1.0.1

- **Premier lancement en 30 s** : le `horizon-data.bin` copié du PC avec les ressources sert
  directement sur la Switch (avant, elle le refusait et relisait les 23 000 fichiers un par un :
  plusieurs minutes sur un écran noir).
- **Un message** pendant un premier chargement long (sans `horizon-data.bin`) : ne pas éteindre
  la console.
- **L'écran « Le jeu se lance… » reste affiché jusqu'au jeu** (avant, il disparaissait au bout
  d'une seconde et laissait un écran noir pendant la préparation des shaders). S'il y a quand même
  un écran noir au démarrage : attendre, le jeu charge.
- **Le nouveau logo** dans le Homebrew Menu.

### Nintendo Switch : YOUlauncher 1.0.0

Première version publique de YOUlauncher pour Nintendo Switch, à télécharger avec cette version
(`YOUlauncher-Horizon-1.0.0.nro`). C'est un homebrew : il faut une Switch sous Atmosphère, et
**Minecraft: Java Edition sur ton compte** (les ressources du jeu se préparent sur le PC, à partir
de ta copie). Installation : voir le README.

- **Minecraft Java sur la Switch** : le moteur Horizon (Minecraft 26.3 réécrit en Rust) tourne sur
  la console, avec le son, la manette et l'écran tactile.
- **Le launcher YOUlauncher sur la Switch**, avant le jeu, comme sur PC : Jouer, Serveurs,
  Captures et mondes, Comptes et Paramètres, dans la langue de la console (français, anglais,
  espagnol, allemand, italien, portugais).
- **Serveurs** : avec la session Microsoft envoyée par le PC, ou hors ligne, au choix dans la page
  Comptes sans se déconnecter. Les serveurs avec un gros pack de ressources le chargent.
- **Jusqu'à 60 images/s**, en mode portable et sur la TV, avec trois qualités : Fluide, Équilibré,
  Image nette.
- **Mondes et packs de ressources** échangés entre le PC et la Switch par le Wi-Fi, avec un code
  et un % des deux côtés.
- **Mondes, serveurs et réglages gardés** à chaque mise à jour.
- **Mises à jour depuis la Switch** : Paramètres › Chercher une mise à jour.
- Encore à régler : sur certains serveurs 1.21.8 (Hypixel, Pika), ramasser des objets, cliquer sur
  les NPC et le chargement de certains chunks peuvent échouer.

### Windows : ajouté

- **Nouveau design du launcher** : barre d'icônes à gauche, accueil avec une grande bannière, un
  gros bouton Jouer et le choix de l'instance, actualités en cartes. **Thème clair ou sombre**
  (Paramètres › Apparence), appliqué tout de suite.
- **Nouveau logo**, aussi sur l'exécutable, le raccourci du bureau et le menu Démarrer (il
  manquait sur le raccourci).
- **Réglages du premier lancement** : au premier démarrage, YOUlauncher demande le thème, le
  dossier Minecraft du launcher officiel, s'il faut y ajouter Horizon 26.3 automatiquement, la
  langue, les notifications et les animations. À revoir dans Paramètres › Launcher officiel.
- **Page Versions officielles** : la liste des versions déjà téléchargées dans ton dossier
  Minecraft, avec **Fabric, Quilt, Forge ou NeoForge** à ajouter sur une version vanilla
  complète. Fabric et Quilt ajoutent leur profil ; Forge et NeoForge téléchargent et lancent leur
  installateur officiel. L'installation apparaît dans le launcher officiel, qui lance le jeu avec
  ton compte. Pour télécharger une nouvelle version, il faut toujours passer par le launcher
  officiel (il vérifie que tu possèdes le jeu) : un bouton l'ouvre.
- **Mods Horizon dans le launcher** : la page Mods affiche le catalogue des mods `.hmod`
  d'Horizon (celui que le jeu a téléchargé et vérifié) et les installe dans l'instance, chaque
  fichier contrôlé par son empreinte SHA-256.
- **Fenêtre « installation longue »** : la première installation du moteur Rust 26.3 (et la
  préparation de ses ressources au premier lancement) prévient que cela prend du temps.
- Paramètres : thème, dossier Minecraft, ajout automatique d'Horizon 26.3 au launcher officiel.
- **Moteur Rust installé tout seul** : il est livré à côté de l'exécutable (`engine\`) et
  YOUlauncher l'installe au démarrage dans son dossier de données, quel qu'il soit. Les instances
  Rust 26.3 d'un ancien moteur YOUlauncher passent au nouveau. Plus besoin d'« Importer le
  moteur Rust… ».
- **Nouveautés après chaque mise à jour** : au premier démarrage d'une nouvelle version, une
  fenêtre montre ce qui a changé (cette section du CHANGELOG, en français ou en anglais).
- **Mondes, serveurs et réglages gardés à chaque mise à jour** : l'installateur met à jour sur
  place sans toucher aux données ; une nouvelle copie portable reprend celles de la précédente,
  et ses instances Rust 26.3 passent au moteur livré (avant, elles cherchaient l'ancien, laissé
  dans l'autre copie).
- **Comptes > Nintendo Switch** : envoie à la Switch, par le Wi-Fi, la session Microsoft que le
  launcher officiel donne à « YOUlauncher Rust 26.3 » (gardée dans le gestionnaire
  d'identifiants de Windows, valable environ 24 h) : serveurs en ligne sur la Switch. Il envoie
  aussi, au premier lancement de la Switch, la preuve que Minecraft Java Edition est sur le PC
  (versions téléchargées par le launcher officiel et son profil Minecraft), sans ajouter de
  compte, et le skin du joueur pour sa tête dans le launcher de la Switch.
- **Tête du skin des comptes** : la barre de gauche et Comptes montrent la tête du skin : celui
  d'un compte Microsoft, le skin choisi d'un profil hors ligne, sinon celui du compte Minecraft
  qui porte ce nom.

### Corrigé

- Moteur 26.3 : en solo, le serveur intégré n'impose plus de délai à son propre joueur, comme
  vanilla. Sur une machine lente, l'entrée dans le monde finissait par « Connexion perdue : fin du
  flux ».
- Serveurs 1.21.8 : les objets avec des données d'entité (Hypixel) ne coupent plus la lecture de
  l'inventaire.
- `/twitch` répondait « commande inconnue ».
- Le catalogue des mods en jeu (registre signé d'Horizon) donnait une erreur 404.
- Packs de ressources des serveurs d'une autre version que 26.3 (Evolucraft…) : les objets
  personnalisés s'affichaient comme l'objet de base. Les packs faits avant 1.21.4 choisissent leurs
  modèles par `custom_model_data` dans `models/item/*.json` (`overrides`), ce que 26.3 ne lit
  plus ; le moteur les convertit maintenant en définition d'objet.
- Thème clair : le texte en gras était blanc sur fond blanc ; les symboles ✓ et ▾ s'affichaient
  en carrés.

### Modifié

- Moteur : les sprites animés sont redimensionnés environ 12 fois plus vite (même résultat), idée
  de OverkillLabs3/horizon-nx2.
- Moteur mis à jour avec la dernière version d'Horizon (gitlab.com/horizon-rust/horizon,
  commit `7fc2a3d`).
- Manettes : le jeu note dans son journal le nom, les identifiants et la table de chaque manette
  branchée, et les boutons qu'il ne reconnaît pas (pour corriger les manettes PS5 non reconnues).

### Retiré

- **PommeMC, RustCraft, Leafish et YOUlauncher 1.8.9** : YOUlauncher se concentre sur le moteur
  Rust 26.3 (Horizon). Les dossiers des instances déjà créées restent sur le disque.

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
