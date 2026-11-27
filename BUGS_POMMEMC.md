# Bugs trouvés en intégrant PommeMC

PommeMC : clone `D:\Projet\Minecraft\PommeMC` (partie de `origin/main` au commit `9364059`),
branche locale `youlauncher-fixes`, sous-module `third_party/SteelMC` au commit `e655880a`.
Rien n'est publié. Toute publication d'un PommeMC modifié doit rester sous GPL-3.0 (AGPL-3.0
pour `pomme-singleplayer` / SteelMC) avec son code source.

| # | Symptôme | État | Commit |
| --- | --- | --- | --- |
| 1 | Premier build : `Timed out waiting for asset extraction lock` (SteelMC) | non corrigé (contourné : relancer le build) | — |
| 2 | Un build release ignore le compte passé par le launcher | pas un bug (choix de PommeMC) | — |
| 3 | Serveur 1.20.4 : chaînes invisibles, `Missing model: chain` (201 fois au spawn) | corrigé | PommeMC `1163d29` |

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

## 3. Chaînes invisibles sur un serveur plus ancien — corrigé

- **Symptôme** : connecté au serveur officiel 1.20.4, le journal répète `WARN
  pomme_client::renderer::chunk::mesher: Missing model: chain` (201 fois près du spawn) et les
  chaînes ne sont pas dessinées.
- **Cause** : les modèles des blocs sont cherchés par le nom de bloc de la table de la session,
  qui est celle de la version du serveur (`chain` en 1.20.4) ; les ressources 26.3 n'ont que
  `iron_chain`. Même cas pour l'herbe d'un serveur 1.20 à 1.20.2 (`grass`, devenu
  `short_grass` en 1.20.3). Les items avaient déjà ce pont (`RENAMED` dans
  `pomme-protocol/src/registries.rs`), pas les blocs.
- **Correction** (`1163d29`, `pomme-client/src/world/block/render_assets.rs`) : la recherche
  de modèle passe par `native_block_name` ; les noms côté protocole ne changent pas. Test
  `renamed_blocks_find_their_native_models`. Vérifié en jeu sur le même serveur et le même
  spawn : 0 modèle manquant.

## Tests

| Test | Résultat |
| --- | --- |
| Build release Windows (GNU, WinLibs, libstdc++ statique) | OK : `pomme-client.exe` sans DLL MinGW, OpenAL embarqué |
| Lancement depuis YOUlauncher (catégorie PommeMC) | OK : fenêtre, rendu du fond, police et écran de connexion |
| Menu principal, Multijoueur, connexion directe | OK (build debug hors ligne, pseudo « Joueur ») |
| Serveur officiel 1.20.4 local (hors ligne) | OK : connexion, monde, HUD, F3 (60 FPS, Vulkan, 365 chunks) ; bug n°3 trouvé et corrigé |
| Menu pause, déconnexion | OK (retour à la liste des serveurs, comme le jeu) |
| Inventaire et grille de crafting | OK (écran, crafting 2×2, livre de recettes) ; crafting d'un objet pas essayé (inventaire vide en survie) |
| Solo (SteelMC intégré) | OK : création d'un monde, génération, monde jouable, liste des mondes avec miniature |
| Son | OK : `OpenAL audio initialized (1.1 ALSOFT 1.25.1; 247 static, 8 streaming sources)` |
| Packs de ressources | pas testés (aucun pack sous la main) |
| Ciel noir sur le serveur 1.20.4 | non tranché : vu une fois pendant que la nuit tombait ; le ciel du solo est normal |
| Build release avec compte Microsoft | à faire par le joueur (Sign In) |
