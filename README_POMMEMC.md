# PommeMC dans YOUlauncher

[PommeMC](https://github.com/PommeMC/Client) est un client Minecraft: Java Edition non officiel
écrit en Rust et Vulkan par Purdze et les contributeurs de PommeMC. Son jeu est la 26.3 ; il
rejoint les serveurs de **1.20 à 26.3** (il traduit leur protocole) et a un solo intégré
(SteelMC). YOUlauncher n'est ni affilié à PommeMC ni approuvé par ses auteurs : il le compile
depuis un clone séparé, lui prépare les fichiers officiels de la 26.3 et le lance.

## Licence

- PommeMC : **GPL-3.0-or-later** (`LICENSE`, copié dans `pomme\LICENSE` à côté de YOUlauncher.exe).
- `pomme-singleplayer` (le solo) lie SteelMC : **AGPL-3.0-or-later** (`pomme\LICENSE-SteelMC`).
- Les autres dépendances : `pomme\THIRD_PARTY_LICENSES.md`.
- Le code de PommeMC reste dans son clone (`D:\Projet\Minecraft\PommeMC`), séparé du launcher.
- Toute publication d'un PommeMC modifié (la branche `youlauncher-fixes`, ou une version
  portable de YOUlauncher qui contient `pomme\`) doit rester sous GPL (AGPL pour le solo),
  **avec son code source**.

Ni YOUlauncher ni PommeMC ne contiennent de fichier de Mojang : la 26.3 est téléchargée chez
Mojang (vérifiée par hash) dans le dossier de données de YOUlauncher.

## Compiler PommeMC (Windows)

Outils (les mêmes que pour RustCraft et le moteur Rust 26.3) :

- Rust avec rustup : la toolchain nightly épinglée par PommeMC (`rust-toolchain.toml`) est
  installée automatiquement ; pour l'installer d'avance :

  ```powershell
  rustup toolchain install nightly-2026-08-21 --profile minimal --component rustfmt,clippy,rust-src
  ```

- gcc, cmake et ninja de WinLibs dans `D:\Projet\Minecraft\horizon-build\tools\mingw64\bin`
  (autre dossier : paramètre `-Work`) ;
- Python 3 dans le PATH (shaderc, et la récupération d'OpenAL Soft) :

  ```powershell
  python --version
  ```

Pas besoin du SDK Vulkan : PommeMC charge `vulkan-1.dll` (installée avec le pilote graphique)
au démarrage et compile ses shaders avec shaderc, construit depuis ses sources. OpenAL Soft
(les natives LWJGL publiées par Mojang, sha256 épinglé par PommeMC) est téléchargé par le script
et embarqué dans l'exe : rien à installer.

Cloner PommeMC avec son sous-module SteelMC (une seule fois), puis passer sur la branche des
corrections :

```powershell
git clone --recurse-submodules https://github.com/PommeMC/Client D:\Projet\Minecraft\PommeMC
```

```powershell
git -C D:\Projet\Minecraft\PommeMC switch youlauncher-fixes
```

Compiler et installer à côté de YOUlauncher.exe (`target\release\pomme\`) :

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build-pomme.ps1
```

La première compilation dure environ 25 minutes ; celle de SteelMC télécharge le serveur 26.3
de Mojang pour en extraire ses données (dans le clone, jamais dans un dépôt).

## Mettre à jour PommeMC

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build-pomme.ps1 -Update
```

Récupère `origin/main` (fusion dans la branche courante, annulée en cas de conflit), met à jour
SteelMC, recompile et réinstalle. La version installée (branche, commit, date) est dans
`pomme\version.txt` ; YOUlauncher l'affiche à la création d'une instance et au survol du badge.
YOUlauncher lance PommeMC avec `--no-update` : sa mise à jour automatique reste coupée, c'est
ce script qui le met à jour.

## Jouer

1. **Jouer** > onglet **PommeMC** > **Nouvelle instance** > **Créer et installer** :
   YOUlauncher télécharge la 26.3 officielle.
2. **JOUER** sur l'instance.

YOUlauncher lance `pomme-client.exe` avec :

- `--game-dir instances\pomme\<id>\minecraft` : options, serveurs, mondes solo, captures,
  journaux et packs de ressources de l'instance ;
- `--assets-dir` : le stock de ressources partagé de YOUlauncher (PommeMC y trouve tous les
  objets de la 26.3 et y ajoute son `indexes\26.3.json`) ;
- `--versions-dir instances\pomme\.data\versions` : là où PommeMC extrait sa propre copie du
  jar 26.3 au premier lancement (séparée des autres clients) ;
- `--no-update`, la taille de fenêtre de l'instance, et `--quick-access-multiplayer` quand tu
  rejoins un serveur depuis la page Serveurs.

### Compte Microsoft

Un build release de PommeMC joue toujours avec le compte connecté **dans son propre menu** et
ignore volontairement un compte passé en ligne de commande. YOUlauncher ne lui transmet donc
pas le sien : au premier lancement, PommeMC affiche « Pomme needs a Minecraft account » ;
clique **Sign In** et connecte le compte Microsoft qui possède Minecraft. Ses jetons restent
dans le Gestionnaire d'identification de Windows, gérés par PommeMC seul.

Les journaux : `instances\pomme\<id>\logs\youlauncher-latest.log` (sortie complète) et la vue
**Journal** de YOUlauncher ; ceux de PommeMC dans le dossier `logs` de l'instance.

Ce qui marche ou non dans PommeMC lui-même : `BUGS_POMMEMC.md`.
