# Moteur de jeu YOUlauncher — version modifiée d'Horizon

Ce dossier est le moteur Rust de YOUlauncher : une **version modifiée d'Horizon**
(« Minecraft: Java Edition 26.3 rewritten from scratch in Rust »), projet de l'équipe Horizon
(fondé par Ludovic Marie) et de ses contributeurs, publié sous la **GNU LGPL v3 ou ultérieure**
([LICENSE](LICENSE)). Le code fusionné avant le passage à la LGPL reste aussi disponible sous MIT
([LICENSES/MIT.txt](LICENSES/MIT.txt)). Les dépendances gardent leurs licences
([THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)).

- Source d'origine : `gitlab.com/horizon-rust/horizon` (aussi `github.com/horizon-rust/horizon`),
  commit `5a6fe87d42f87d1792da15f8996004d6e46e6bfe`, fusionné le 14/12/2026 dans YOUlauncher 1.0.3
  (Switch 1.0.2). Avant : commit `7fc2a3d3f2bdd3dfc1516c8d0e3c92de5fdc02ba`, fusionné le
  09/12/2026 dans YOUlauncher 1.0.2.
  Avant : `github.com/horizon-rust/horizon`, commit `09a272db1959ec570ef2c79f2c3c6836a3840ad5`
  (21/11/2026), dépôt introuvable depuis le 25/11/2026.
- Ce dossier contient la source complète du moteur tel que YOUlauncher le compile, comme la LGPL
  le demande pour une version modifiée.

## Modifications apportées par YOUlauncher (25/11/2026)

- 1.0.3 (14/12/2026) : fusion d'Horizon `5a6fe87`. Modifications reportées sur le nouveau code :
  `StartupPackages` clonable (`horizon-mod-package/src/selection.rs`) et gardé pour une autre
  partie dans le même processus (`entry.rs`) ; enregistrement des types de features dans le bloc
  fait une seule fois (`game.rs`) ; dernier recours de l'atlas de la Switch après la réduction par
  moitié d'Horizon (`hud.rs`) ; canal de contrôle sans copie de socket avec la détection de
  déconnexion d'Horizon (`control.rs`) ; `sync-chunk-writes` avec le suivi des écritures d'Horizon
  (`save.rs`) ; délais LAN de la Switch (`lan/conn.rs`) ; boutons sans nom dans le journal
  (`pad/hardware.rs`) ; version annoncée des serveurs plus anciens (`net.rs`).

- 1.0.2 (09/12/2026) : `/twitch` reconnu par le chat (`game/interface/chat.rs`) ; registre signé
  des mods rafraîchi (`mod_registry.rs`) ; manettes décrites dans le journal
  (`game/interface/pad/hardware.rs`) ; `overrides` `custom_model_data` des packs de ressources
  d'avant 1.21.4 lus comme une définition d'objet (`horizon-assets/src/item_model/legacy_overrides.rs`,
  `horizon-client/src/item_render.rs`).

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

## Switch : priorité des threads et temps CPU par thread (07/12/2026)
- `horizon-threads/src/lib.rs` (`favour_current`, `favour`) : sur Horizon OS, le thread de rendu,
  le thread du serveur intégré et le thread réseau du client passent à la priorité 0x2C (celle du
  thread principal) au lieu de 0x3B (celle que libnx donne à tous les threads), quel que soit le
  nombre de cœurs (trois). Les threads de travail (génération, éclairage, maillage) restent à 0x3B,
  derrière eux. Sur PC, rien ne change (au-dessus de quatre cœurs, comme avant).
- `horizon-threads/src/lib.rs` (`thread_cpu`) : sur Horizon OS, le temps CPU du thread vient du
  noyau (`svcGetInfo`, `InfoType_ThreadTickCount`, 19,2 MHz). Le profileur (`spans`) sépare alors
  le temps de calcul du temps passé à attendre, comme sur PC.

## Switch build 42 : moteur du 09/12/2026 et touches X / Y (10/12/2026)
- `horizon-client-input/src/gamepad.rs` (`Button::by_letter`) : une manette Nintendo lue par ses
  lettres échange seulement A et B ; X (en haut) et Y (à gauche) gardent l'action de leur place
  (demande des joueurs Switch). Les icônes suivent (`pad_glyph.rs` lit la même fonction).
- Code Unix du nouveau moteur gardé hors d'Horizon OS, où `rustix` n'est pas une dépendance et
  la carte SD n'a ni liens, ni droits, ni processus : `horizon-hdr` (`vulkan_multi_draw_limit`,
  pas de Vulkan) et son appel dans `horizon-client-render/src/gfx.rs` ;
  `horizon-client/src/export/process.rs` (groupe de processus) ; `export/dir.rs`
  (`check_private_writes`) ; `mod_content/root_lifetime.rs` et `studio/mcpr.rs` (drapeaux
  d'ouverture). `horizon-release-sign/src/dist_store.rs` : `uid_t` fait 16 bits sur Horizon OS.
  `horizon-server-files/src/durable.rs` (`keep_owner`) : pas de propriétaire ni de `fchown` sur la
  carte SD. `horizon-client-render/src/auth.rs` (`Session::load`) : pas de contrôle des droits du
  fichier de session (sur la carte SD tout fichier paraît lisible par tous : le compte Microsoft
  était refusé, et les serveurs en ligne comme Hypixel avec).
- Menus du jeu sur la Switch sans les options du PC : `horizon-client-render/src/graphics_ui.rs`
  (`rows`) retire plein écran, mode d'affichage, images/s en arrière-plan, API graphique, ray
  tracing et la page HDR ; `options_ui.rs` ouvre la page Commandes sur la manette, sans les pages
  Souris et Touches, et retire le sprint par double appui et les raccourcis pour quitter.
- Clavier à l'écran tactile : `horizon-client/src/osk.rs` (`press_at`), `game/interface/pad_menu.rs`
  (`pad_osk_click`) et `game.rs` : un clic ou un doigt (l'écran tactile de la Switch est la souris)
  sur une touche la tape ; sur la Switch, il s'ouvre aussi seul sur le chat et les panneaux
  touchés au doigt.
- Aide des boutons dans Affichage : `horizon-client-render/src/graphics_ui.rs` (`rows`) ajoute
  sur la Switch la ligne `PadGameplayGuide` au groupe Interface.
- Clavier et souris USB sur la Switch : `horizon-client-input/src/gamepad.rs` (`note_pc_input`,
  `pc_input_seen`), `game.rs` et `game/runtime/window_handler.rs` notent une touche ou un
  mouvement de souris venus du PC ; `options_ui.rs` montre alors les pages Souris et Touches.
- Une autre partie dans le même processus (le launcher de la Switch après « Quitter le jeu ») :
  `horizon-client/src/entry.rs` (`start`, `run_game`) ne refait pas la mise en place du processus
  (hooks, journal, rapports de plantage, environnement), et `game.rs` (`run_with`) ne refait pas
  l'enregistrement, déjà fait et figé : la partie repart à la phase Setup.
- Les ressources d'une partie gardées pour la suivante : `game/runtime/loading_screen.rs` garde
  celles de la première partie du processus et les reprend pour la même racine et les mêmes packs,
  au lieu d'en laisser fuir une copie de plus à chaque partie.
- Les textures trop grandes réduites sur la Switch : `horizon-client-render/src/sprites.rs`
  (`shrink_frames`) divise par deux, en moyennant 2×2 pixels, une image de bloc ou d'objet dont le
  grand côté dépasse 64 px, à son décodage.
- Le clavier à l'écran au toucher : `osk.rs` (`press_at`) ramène la position du doigt aux unités de
  son dessin (`ui_theme.rs`, `cursor_scale`).
- La version d'un serveur qui refuse la connexion : `net.rs` (`explain_version`) ajoute à la raison
  de la déconnexion la version annoncée par le serveur et l'option qui la choisit.
- La copie de l'atlas compressée par blocs de 4 Mio : `horizon-client-render/src/hud.rs`
  (`pack_blocks`, `unpack_blocks`), au lieu d'un seul bloc de 1,1 fois l'atlas.
- En dernier recours sur la Switch, toutes les textures des packs réduites : `hud/model_reducing.rs`
  (`layout_capping_all`, `layout_capping` partagé avec `layout_capping_mod_textures`) et `hud.rs`.
- L'atlas de l'interface plus petit sur la Switch : `horizon-client-render/src/hud.rs`
  (`MAX_ATLAS_SIZE` à 6144 sur Horizon OS, au lieu de 16384 ; `gfx.rs` note sa taille) ; au-delà, la mise en page réduit les
  images haute résolution des packs, comme elle le fait déjà au-delà de 16384.
- La fenêtre d'un avis de la plateforme dans les options : `options_ui.rs` (`show_notice`, texte
  redemandé à chaque image par `live_notice`) et `desktop.rs` (`FOLDER_STATUS`).
- Le dossier des packs sur une console : `desktop.rs` (`FOLDER_HANDLER`) laisse la plateforme
  répondre à « Ouvrir le dossier des packs » ; `options.rs` montre sa réponse dans une notification
  (`narrator.rs`, `folder_toast`).
- Le compte du joueur remplacé à chaque partie : `horizon-client-render/src/auth.rs` (`CURRENT` en
  `RwLock`, `clear_current`) et `launch_options.rs` (sans session, aucun compte), pour une deuxième
  partie dans le même processus (la Switch) lancée hors ligne.
- Une ligne `#moj_import` / `#include` suivie d'un commentaire : `core_shader.rs` (`include_id` ne
  garde que le `<...>` ou le `"..."`), comme le `GlslPreprocessor` de Minecraft.
- `entity_data` et `block_entity_data` d'un serveur 1.21.8 ou plus ancien (un compound avec son
  type dans « id ») convertis en TypedEntityData : `horizon-protocol/src/item.rs`
  (`read_untyped_entity_data`, `write_untyped_entity_data`), `adapter/ids.rs` et `adapter.rs`
  (`untyped_entity_data`), `registry.rs` (`set_builtin_names`, appelé par
  `horizon-client/src/game/network/remote/connection.rs`).

## Android (16/12/2026, pas encore publié)

- Les boucles d'événements du jeu viennent de l'application Android, que winit demande sur
  Android : `horizon-client/src/android.rs` (`APP`, `event_loop`), utilisé à la place de
  `EventLoop::new()` dans `loading_screen.rs`, `resource_loader.rs` et `no_resources.rs`.
- Le processus « holder » des mods n'existe que sur PC : `entry.rs` (`prepare_command`) ne
  l'appelle plus sur Android, comme sur la Switch.
- Le premier doigt posé sur l'écran fait la souris (déplacement, clic gauche) pour que les menus
  marchent au toucher : `horizon-client/src/android.rs` (`touch_as_mouse`), appelé par
  `window_event` dans `loading_screen.rs` (`App`) et `window_handler.rs` (`Game`). Sans effet
  hors Android.
- Les commandes tactiles en jeu : `horizon-client/src/game/interface/touch_controls.rs` (nouveau,
  compilé seulement pour Android). Un joystick à gauche (W A S D, Ctrl poussé à fond), la caméra
  en glissant ailleurs (`MouseLook::add_motion`), un appui court pour utiliser (clic droit), un
  appui tenu pour casser ou attaquer (clic gauche), des boutons sauter, s'accroupir, inventaire,
  jeter, chat et pause, et la barre d'objets au toucher ; tout passe par les touches du joueur
  (`mapped_key_event`, `mouse_mapping`). Branché dans `window_handler.rs` (les doigts vont aux
  commandes pendant qu'un monde est joué, sinon ils font la souris), `game.rs` (le dessin, après
  le HUD) et `pointer_capture.rs` (`internal_grab` : pas de pointeur à capturer sur Android).

## YOUlauncher 1.0.4, Switch 1.0.3, Android 1.0.0 (18/12/2026)

- Fullbright n'est plus retenu sur le serveur d'un autre joueur : `game/interface/options.rs`
  (`fullbright_held` rend toujours faux ; son test `fullbright_is_never_held`).
- Le logo affiché à côté du nom des joueurs YOUlauncher est un bloc d'herbe et une fusée :
  `horizon-cosmetics/src/mark.rs` (`MARK`). Les marques s'affichent aussi sur la Switch et
  Android, qui compilent sans `horizon-extras` : `game/interface/cosmetics/mod.rs` (`enabled`).
- Les crédits (`Screen::Win`) se ferment avec B ou + à la manette (`pad_menu.rs`,
  `pad_menu_button`), avec le bouton ✕ tactile sur Android (`touch_controls.rs`,
  `touch_close_shown`) et d'un toucher sur l'écran de titre de la Switch et d'Android
  (`startup_menu.rs`).
- Les messages courts du launcher (`android.rs` `NOTICE`, `notice`, `take_notice`, affichés par
  `narrator.rs`) existent aussi sur la Switch.
- Le monde ouvert en LAN laisse entrer les joueurs hors ligne quand le réglage YOUlauncher
  « LAN hors ligne » est activé (par défaut) : `youlauncher_page.rs` (`LAN_OFFLINE`,
  `lan_offline`), `game/world/integrated.rs` (pas de vérification en ligne).
- La création de monde a un onglet YOUlauncher (Homes, `/spec`) : `title/create_world.rs`
  (`TABS`, `spec`). Un monde créé sans `/spec` a un fichier `youlauncher_no_spec`
  (`world_loading.rs`), lu par `commands/spec.rs` (`OFF_FILE`).
- Textes ajoutés dans `assets/horizon/lang/en_us.json` et `fr_fr.json` (`youlauncher.*`).
- Un message du launcher pour le PC (« Ouvrir le dossier du monde » sur la Switch) :
  `title.rs` (`Alert::FromPc`).
- Sur la Switch, `game/runtime/region_cell.rs` (`put`) prouve `Game: Send` avant la fermeture du
  fil, sinon la limite de récursion du compilateur est atteinte (E0275).
- `control.rs` : pas de vérification des droits du dossier du socket de contrôle sur la Switch
  (`check_socket_dir`), où la carte SD n'a pas de propriétaire.
- La version du serveur est 26.3 par défaut au lieu d'Auto : `net.rs` (`CHOSEN`),
  `youlauncher_page.rs` (`is_default`).
- LAN : sur Windows, l'annonce et l'écoute passent par toutes les cartes réseau :
  `lan/discovery.rs` (`card_addresses`, avec `if-addrs` dans `horizon-client-lib/Cargo.toml`).
- Les succès, astuces et messages du coin haut droit s'affichent sous le compteur d'images :
  `perf_overlay.rs` (`toasts_top`), `toasts.rs`, `advancements/mod.rs`, `tutorial.rs`.
- Le logo YOUlauncher à côté de son propre pseudo, même hors ligne : `scoreboard/mod.rs`
  (`OWN_MARK`), `cosmetics/mod.rs` (`name_decoration`).
- La clé enregistrée de la version du serveur change (`youlauncherServerVersion2`) : l'ancienne,
  qui gardait Auto, est ignorée (`youlauncher_page.rs`).
- LAN : l'annonce passe aussi en diffusion sur chaque réseau (`lan/discovery.rs`,
  `card_broadcasts`).
- Le logo à côté des joueurs YOUlauncher dans un monde en LAN : l'hôte leur envoie la liste
  (`lan/marks.rs`, `lan/hub.rs` `send_youlauncher_marks`, `net.rs`, `cosmetics/mod.rs`).
- Les menus de Horizon sur la Switch et Android (`menu_look.rs`, les jetons de `horizon-game`).
- La manette parcourt le menu de l'écran titre pendant le chargement : `startup_menu.rs`
  (`menu_pad`), `loading_screen.rs`.
- Sur la Switch, la console à distance garde le démarrage normal (`resource_load.rs`,
  `synchronous_startup`).
- Le message « Ouvrir le dossier du monde » affiche l'état de l'échange et le garde ouvert :
  `title/draw.rs` (`FOLDER_STATUS`).
- LAN : sur Windows, chaque carte envoie son annonce par elle-même (`IP_MULTICAST_IF`, avec
  `socket2` dans `horizon-client-lib/Cargo.toml`) ; l'écoute continue sans le groupe multicast.
- La liste des joueurs YOUlauncher en LAN est gardée par l'hôte et limitée à 256 joueurs
  (`lan/marks.rs`, `lan/hub.rs`).
- À la manette, gauche et droite règlent les curseurs des options : `settings_shell.rs`.
- Android : un toucher ouvre le clavier sur le champ qui vient de prendre le focus (`ime.rs`).
- Sur un serveur d'une version plus ancienne, le jeu garde ses propres biomes vanilla :
  `lan/data.rs` (`client_biomes`), `game/network/remote/level_state.rs`.
- Le logo devant un pseudo est le logo de YOUlauncher en 16×16 (demi-pixels de texte) :
  `horizon-cosmetics/src/mark.rs`, `names.rs`, `horizon-hooks/src/players.rs`. L'hôte d'un monde en
  LAN retrouve l'UUID de ses invités par leur entité : `player_hooks.rs`.
- Le jeu Windows, compilé sans `horizon-extras`, montre aussi ce logo : `cosmetics/mod.rs` (`enabled`).
- Easter egg « badapple » sur le menu principal (Windows) : `startup_menu.rs`, et le menu principal
  du jeu une fois chargé : `clipboard.rs` (`title_edit`).
- Sur un serveur qui ne déplace jamais le centre de son cache de chunks (Pika), le jeu construit les
  chunks autour du joueur tant qu'il est dans la portée de ce cache : `world_update.rs`
  (`view_center`). L'état à distance dit ce qui bloque la construction : `streaming.rs`
  (`mesh_gate`), `control.rs` (`mesh_view`).
