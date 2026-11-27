# youlauncher-world : le monde solo 1.19.2 en Rust

`youlauncher-world` est le serveur du mode Solo du client Rust 1.19.2 de YOUlauncher. Il tourne sur
l'ordinateur du joueur, sans Java.

Il est construit sur **Valence** v0.1.0 (« 0.1.0+mc1.19.2 », 3/09/2022), un cadre pour écrire des
serveurs Minecraft en Rust, de Ryan Johnson et ses contributeurs : <https://github.com/valence-rs/valence>.
Licence : MIT (`valence/LICENSE.txt`). Le code de Valence est dans `valence/`, sans son extracteur
(un mod Java qui sert seulement à régénérer `valence/extracted/`) ni son inspecteur de paquets.

## Modifications de YOUlauncher dans Valence

- `src/client/event.rs`, `src/client.rs` : événements `InteractWithBlock` (le joueur utilise l'objet
  tenu sur un bloc, avec accusé de la séquence) et `SelectedSlot` (emplacement de la barre rapide) ;
  module `event` public.
- `src/protocol/packets/s2c.rs` : paquet `ScreenHandlerSlotUpdate` (0x13), un objet dans une case.
- `src/chunk.rs` : la lumière du ciel est envoyée pleine partout (Valence n'en calcule pas ; sans
  elle, le client dessine le monde en noir).
- `Cargo.toml` : sans section `[workspace]`.

## Le serveur (`src/main.rs`)

- Terrain : le générateur de l'exemple `terrain` de Valence (MIT), mer au niveau 62 et roche de fond.
  Ce n'est pas le générateur de Mojang : pas de biomes, de grottes, d'arbres ni de structures.
- Mode créatif : casser et poser les blocs de la barre rapide (lumineuse, terre, pierre, pavé,
  planches, bûche, verre, sable, briques). Chat entre joueurs.
- Sauvegarde : `seed.txt` et `blocks.txt` (chaque bloc changé) dans le dossier du monde.
- Pas de mobs, de survie, d'artisanat, de redstone ni de liquides qui coulent.
- S'arrête une minute après le départ du dernier joueur.
