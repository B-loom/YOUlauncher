# Bugs trouvés en intégrant PommeMC

PommeMC : clone `D:\Projet\Minecraft\PommeMC` (partie de `origin/main` au commit `9364059`),
branche locale `youlauncher-fixes`, sous-module `third_party/SteelMC` au commit `e655880a`.
Rien n'est publié. Toute publication d'un PommeMC modifié doit rester sous GPL-3.0 (AGPL-3.0
pour `pomme-singleplayer` / SteelMC) avec son code source.

| # | Symptôme | État | Commit |
| --- | --- | --- | --- |
| 1 | Premier build : `Timed out waiting for asset extraction lock` (SteelMC) | non corrigé (contourné : relancer le build) | — |
| 2 | Un build release ignore le compte passé par le launcher | pas un bug (choix de PommeMC) | — |

## 1. Verrou d'extraction de SteelMC au premier build — non corrigé

- **Symptôme** : le tout premier `cargo build --release -p pomme-client` échoue dans le script de
  build de `steel-utils` : `Timed out waiting for asset extraction lock
  ...\third_party\SteelMC\steel-utils\build_assets\.asset-extract.lock`. Relancé, le build passe.
- **Cause supposée** : le script de build de `steel-utils` s'exécute deux fois en parallèle
  (deux unités de compilation). Le premier télécharge le serveur 26.3 de Mojang et en extrait
  les données sous un verrou ; le second attend ce verrou avec un délai fixe
  (`steel-utils/build/build.rs`, ligne 173), plus court qu'un téléchargement lent.
- **Piste** : attendre tant que le processus qui tient le verrou est vivant (ou que l'extraction
  progresse) plutôt qu'un délai fixe. Le code est dans le sous-module SteelMC (un autre dépôt) :
  la correction irait d'abord à SteelMC. `packaging\build-pomme.ps1` relancé une fois suffit.

## 2. Compte du launcher ignoré par le build release — pas un bug

`UserData::for_launch` (`pomme-client/src/user.rs`) ignore `--username`, `--uuid` et
`--access-token` dans un build release : PommeMC joue toujours avec le compte connecté dans son
propre menu (« Pomme needs a Minecraft account » → **Sign In**), jetons dans le Gestionnaire
d'identification de Windows. YOUlauncher ne lui transmet donc aucun compte et l'explique.

## Tests

| Test | Résultat |
| --- | --- |
| Build release Windows (GNU, WinLibs, libstdc++ statique) | OK : `pomme-client.exe` sans DLL MinGW, OpenAL embarqué |
| Lancement depuis YOUlauncher (catégorie PommeMC) | OK : fenêtre, rendu du fond, police et écran de connexion |
| Menus, solo, serveur 1.20.4, inventaire, crafting, son, packs | **pas encore testés** : il faut que le joueur connecte son compte dans PommeMC (Sign In), ou un build debug (qui accepte `--username` hors ligne) — impossible pour l'instant, le disque D: est plein |

Aucun bug du code de PommeMC lui-même n'a encore pu être reproduit : rien n'est commité sur
`youlauncher-fixes` pour l'instant.
