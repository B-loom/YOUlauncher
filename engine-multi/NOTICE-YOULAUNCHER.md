# YOUlauncher changes to Leafish

This folder is [Leafish](https://github.com/Lea-fish/Leafish) (commit `784d76f`, 07/07/2024), a
multi-version Minecraft-compatible client written in Rust, forked from Stevenarella. Authors:
Thinkofdeath (Matthew Collins), iceiix, terrarier2111 and the Leafish and Stevenarella
contributors. License: MIT or Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`). YOUlauncher is not
affiliated with the Leafish project.

Changes made by YOUlauncher:

- `src/main.rs`:
  - `--launcher-session` reads the player's session (`name`, `uuid`, `access_token`) as one JSON
    line on standard input. The token is not on the command line. Leafish already never writes
    Microsoft accounts to `accounts.cfg`. The client then opens the server list instead of its
    own account screen.
  - `--game-dir` keeps settings, servers, logs and caches in the instance folder.
  - `--server host:port` joins a server once the resources are loaded.
  - Window title "YOUlauncher".
- `resources/assets/leafish/logo/logo.txt`, `resources/icon*.png`: YOUlauncher logo and icon.
- `src/server/mod.rs`, `protocol/src/protocol/packet.rs`: left click attacks the entity under the
  crosshair (UseEntity in each version's format, 3-block reach, blocks in front stop it), which
  Leafish did not do yet.
- `src/paths.rs`: the `--game-dir` override.
- `src/resources.rs`:
  - assets are read from `objects/` next to the given index, instead of `./objects`;
  - `Manager::is_idle`.

YOUlauncher starts the program as `youlauncher-multi.exe` (`packaging\build-multi.ps1`) and gives
it the official 1.19.2 client jar and assets, downloaded from Mojang and hash-checked.

## Minecraft 1.19.2 (27/11/2026)

- `src/world/chunk/*`, `src/world/mod.rs`, `src/chunk_builder.rs`: a column holds 24 sections, y -64
  to 319, for every version (the older versions fill y 0 to 255); 1.18+ paletted chunks and 1.17+
  light bit sets (`load_chunk_118`, `update_light_118`).
- `protocol/src/protocol/versions/v1_19_2.rs` (ids from PrismarineJS minecraft-data, MIT) and the
  1.17 to 1.19.2 packets of `packet.rs` and `mapped_packet.rs`: login with the 1.19 fields, join
  game and respawn with dimension names, chunks, light, teleport with dismount, system and player
  chat (read, and sent unsigned), titles, action bar, window items and slots with state ids,
  effects, attributes, sounds with seeds, block entities, block action sequences.
- `src/entity/versions/mapping1_19_2.rs`, `src/inventory/material/versions/mapping1_19_2.rs`:
  1.19.2 entity and item ids (minecraft-data).
- `protocol/src/types/metadata.rs`: 1.19 metadata types and poses (no panic on unknown ones).
- `src/screen/title.rs`: a title screen (Solo, Multijoueur, Options, Quitter) the game opens on;
  disconnections come back to it. `src/screen/server_list.rs`: a back button.
- `src/solo.rs`: Solo starts `youlauncher-world` (YOUlauncher's 1.19.2 server in Rust, on Valence,
  `engine-server/`) on a free local port and joins it; it stops with the game.
- `src/server/mod.rs`: a server may list the player before their entity exists.
