# RustCraft 1.8.9 dans YOUlauncher

[RustCraft](https://github.com/RustCraftMC/RustCraft-Public) est un client Minecraft: Java Edition
1.8.9 non officiel écrit en Rust (protocole 47, rendu Vulkan ou Direct3D 12) par l'équipe
RustCraft. YOUlauncher n'est ni affilié à RustCraft ni approuvé par ses auteurs : il le compile
depuis un clone, lui prépare les fichiers de la 1.8.9 officielle et le lance avec ton compte.

## Licence

RustCraft est sous **RustCraft Noncommercial Source-Available License 1.0** (fichier `LICENSE`
du clone, copié dans `rustcraft\LICENSE` à côté de YOUlauncher.exe) :

- usage personnel et non commercial seulement ;
- modifications autorisées ;
- si tu partages une version modifiée (par exemple la version portable de YOUlauncher qui
  contient `rustcraft\`), son code source doit être public : publie la branche
  `youlauncher-fixes` du clone (ou propose-la en pull request à RustCraft).

Ni YOUlauncher ni RustCraft ne contiennent de fichier de Mojang : le jar et les ressources
1.8.9 sont téléchargés depuis les serveurs officiels de Mojang par YOUlauncher, comme pour
n'importe quelle version, et restent dans ton dossier de données.

## Compiler RustCraft (Windows)

Outils utilisés (les mêmes que pour le moteur Rust 26.3, `packaging\build-engine.ps1`) :

- Rust, chaîne GNU :

  ```powershell
  rustup default stable-x86_64-pc-windows-gnu
  ```

- gcc, cmake et ninja de WinLibs dans `D:\Projet\Minecraft\horizon-build\tools\mingw64\bin`
  (autre dossier : paramètre `-Work`) ;
- Python 3 dans le PATH (la compilation de shaderc en a besoin) :

  ```powershell
  python --version
  ```

Pas besoin du SDK Vulkan : RustCraft charge `vulkan-1.dll` (installée avec le pilote de la
carte graphique) au démarrage, et shaderc est compilé depuis ses sources.

Cloner RustCraft (une seule fois), puis passer sur la branche des corrections :

```powershell
git clone https://github.com/RustCraftMC/RustCraft-Public D:\Projet\Minecraft\RustCraft
```

```powershell
git -C D:\Projet\Minecraft\RustCraft switch youlauncher-fixes
```

Compiler RustCraft et l'installer à côté de YOUlauncher.exe (`target\release\rustcraft\`) :

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build-rustcraft.ps1
```

La première compilation dure longtemps (shaderc, puis RustCraft en optimisation complète).

## Mettre à jour RustCraft

Récupère les nouveautés de RustCraft (`git fetch` puis fusion de `origin/main` dans la branche
courante, annulée en cas de conflit) et recompile :

```powershell
powershell -ExecutionPolicy Bypass -File packaging\build-rustcraft.ps1 -Update
```

La version installée (branche, commit, date) est écrite dans `rustcraft\version.txt`.
YOUlauncher l'affiche dans la fenêtre de création d'instance et au survol du badge
« RustCraft » de l'instance.

## Lancer YOUlauncher

```powershell
cargo run --release -p youlauncher
```

Le launcher cherche RustCraft dans `rustcraft\` à côté de `YOUlauncher.exe` (ou dans le dossier
de la variable `YOULAUNCHER_RUSTCRAFT_DIR`).

## Jouer

1. **Jouer** > **Nouvelle instance** > moteur **RustCraft 1.8.9** > **Créer et installer**.
   YOUlauncher télécharge la 1.8.9 officielle (jar, index et sons, vérifiés par hash).
2. Choisis ton compte Microsoft dans **Comptes**, puis **JOUER** sur l'instance.

Au lancement, YOUlauncher :

- vérifie que RustCraft est compilé et que la 1.8.9 est complète (sinon il la télécharge) ;
- prépare le dossier de jeu de l'instance (`instances\<id>\minecraft`) comme RustCraft
  l'attend : `assets\indexes\1.8.json`, `assets\objects\` (liens vers les fichiers déjà
  téléchargés, sans copie), `assets\minecraft\` (extrait de ton jar 1.8.9), puis les fichiers
  propres à RustCraft (polices, langues, mods d'exemple) ;
- lance `rustcraft.exe` dans ce dossier et lui transmet ton compte Microsoft (pseudo, UUID,
  jeton) sur son entrée standard : le jeton n'apparaît ni dans la ligne de commande ni dans un
  fichier ;
- affiche son journal dans **Journal** et, s'il plante, la fin du journal sur la page Jouer.
  Le journal complet est aussi dans `instances\<id>\logs\youlauncher-latest.log` et ceux de
  RustCraft dans `instances\<id>\minecraft\logs\`.

## Monde solo

RustCraft n'a pas de serveur intégré. Avec l'option **Monde solo** de l'instance (création ou
**Modifier l'instance**), YOUlauncher fait tourner le **serveur officiel 1.8.9 de Mojang** sur ce
PC pendant la partie, et le bouton **Singleplayer** de RustCraft le rejoint :

- le serveur et le Java 8 qu'il demande sont téléchargés chez Mojang et vérifiés par hash ;
- il écoute seulement sur `127.0.0.1` (invisible depuis le réseau), en mode hors ligne, sur un
  port libre choisi à chaque lancement ;
- le monde est dans `instances\<id>\minecraft\solo\world` ; `server.properties` y garde tes
  réglages (graine, mode de jeu…), le launcher n'impose que l'adresse, le port et le mode hors ligne ;
- à la fermeture de RustCraft, le launcher envoie `stop` au serveur (sauvegarde), puis l'arrête
  de force au bout de 30 s s'il ne s'est pas arrêté ;
- le journal du serveur : `instances\<id>\logs\solo-server-latest.log`.

Le serveur de Mojang demande d'accepter le **CLUF de Minecraft** (https://aka.ms/MinecraftEULA) :
la case apparaît à côté de l'option ; le launcher n'écrit `eula.txt` qu'une fois la case cochée.

Sans compte Microsoft, RustCraft démarre quand même : serveurs hors ligne seulement, ou
connecte un compte depuis RustCraft. « Rejoindre » un serveur depuis la page Serveurs remplit
l'adresse de **Multijoueur > Connexion directe** de RustCraft (il ne se connecte pas tout seul).

## Réglages des chunks

**Options > Video Settings > Chunks…** règle le moteur de RustCraft lui-même (gardé dans
`options.json` de l'instance) :

- **Chunk Builder Threads** (2 par défaut) : chunks calculés en même temps en arrière-plan ;
- **GPU Upload per Frame** (2 Mio) : géométrie envoyée à la carte graphique par image, avec
  1 ms de temps d'image par Mio ;
- **Chunks Finished per Frame** (3) : chunks terminés pris à chaque image.

Plus haut : les chunks apparaissent plus vite, mais une image peut être plus longue (saccades).

## Ce que fait RustCraft

Ce qui marche et ce qui ne marche pas dans RustCraft lui-même : voir son README et
`BUGS_RUSTCRAFT.md`. Le solo passe par le serveur officiel (ci-dessus).
