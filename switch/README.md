# YOUlauncher Horizon pour Nintendo Switch

Homebrew Nintendo Switch (Atmosphère) qui fait tourner le moteur Horizon de YOUlauncher
(Minecraft 26.3 en Rust, `engine/`). Ce dossier contient le portage : la plate-forme Switch en
Rust avec `std`, les crates système adaptées, et l'empaquetage en `.nro` et `.nsp`.

L'état exact (ce qui est vérifié, ce qui ne l'est pas) est tenu dans la section `switch` de
`PROJECT_CONTEXT.json`, à la racine du dépôt.

## Installer les outils (Windows)

1. **devkitPro** : <https://devkitpro.org/wiki/Getting_Started>, installateur Windows, cocher
   « Switch Development ». Puis, dans le terminal MSYS2 de devkitPro :
   ```
   dkp-pacman -S switch-dev switch-mesa switch-tools
   ```
   Il faut `devkitA64` (gcc pour l'ARM 64 bits), `libnx`, `switch-mesa` (EGL et OpenGL ES) et
   `switch-tools` (`elf2nro`, `nacptool`, `npdmtool`, `build_pfs0`). Le dossier par défaut est
   `C:\devkitPro` ; s'il est ailleurs, définir `DEVKITPRO_WIN` (chemin Windows).
2. **Rust** : <https://rustup.rs>. Rien d'autre : `switch\rust-toolchain.toml` choisit la nightly
   `nightly-2026-08-21` avec `rust-src`, que rustup installe au premier `cargo`.

`cargo-nx` n'est pas utilisé : il construit pour la cible sans `std`
(`aarch64-nintendo-switch-freestanding`) avec sa propre bibliothèque, sans libnx ni OpenGL. Le
moteur Horizon a besoin de `std` (threads, fichiers, réseau) et de Mesa. Le `.nsp` qu'il produirait
est le même conteneur ExeFS que celui de `build.ps1`, fait ici avec les outils de devkitPro.

## Compiler

Depuis la racine du dépôt :

```powershell
powershell -ExecutionPolicy Bypass -File switch\build.ps1
```

Résultat :

- `dist\YOUlauncher-Horizon.nro` : pour le Homebrew Menu (hbmenu), avec icône et nom ;
- `dist\YOUlauncher-Horizon.nsp` : ExeFS (`main` + `main.npdm`), titre `0500594F554C0000`.

La première compilation copie la source de `std` dans `switch\target\std-src` (80 Mo), compile
`std` pour la Switch puis tout le client Horizon : compter une bonne demi-heure.
`-DebugBuild` compile sans optimisation ; `-Check` vérifie tout le graphe sans lier
(`-Package <crate>` pour une seule crate).

Une modification de `third_party\libc` n'atteint pas `std` d'elle-même : avec `-Zbuild-std`, Cargo
ne recompile pas `std` quand sa `libc` change. Supprimer alors
`switch\target\aarch64-nintendo-switch-libnx` (compilation complète).

## Installer sur la Switch

Il faut une Switch sous Atmosphère.

**`.nro` (le plus simple)** : copier `YOUlauncher-Horizon.nro` dans `sdmc:/switch/YOUlauncher/`
puis le lancer depuis le Homebrew Menu. Le jeu a besoin de toute la mémoire d'une application :
lancer le Homebrew Menu en maintenant **R** sur un jeu installé, pas depuis l'Album (mode applet,
mémoire réduite).

**`.nsp` ExeFS** : c'est le code seul (pas de NCA). Il se place dans
`sdmc:/atmosphere/contents/<id d'un titre installé>/exefs.nsp` : Atmosphère lance alors ce code à la
place de ce titre, en mode application. Supprimer le fichier rend le titre d'origine. Non testé sur
console : Atmosphère pourrait refuser l'identifiant du NPDM (`packaging\youlauncher-horizon.npdm.json`)
s'il diffère de celui du titre remplacé.

**Tinfoil / DBI** : ils installent un `.nsp` complet (NCA signées, avec l'icône et le nom dans le
menu HOME). `build.ps1` ne le produit pas encore : il faut l'outil `hacbrewpack` et les clés de la
console (`prod.keys`).

## Les ressources de Minecraft

Aucun fichier de Mojang n'est dans le `.nro` ni le `.nsp`. Horizon fabrique ses ressources à partir
de **votre** Minecraft: Java Edition 26.3 (`horizon-prepare`). Cette préparation fait tourner les
exporteurs Java de Mojang dans une machine virtuelle Java : elle ne peut pas se faire sur la Switch.
Elle se fait donc sur le PC, par YOUlauncher, comme pour jouer à Horizon sur PC :

1. Dans YOUlauncher, onglet Horizon, lancer une fois une instance Horizon : le launcher prépare les
   ressources dans `%APPDATA%\YOUlauncher\horizon\resources\<build>\` (environ 770 Mo).
2. Copier **le contenu** de ce dossier dans `sdmc:/switch/YOUlauncher/resources/` sur la carte SD
   (il doit contenir `horizon-resources.json`).

**Sans retirer la carte SD** : `switch\envoyer-ftp.ps1` copie les ressources (et le `.nro`) par
le Wi-Fi, vers un serveur FTP lancé sur la console (le homebrew ftpd, ou celui de sphaira) :

```powershell
powershell -ExecutionPolicy Bypass -File switch\envoyer-ftp.ps1 -Ip 192.168.1.1
```

(l'adresse affichée par le serveur FTP ; port 5000 par défaut, `-Port` sinon). Il prend le
dossier de ressources le plus récent de YOUlauncher (`-Resources` pour en choisir un autre) et
`dist\YOUlauncher-Horizon.nro` (`-SkipNro` pour ne pas l'envoyer). Un fichier déjà sur la carte
avec la même taille n'est pas renvoyé : relancer le script n'envoie que ce qui manque. Il ne
supprime rien et n'envoie jamais `horizon-data.bin` (voir ci-dessous). Les mises en garde sur le
Wi-Fi et l'emuMMC sont les mêmes que pour nxlink (« Tester sur la console depuis le PC »).
Vérifié contre un petit serveur FTP sur le PC, pas encore contre ftpd sur une console.

`horizon-data.bin` (tous les petits fichiers du dossier en un seul) ne sert pas tel quel : il note
le dossier du PC. Le premier lancement sur la Switch lit les fichiers un par un (lent sur la carte
SD) puis réécrit `horizon-data.bin` pour la Switch ; les lancements suivants le lisent.

Sans ces ressources, le homebrew affiche l'écran de test de l'étape (a) (un carré à déplacer).

Les autres fichiers, sur la carte SD :

| Chemin | Contenu |
|---|---|
| `sdmc:/switch/YOUlauncher/game/` | le dossier de jeu : mondes (`saves/`), `options.txt`, captures |
| `sdmc:/switch/YOUlauncher/home/` | journaux et rapports de plantage de Horizon |
| `sdmc:/switch/YOUlauncher/name.txt` | le nom du joueur (3 à 16 lettres, chiffres ou `_`), sinon « Joueur » |
| `sdmc:/switch/YOUlauncher/youlauncher-switch.log` | le journal du homebrew |
| `sdmc:/switch/YOUlauncher/console.log` | les messages du jeu (sortie standard) ; lancé par nxlink, ils vont au PC tant qu'il écoute, puis ici |
| `sdmc:/switch/YOUlauncher/*.prev.log` | les deux journaux du lancement précédent (ce qui a terminé une partie qui a planté) |

Le premier lancement écrit un `options.txt` et un `horizon-graphics.txt` pour la Switch :
français, 30 images/s et le préréglage graphique « Full Performance » de Horizon (distance de
rendu 6, de simulation 5, image calculée à 75 %, sans nuages ni ombres). Les autres préréglages
(Performance, Balanced, Quality, Ultra) se choisissent dans les options graphiques du jeu. Sur
la Switch, les distances de rendu et de simulation s'arrêtent à 12 (128 et 32 sur PC) : un autre
portage (Horizon NX, de KoHaku743) a mesuré sur console qu'à 30 la mémoire d'une application est
pleine en cinq minutes et que le GPU est perdu. Vos fichiers ne sont jamais remplacés ensuite. Les mondes ont le même format que ceux de
Horizon sur PC : on peut les copier d'un appareil à l'autre.

## Tester sur la console depuis le PC

`switch\test-console.ps1` tourne **sur le PC** : rien ne s'installe sur la console, et rien ne
touche à la mémoire interne (NAND). Il passe par nxlink, l'outil de devkitPro : le PC envoie le
`.nro` au netloader du Homebrew Menu, qui l'enregistre dans `sdmc:/switch/YOUlauncher-Horizon.nro`
et le lance comme n'importe quel homebrew. Le jeu renvoie son journal au PC pendant qu'il tourne.

1. Les ressources sont déjà sur la carte SD (voir plus haut).
2. La Switch et le PC sont sur le même réseau local. Sur la Switch : maintenir **R** en lançant un
   jeu (Homebrew Menu avec toute la mémoire), puis **Y** : le netloader attend et affiche son
   adresse.
3. Sur le PC, depuis la racine du dépôt :
   ```powershell
   powershell -ExecutionPolicy Bypass -File switch\test-console.ps1 -Ip 192.168.1.1
   ```
   (l'adresse affichée par le netloader ; sans `-Ip`, nxlink cherche la console). La première
   fois, le pare-feu de Windows demande d'autoriser `nxlink.exe` : réseau privé seulement.

Modes (`-Mode`) :

| Mode | Ce que fait le jeu, seul |
|---|---|
| `Monde` (défaut) | crée le monde `switch-test` (graine 1234, ou l'ouvre s'il existe), y dessine 900 images (`-WorldFrames`), sauvegarde et quitte |
| `Benchmark` | le benchmark de Horizon (`--benchmark standard`) : images/s moyennes et 1 % les plus lentes |
| `Titre` | l'écran titre, jusqu'à la limite de temps (`-Minutes`, 60 par défaut) |

La limite de temps vaut aussi pour le mode `Monde` (`--timeout-seconds`) : sans elle, le jeu
s'arrêtait après les 120 s que Horizon accorde par défaut, avant même d'entrer dans le monde.

Résultats dans `switch\target\console-tests\<date>\` : `console.txt` (chaque ligne avec l'heure
du PC) et `summary.txt` (mode mémoire de l'appli, temps de chargement, pic de mémoire, images/s
mesurées toutes les 30 s, rapport du jeu, erreurs). Garder la fenêtre ouverte jusqu'à la fin : si
le PC n'écoute plus, le jeu s'arrête au message suivant qu'il veut écrire.

Sans PC, les mêmes options se donnent dans `sdmc:/switch/YOUlauncher/args.txt` (une par ligne,
lu seulement si rien n'est passé au lancement) ; le supprimer pour jouer normalement.

**emuMMC et bannissement.** Le Wi-Fi est nécessaire pour nxlink. Le script ne parle qu'à la
console sur le réseau local, et le jeu ne contacte pas Nintendo ; mais le système de la console,
lui, peut contacter Nintendo dès qu'il a le Wi-Fi. Avant de connecter l'emuMMC, vérifier que les
serveurs de Nintendo y sont bloqués : Atmosphère les redirige par défaut vers la console elle-même
(son « DNS MITM »), ce que l'outil 90DNS Tester permet de contrôler. Ne jamais faire ces essais
sur la sysMMC (la console d'origine).

## Contrôles

| Manette | En jeu | Dans les menus |
|---|---|---|
| Stick gauche | se déplacer | déplacer le curseur |
| Stick droit | regarder | faire défiler |
| ZR | casser, frapper (clic gauche) | clic gauche |
| ZL | poser, utiliser (clic droit) | clic droit |
| A | sauter | clic gauche |
| B | s'accroupir | retour (Échap) |
| X | inventaire | Maj (clic avec Maj) |
| Y | jeter l'objet | clic droit |
| L / R | objet précédent / suivant | |
| Clic stick gauche | courir | |
| Clic stick droit | changer de vue (F5) | |
| Croix haut / bas / gauche | chat / échanger les mains / joueurs | |
| + | pause | retour |
| − | masquer l'interface (F1) | |

L'écran tactile sert de souris (un doigt = clic gauche), pratique pour l'inventaire. Un clavier
et une souris USB marchent comme sur PC.

## Comment c'est construit

- `targets\aarch64-nintendo-switch-libnx.json` : cible Rust « Horizon OS » (le système de la
  Switch) avec `std`, sur la newlib de devkitA64 et libnx. La cible officielle
  `aarch64-nintendo-switch-freestanding` n'a pas de `std`.
- `third_party\` : `libc` portée sur libnx (vérifiée à la compilation contre ses en-têtes), `winit`
  avec une plate-forme Switch, et les crates système qui prenaient Horizon OS pour la 3DS
  (`third_party\README.md`).
- `build.ps1` compile `std` depuis sa source (`-Zbuild-std`) avec cette `libc`, puis le jeu. Sur la
  copie de la source de `std`, il change deux réponses sur Horizon OS en aarch64 : les verrous de
  fichiers sont accordés (un seul processus sur la Switch) et `available_parallelism` vaut 3.
- `crates\nx-sys` : les fonctions de libnx utilisées, et celles que `std` appelle mais que libnx n'a
  pas (`getrandom`, `sysconf`, `fchmodat`, `pread`, `pwrite`). Il remplace aussi, à l'édition de
  liens, les clés pthread de devkitPro (quelques dizaines, le jeu en demande plus) par une table
  par thread, et `rename`, qui sur la Switch refuse de remplacer un fichier existant : le jeu
  enregistre en écrivant un fichier temporaire puis en le renommant par-dessus l'ancien.
- Les verrous : `malloc` de newlib n'a qu'un verrou, et un verrou de libnx disputé appelle
  aussitôt le noyau. Les allocations de Rust passent par un cache par thread
  (`crates\nx-sys\src\tcache.c`, compilé par gcc pour son `__thread`) : sur la Switch, le tas du
  moteur (`engine\crates\horizon-threads\src\switch_heap.rs`, sous l'allocateur global du jeu)
  appelle `nx_rust_malloc` et `nx_rust_free`. Le code C (Mesa, libnx) garde
  le `malloc` de newlib tel quel : avec le cache devant tous les `malloc`, Ryujinx s'arrêtait à
  l'entrée dans le monde sur une erreur du GPU. `nx-sys` fait aussi réessayer un
  `pthread_mutex_lock` disputé quelques fois avant de dormir. Mesuré dans Ryujinx (`selfcheck.rs`
  refait ces mesures au démarrage, dans `youlauncher-switch.log`) : `malloc`+`free` sur 3 threads
  passe d'environ 8 µs à environ 0,1 µs.
- Ryujinx lit les 8 octets à l'adresse du pointeur de thread de libnx + 0x1A8 comme le nom du
  thread (le SDK de Nintendo l'y range). Si ces octets ne forment pas une adresse valide, il
  boucle dans son gestionnaire d'accès invalide jusqu'au dépassement de pile (plantage
  `0xc00000fd` au démarrage). Ils tombent dans le tampon de chemins de libnx
  (`__nx_dev_path_buf`), à 360 caractères du début : le cache de `malloc` est donc un symbole TLS
  « common », rangé après les variables par thread de libnx pour ne pas les déplacer.
- `crates\youlauncher-switch` : le homebrew. `src\switch\game.rs` démarre Horizon comme le fait
  `horizon-mod-host` sur PC, sans les mods : ni bibliothèques dynamiques ni compilation de code à
  l'exécution (wasmtime) sur la Switch.
- Le moteur (`engine/`) n'est modifié qu'aux endroits notés dans `engine/NOTICE-YOULAUNCHER.md`,
  presque tous conditionnés à `target_os = "horizon"`. Deux valent aussi sur PC sans y changer ce
  que fait le jeu : le point d'accroche `playing` (rien n'est appelé sans homebrew) et le
  redimensionnement plus rapide des sprites (même résultat).

**Son.** Horizon joue le son avec cpal, qui n'avait pas de moteur pour la Switch :
`third_party\cpal-0.16.0` en ajoute un (`src\host\horizon`), sur le service audout de libnx
(`crates\nx-sys\src\audio.c`) : 48 kHz, stéréo, 16 bits, quatre tampons de 21 ms. Dans Ryujinx,
la sortie s'ouvre (« audio output Nintendo Switch (48000 Hz, 2 channels, i16) » dans
`home\logs\latest.log`) et les sons du monde sont décodés ; à écouter sur la console.

**Processeur pendant les chargements.** `src\switch\boost.rs` demande le mode « chargement » de
Nintendo (`appletSetCpuBoostMode`, celui des écrans de chargement des jeux : processeur à
1785 MHz au lieu de 1020, GPU au minimum), sans surcadençage. Il est actif dès le démarrage,
puis s'arrête au premier bouton, stick ou toucher dans les menus (le GPU au minimum dessine les
menus lentement) ou quand le monde s'affiche. Il revient pendant le chargement d'un monde. Il
n'existe qu'en mode application (Homebrew Menu lancé en maintenant R sur un jeu). Un fichier vide
`sdmc:/switch/YOUlauncher/no-boost` le désactive, pour comparer. Le journal
`youlauncher-switch.log` note chaque changement (`boost: on…`, `boost: off after … s`). Ryujinx
accepte le mode mais n'émule pas les fréquences : le gain reste à mesurer sur console (Horizon NX
annonce 88 s au lieu de 174 s pour ses ressources).

**Rendu : OpenGL ES 3.2 par EGL (switch-mesa), pas deko3d.** Horizon dessine avec wgpu, qui a un
moteur OpenGL ES/EGL (celui d'Android) mais rien pour deko3d. OpenGL ES garde le moteur de rendu
de Horizon et les mêmes sources que sur PC (où wgpu passe par Vulkan ou DirectX 12). deko3d serait
plus rapide mais demanderait d'écrire un moteur wgpu complet : une piste si OpenGL est trop lent.
Deux autres portages (Horizon NX et horizon-switch, plus bas) passent par Vulkan, avec le pilote
NVK d'une version plus récente de Mesa : plus rapide selon eux, mais c'est un autre moteur de rendu
et une autre Mesa, un chantier à part.

## Projets voisins

D'autres portages de Horizon sur la Switch existent. Ce qui en a été repris ici, et sous quelle
licence :

| Projet | Ce que c'est | Repris ici |
|---|---|---|
| [Lciarallo/horizon-nx](https://github.com/Lciarallo/horizon-nx) (GPL-3.0) | Switch 1, même pile que celle-ci (libnx, switch-mesa, OpenGL ES) | le moteur de son de cpal (`third_party\cpal-0.16.0\src\host\horizon`, `crates\nx-sys\src\audio.c`), copié avec mention de la source ; ses correctifs de stabilité vus sur console (débordement de `libdrm_nouveau`, threads détachés jamais libérés, sortie avec des threads en cours) et son journal de blocage restent à faire, à tester sur une vraie console ; l'idée de l'envoi par FTP |
| [KoHaku743/horizon-nx](https://github.com/KoHaku743/horizon-nx) « Horizon NX » (LGPL-3.0) | Switch 1, rendu Vulkan (NVK), réglé sur console | quand passer le processeur en mode « chargement » (`src\switch\boost.rs`), la limite de 12 pour les distances, les réglages déjà présents (masquage des entités et des particules, 3 threads de travail) |
| [OverkillLabs3/horizon-nx2](https://github.com/OverkillLabs3/horizon-nx2) (LGPL-3.0) | correctif de Horizon NX pour la Switch 2 | le redimensionnement plus rapide des sprites animés (réécrit dans `engine\`, voir `engine\NOTICE-YOULAUNCHER.md`) ; le reste vise le matériel de la Switch 2 |
| [MakrSas/horizon-switch](https://github.com/MakrSas/horizon-switch) (MIT) | Switch 1, rendu Vulkan (NVK) | rien pour l'instant : la piste Vulkan |
| [DuduSync/horizon-ports](https://github.com/DuduSync/horizon-ports) (sans licence) | correctifs pour horizon-switch, documentation en portugais | rien : sans licence, son code ne peut pas être repris |
| [Djihads80/horizon-nx-launcher](https://github.com/Djihads80/horizon-nx-launcher) | lanceur sur la console pour Horizon NX (instances, Modrinth, compte Microsoft) | rien : ici, le launcher reste YOUlauncher sur PC |

**Licence.** Le code de Lciarallo/horizon-nx est sous GPL-3.0 : le `.nro` et le `.nsp` qui le
contiennent doivent donc être distribués sous GPL-3.0, sources comprises. Le reste de cpal garde
sa licence Apache-2.0 (`third_party\README.md`), le moteur la LGPL-3.0 de Horizon.

## Limites connues

- Le son n'a été vérifié que dans Ryujinx : la sortie s'ouvre et les sons sont décodés. Il reste à
  l'écouter sur la console.
- En quittant, après la sauvegarde, le processus plante dans Ryujinx : un thread écrit encore dans
  un fichier pendant la fin du processus (`_write_r`, accès à l'adresse 0). Le monde est déjà
  sauvegardé à ce moment-là. Lciarallo/horizon-nx a vu le même problème sur console et termine
  tout le processus pour l'éviter. Ce correctif, et ceux du débordement de `libdrm_nouveau` et
  des threads détachés, seront testés sur une vraie console.
- Une fois sur trois essais dans Ryujinx, la sortie s'est bloquée pendant la sauvegarde : le
  joueur et `level.dat` ont été écrits, pas les chunks, et `session.lock` n'a pas été libéré.
  La cause n'est pas encore trouvée.
- Pas de mods (voir plus haut).
- La préparation des ressources se fait sur un PC.
- Premiers essais sur une vraie console (Atmosphère, emuMMC, 3 décembre 2026) : le jeu démarre
  en mode application (3189 Mio pour le processus), OpenGL passe par Mesa 20.1 (NV120), le son
  s'ouvre. Lancé depuis le Homebrew Menu : écran titre après 3 min 23 s, 18 à 60 images/s dans
  les menus, pic de 1658 Mio. En mode `Monde` par nxlink : ressources prêtes en 7 min 23 s
  (le monde se prépare en même temps), monde affiché après 14 min 25 s, puis **0,6 image/s** en
  moyenne (2 au mieux), pic de 1087 Mio. Après une à deux minutes, la console refuse de créer de
  nouveaux threads (`Not enough space (os error 12)` : son, tri des particules) : libnx ne
  libère jamais un thread détaché, et la limite de threads du processus est atteinte. Le
  correctif (les threads détachés terminés sont rejoints) est en cours de vérification.
- Dans l'émulateur Ryujinx, sur un PC modeste : ressources prêtes en 6 min au lieu de 11 s sur PC,
  monde existant prêt en 14 min, 0,5 à 1 image/s en jeu. Vérifié là : menus et options en
  français, création, sauvegarde et rechargement d'un monde, déplacement, caméra, saut,
  inventaire, pause, tactile. Pas encore essayé : casser et poser des blocs, combat, clavier et
  souris USB.
- Mémoire : en jeu, environ 1,1 Gio utilisés (pic 1,3 Gio) dans Ryujinx, pic de 1,1 Gio dans un
  monde sur la console ; une application dispose d'environ 3,2 Go.
- Le message « Saving world... » pendant la sauvegarde reste en anglais (comme sur PC).
