# Jouer à Minecraft en Rust : le moteur Rust de YOUlauncher (basé sur Horizon)

YOUlauncher est écrit en Rust, mais Minecraft: Java Edition, le jeu de Mojang, est un programme
Java : il tourne forcément sur la JVM. Pour que **le jeu lui-même** tourne en Rust, YOUlauncher
a son **moteur Rust** (`engine/`), une version modifiée d'**Horizon**, la réécriture de Minecraft: Java Edition 26.3 en Rust par l'équipe Horizon (licence LGPL-3.0). Modifications : `engine/NOTICE-YOULAUNCHER.md`.

| | Instance Java Edition | Instance Rust natif |
| --- | --- | --- |
| Pendant le jeu | JVM (Java) | programme natif Rust, sans JVM |
| Versions | toutes | 26.3 (celle que suit Horizon) |
| Mods | `.jar` Fabric / Quilt | `.hmod` natifs Horizon (dossier `horizon-mods`) |
| Compte | Microsoft ou hors ligne | Microsoft : solo + serveurs ; hors ligne : solo uniquement, builds développeur |

## Pourquoi Java apparaît encore une fois

Horizon ne distribue aucun fichier de Mojang. Au premier lancement, `horizon-prepare` construit ses
ressources (textures, sons, données) depuis **ta propre copie** de Minecraft 26.3 et exécute pour
cela le générateur de données officiel de Mojang, qui est en Java (Java 25, téléchargé chez Mojang
par YOUlauncher). C'est une étape unique ; ensuite le jeu tourne sans Java.

## Obtenir un build

Le dépôt `github.com/horizon-rust/horizon` est introuvable depuis le 25/11/2026 (supprimé ou
devenu privé) : plus aucun build publié n'est téléchargeable, et l'archive Wayback ne contient que
des pages HTML. YOUlauncher garde la prise en charge des builds publiés (Versions › Moteur Horizon ›
Builds publiés sur GitHub, SHA-256 vérifié contre `SHA256SUMS`) ; elle refonctionnera si le dépôt
revient.

Le moteur se compile depuis `engine/` (commit `09a272d` d'Horizon, 21/11/2026, renommé), avec
`packaging\build-engine.ps1` (outils et sortie dans `D:\Projet\Minecraft\horizon-build`) :

- outils épinglés et vérifiés : gcc WinLibs 16.2 (même archive et même SHA-256 que le launcher
  d'Horizon) et JDK Temurin 25 (SHA-256 publié par Adoptium) ;
- `cargo build --profile fast -p horizon-game --no-default-features --features audio,controllers`
  et `-p horizon-prepare` (cible GNU, 2 tâches en parallèle pour tenir dans 8 Go de RAM ; build
  « plain » sans les services d'Horizon, comme le demande son guide de fork) ;
- `horizon-prepare compile-exporters` (petits extracteurs Java qui appellent le code de Mojang) ;
- dossier final `dist\youlauncher-engine-09a272d\` : `youlauncher-game.exe`,
  `youlauncher-prepare.exe`, `research-lock.json`, `exporters\`, licences et notices.

Puis : Versions › Moteur Rust YOUlauncher › **Importer un moteur (dossier)…**

## Jouer

1. Jouer › Nouvelle instance › Moteur **Rust natif (YOUlauncher)**.
2. **JOUER**. La première fois, YOUlauncher prépare les ressources :
   - depuis le launcher officiel s'il a Minecraft 26.3 (lance-le une fois là-bas), sinon, pour un
     compte Microsoft qui possède le jeu, depuis Minecraft 26.3 installé par YOUlauncher ;
   - jar serveur 26.3 depuis Mojang (SHA-1 vérifié), Java 25 de Mojang ;
   - `horizon-prepare --prepare --complete --progress json`, progression dans Téléchargements.
3. Lancement : `horizon-client --resources … --game-dir … --home …` avec la session Microsoft sur
   l'entrée standard (`--session-stdin`, jamais sur la ligne de commande), ou, pour un profil hors
   ligne sur un build développeur, le mode d'Horizon `--developer-single-player` (solo, pas de
   serveur ni de LAN), exactement comme le launcher d'Horizon le fait pour les builds compilés.

YOUlauncher ne passe que les options que le build annonce dans `horizon-client --launch-api`.
