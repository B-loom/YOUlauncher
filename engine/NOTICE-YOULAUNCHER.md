# Moteur de jeu YOUlauncher — version modifiée d'Horizon

Ce dossier est le moteur Rust de YOUlauncher : une **version modifiée d'Horizon**
(« Minecraft: Java Edition 26.3 rewritten from scratch in Rust »), projet de l'équipe Horizon
(fondé par Ludovic Marie) et de ses contributeurs, publié sous la **GNU LGPL v3 ou ultérieure**
([LICENSE](LICENSE)). Le code fusionné avant le passage à la LGPL reste aussi disponible sous MIT
([LICENSES/MIT.txt](LICENSES/MIT.txt)). Les dépendances gardent leurs licences
([THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)).

- Source d'origine : `github.com/horizon-rust/horizon`, commit
  `09a272db1959ec570ef2c79f2c3c6836a3840ad5` (21/11/2026). Le dépôt est introuvable depuis le
  25/11/2026.
- Ce dossier contient la source complète du moteur tel que YOUlauncher le compile, comme la LGPL
  le demande pour une version modifiée.

## Modifications apportées par YOUlauncher (25/11/2026)

- Nom de la fenêtre du jeu : « YOUlauncher » au lieu de « Horizon » (`loading_screen.rs`,
  `no_resources.rs`, `window_handler.rs`, `split/windows.rs`).
- Icône de la fenêtre et de l'exécutable : celle de YOUlauncher
  (`crates/horizon-theme/icons/youlauncher-64.png`, `packaging/icons/youlauncher.ico`,
  `packaging/windows/exe.rs`, `crates/horizon-theme/src/lib.rs`).
- Texte d'aide (`--help`) : « YOUlauncher (moteur basé sur Horizon) ».
- Écran de chargement (`crates/horizon-client/src/ui_theme.rs`, `wordmark`) : « YOUlauncher »,
  « Minecraft en Rust natif - moteur base sur Horizon » (sans accents : la police mono du
  chargement est ASCII).
- Version affichée sur l'écran titre (`crates/horizon-client/src/title/draw.rs`) :
  « YOUlauncher 26.3 (Rust) ».
- Compilé sans les extras d'Horizon, comme `docs/forking.md` le décrit pour un fork
  (`horizon-game --no-default-features --features audio,controllers`) : pas de cosmétiques,
  de serveur officiel, de ping « je joue », de Discord ni de Play with Friends d'Horizon.
- Aucun identifiant d'application Microsoft d'Horizon n'est utilisé.

Les noms internes (crates `horizon-*`, marque réseau `horizon` des serveurs Horizon) sont gardés :
les changer casserait la compatibilité réseau et n'apporterait rien au joueur.

## Serveurs Minecraft 1.8.9 (26/11/2026)

- Nouveau `crates/horizon-protocol/src/adapter/v1_8/` : le moteur rejoint les serveurs 1.8 à 1.8.9
  (protocole 47). Ce module termine le protocole 1.8 et parle 26.3 au jeu, dans les deux sens :
  connexion, configuration (registres et tags du serveur intégré du jeu, `legacy_1_8_world` dans
  `game/network/lan/sync.rs`), chunks, entités, métadonnées, inventaires, chat, scoreboard,
  équipes, titres, bordure du monde, sons. Les blocs et items 1.8 passent par les datafixers du
  jeu (`datafix::legacy_block_state`, ajouté dans `horizon-world`).
- `ServerVersion::V1_8` ; les serveurs 1.8 sont joignables sans `HORIZON_OLDER_SERVERS`
  (`net::older_server_joinable`), les autres versions anciennes restent derrière cette option.
- Option de lancement `--name` (nom du joueur sans compte, serveurs hors ligne seulement).

## Homes (30/11/2026)

- Option « Homes » dans Créer un monde, onglet Jeu (`title/create_world.rs`, `WorldOptions::homes`) :
  le monde reçoit `youlauncher_homes.json`, dont la présence active l'option
  (`game/world/world_loading.rs`, `game/interface/chat.rs`).
- Commandes `/sethome [nom]`, `/home [nom]`, `/delhome [nom]`, `/homes`, pour tous les joueurs
  (`horizon-command/src/vanilla.rs` : `set_homes_commands`, `homes_commands` ;
  `game/administration/commands/homes.rs`). 20 homes par joueur, gardés par nom de joueur, dans
  toutes les dimensions. Textes `youlauncher.homes.*` (anglais, français).

## Sauvegardes sans écriture forcée (30/11/2026)
- `horizon-client/src/save.rs` : `set_sync_chunk_writes` (`sync-chunk-writes`). Désactivé par le
  serveur intégré (`game/world/integrated.rs`), comme `MinecraftServer.forceSynchronousWrites` du
  jeu officiel : les régions écrites ne sont plus flushées une par une ; celles qui restent sont
  flushées quand le dossier est libéré (`save/writes.rs`, `Drop for SaveDir`). Un serveur dédié
  garde le flush (défaut).

## Nintendo Switch (02/12/2026)
- Portage en cours vers la Switch (homebrew, `../switch/`), où le système s'appelle Horizon OS
  (`target_os = "horizon"`).
- `horizon-threads` : mimalloc n'est plus une dépendance sur Horizon OS (il lui faut `mmap` ou
  `VirtualAlloc`). Le type `Backing` (`src/lib.rs`) est le tas sous tous les allocateurs de la crate :
  mimalloc partout ailleurs, `switch_heap::SwitchHeap` sur la Switch (03/12/2026) : le tas de
  newlib donné par libnx (`std::alloc::System`), les blocs de 520 octets au plus gardés par thread
  par le homebrew (`../switch/crates/nx-sys/src/tcache.c`), newlib n'ayant qu'un verrou.
  `alloc_count.rs`, `allocation_count.rs`, `capped.rs` et `heap_census.rs` passent par lui.
  Sur la Switch, `allocator_stats::live_bytes` et `allocator_commit` ne mesurent rien (`None`,
  `(0, 0)`). Rien ne change sur PC.
- `horizon-guest-stack/src/guest_stack_constants.rs` : sur Horizon OS, piles invitées de 6 Mo
  (+ 1 Mo de marge) au lieu de 128 Mo (+ 8 Mo) : libnx prend toute la pile d'un thread dans le tas,
  et aucun mod ne tourne sur la Switch.
- Vulkan retiré sur Horizon OS (OpenGL ES seulement) : la fonction `vulkan` de wgpu passe dans une
  table `[target.'cfg(not(target_os = "horizon"))'.dependencies]` de `horizon-client`,
  `horizon-client-lib`, `horizon-client-render` et `horizon-hdr` ; `horizon_hdr::open_vulkan_device`
  renvoie `None` sur Horizon OS.
- `third_party/wgpu-hal` : alias `horizon_os`, `static_egl`, `wayland` (`build.rs`). Sur la Switch,
  EGL de switch-mesa lié en statique (`khronos-egl` `static`, plus de `libloading`), affichage par
  défaut pour une fenêtre `AndroidNdk` (le `NWindow*` de libnx, voir `switch/third_party/winit`),
  surface à double tampon, pas de Wayland, pas de RenderDoc (bibliothèque dynamique).
- `horizon-client/src/entry.rs` : `prepare_command`, pour une plate-forme sans ligne de commande ni
  `current_exe` (le homebrew passe le chemin et les arguments) ; pas de holder de mods ni de
  capture de sortie sur Horizon OS (`horizon-mod-package` sans `runtime-process` là-bas) ; pas de
  `setrlimit`.
- `horizon-client-render/src/spans.rs` : pas d'horloge CPU par thread sur Horizon OS.
- `horizon-world/src/native_load_context.rs` : les réglages des mods natifs sont refusés sur Horizon
  OS (pas d'`openat`), comme sur les systèmes autres qu'Unix et Windows.
- `horizon-mod-surface/src/child.rs` : pas de `setrlimit` sur Horizon OS.
- Les dépendances `rustix` des tables `cfg(unix)` de `horizon-client`, `-lib`, `-render` et
  `horizon-world` excluent Horizon OS.
- `horizon-client/src/game/runtime/launch_options.rs` et `horizon-client/src/mod_content.rs` :
  `current_exe` échoue sur Horizon OS ; les ressources viennent alors de `--resources`, et
  l'empreinte du build de son numéro de version.
- `horizon-client-render/src/level_loading.rs` : l'arrondi vers le haut de la barre de chargement
  est écrit sans `f32::ceil` (même résultat) : LLVM en fait l'instruction FCVTPS en forme scalaire
  vectorielle, que l'émulateur Ryujinx ne connaît pas.
- Synchronisation d'un dossier après un renommage (`horizon-client/src/save.rs` `sync_folder`,
  `horizon-world/src/fs_sync.rs`, `horizon-server-files/src/durable.rs`,
  `horizon-server/src/prune/transaction.rs`) : rien sur Horizon OS, comme sur Windows. libnx ne
  sait pas ouvrir un dossier comme un fichier (`open` échoue avec ENOENT) : chaque sauvegarde des
  progrès et des statistiques d'un joueur finissait sinon en erreur, le fichier déjà écrit.

## Liaison mémoire du solo comme vanilla (03/12/2026)
- `horizon-client/src/lan/conn.rs` : la connexion en mémoire du joueur d'un monde solo n'a plus de
  délai de lecture (10 s pendant la connexion, 30 s ensuite) ni de délai d'écriture
  (`wait_limit`). Vanilla n'en met pas : `Connection.configureInMemoryPipeline` n'ajoute pas de
  `ReadTimeoutHandler`. Les connexions réseau gardent les leurs.
- `horizon-client/src/lan/hub.rs` : le propriétaire d'un monde solo n'est plus déconnecté
  (« Délai d'attente dépassé ») quand il ne répond pas aux keep-alive : vanilla 26.3 saute
  `keepConnectionAlive` pour lui (`isSingleplayerOwner`).
- Sur une machine lente (la Switch, un émulateur), le serveur intégré coupait sinon son propre
  joueur pendant l'entrée dans le monde (« Connexion perdue : fin du flux »).

## Switch : idées des portages voisins (03/12/2026)
- `horizon-hooks/src/lib.rs` : nouveau point d'accroche `Hooks::playing`, appelé quand le joueur
  entre dans un monde affiché ou en sort (titre, écrans de chargement, menu par-dessus le monde) ;
  `engine::playing`, appelé par `horizon-client/src/game/runtime/activity.rs` (`report_activity`)
  avec le même test que le temps d'image compté par l'affichage des performances. Sans point
  d'accroche enregistré (le PC), rien n'est appelé. Le homebrew s'en sert pour couper le boost du
  processeur (`../switch/crates/youlauncher-switch/src/switch/boost.rs`).
- `horizon-client-render/src/options_file.rs` : sur Horizon OS, distances de rendu et de simulation
  limitées à 12 (`MAX_RENDER_DISTANCE`, nouveau `MAX_SIMULATION_DISTANCE`, utilisé par
  `options_ui.rs`). Mesure de Horizon NX (KoHaku743/horizon-nx) sur console : avec les 3 Gio
  d'une application, à 30 le tas est plein en cinq minutes et le GPU est perdu. Sur PC, toujours 128 et 32.
- `horizon-client-render/src/sprites.rs` : `resized_pixels` calcule une seule fois les colonnes
  sources et copie les lignes répétées (`copy_within`) au lieu de lire chaque pixel. Même résultat
  (test `resized_pixels_picks_as_the_per_pixel_loop`), environ 12 fois plus rapide sur PC pour une
  image de 64 à 256 pixels. Idée de OverkillLabs3/horizon-nx2. Vaut aussi sur PC.

## Switch : canal de contrôle sans copie de socket (03/12/2026)
- `horizon-client/src/control.rs` (`serve`) : lit les commandes et y répond par la même connexion
  (`BufReader::get_mut`) au lieu d'en faire une copie (`TcpStream::try_clone`). libnx (la Switch)
  ne sait pas dupliquer un socket : la connexion se refermait aussitôt. Même comportement sur PC.
