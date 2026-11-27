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
