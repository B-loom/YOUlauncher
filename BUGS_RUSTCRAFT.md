# Bugs trouvés en intégrant RustCraft

RustCraft : clone `D:\Projet\Minecraft\RustCraft`, branche `youlauncher-fixes` (partie de
`origin/main` au commit `dcb107e`). Les corrections de RustCraft y sont commitées une par une,
prêtes à être publiées ou proposées en pull request. Celles qui ne touchent que la compilation
côté YOUlauncher sont dans ce dépôt.

| # | Symptôme | État | Commit |
| --- | --- | --- | --- |
| 1 | `rustcraft.exe` ne démarre pas hors d'un shell MinGW : code `0xC0000139` | corrigé | YOUlauncher (`packaging\build-rustcraft.ps1`) |
| 2 | Aucun moyen de passer le compte Microsoft du launcher à RustCraft | corrigé | RustCraft `c1ac9c7` |
| 3 | Session envoyée par .NET/PowerShell refusée (`expected value at line 1 column 1`) | corrigé | RustCraft `c1ac9c7` |
| 4 | Premier démarrage toujours en chinois | corrigé | RustCraft `df6227b` + YOUlauncher |
| 5 | Les fichiers de log s'accumulent sans limite | corrigé | RustCraft `2bb5da1` |
| 6 | 50 tests unitaires échouent sur un clone propre | non corrigé (environnement) | — |
| 7 | Le compte du launcher ne peut pas être retiré dans RustCraft | non corrigé (choix) | — |
| 8 | Logs écrits dans le dossier source de la machine de compilation si RustCraft est lancé hors d'un dossier de jeu | non corrigé | — |
| 9 | FSR 3 indisponible : `amd_fidelityfx_vk.dll` absente | non corrigé (dépendance absente du dépôt public) | — |
| 10 | Déconnecté d'un serveur vanilla 1.8.9 une seconde après la connexion (`Bad packet id 6`) | corrigé | RustCraft `0ee1f4d` |
| 11 | Boutons et libellés affichés en clés brutes (`selectServer.add`, `controls.reset`, `gui.back`…) | corrigé | RustCraft `7a905d6` |
| 12 | Écran Contrôles : la liste passe sur les boutons du bas | corrigé | RustCraft `a6da73b` |
| 13 | Écran Comptes : rangée de boutons décalée à droite | corrigé | RustCraft `a6da73b` |
| 14 | Écran de mort : « Score » sans la valeur | non corrigé | — |
| 15 | Le bouton Singleplayer ne fait rien (pas de serveur intégré) | ajouté : solo par le serveur officiel | RustCraft `19d1c19`, `f5af97f`, `59b0305` ; YOUlauncher `5abe63a` |
| 16 | YOUlauncher : le journal se fige au premier accent écrit par Java 8 | corrigé | YOUlauncher `c79246c` |
| 17 | « rustcraft.exe ne répond pas » pendant le démarrage | non corrigé | — |

## 1. `rustcraft.exe` dépend de `libstdc++-6.dll` — corrigé

- **Symptôme** : lancé depuis YOUlauncher, RustCraft s'arrête tout de suite avec le code
  `-1073741511` (`0xC0000139`, point d'entrée introuvable) : Windows charge une autre
  `libstdc++-6.dll` trouvée dans le PATH. Sans aucune `libstdc++-6.dll` dans le PATH, il ne
  démarre pas du tout.
- **Cause** : compilé avec la chaîne GNU (`x86_64-pc-windows-gnu`), `link-cplusplus`
  (dépendance de `shaderc-sys`) demande `libstdc++` en dynamique. `+crt-static` ne s'applique
  pas à `libstdc++`. La CI de RustCraft compile avec MSVC, où ce problème n'existe pas.
- **Correction** : `packaging\build-rustcraft.ps1` règle `CXXSTDLIB=static=stdc++` (la crate
  `cc` lie alors `libstdc++.a`) et ajoute `-L native=<mingw64>\lib` pour que rustc trouve
  l'archive. Le script vérifie ensuite avec `objdump` que l'exe n'importe aucune DLL de MinGW,
  et échoue sinon. Ce n'est pas corrigé dans RustCraft : `CXXSTDLIB` casserait sa compilation MSVC.

## 2. Pas de compte venu du launcher — corrigé

- **Symptôme** : RustCraft ne lit que ses propres comptes (`auth_accounts.json`, connexion
  Microsoft dans le jeu). Rien ne permettait de lui passer le compte connecté dans le launcher.
- **Correction** (`c1ac9c7`) : option `--launcher-session`. Le launcher écrit
  `{"name","uuid","access_token","expires_at"}` sur l'entrée standard, puis la ferme. Le compte
  est listé et sélectionné, mais jamais écrit dans `auth_accounts.json` (test
  `launcher_account_is_listed_and_selected_but_never_saved`). Le skin et la cape viennent de
  l'API de profil si elle répond. Vérifié avec un faux jeton : compte reçu
  (`saved_accounts=1, active_account=present`), aucun fichier écrit.

## 3. BOM UTF-8 sur l'entrée standard — corrigé

- **Symptôme** : une session envoyée par un programme .NET (PowerShell) est refusée avec
  `invalid launcher session: JSON error: expected value at line 1 column 1`.
- **Cause** : .NET écrit un BOM UTF-8 en tête du flux, et serde_json le refuse.
- **Correction** (`c1ac9c7`) : le BOM initial est ignoré. YOUlauncher (Rust) n'en envoie pas.

## 4. Premier démarrage en chinois — corrigé

- **Symptôme** : sans `options.json`, le menu est en chinois, quelle que soit la langue du joueur.
- **Cause** : `ClientConfig::default()` fixe `language: "zh_CN"`.
- **Correction** (`df6227b`) : `RUSTCRAFT_LANGUAGE` (`en_US` ou `zh_CN`) choisit la langue par
  défaut ; sans cette variable, rien ne change. YOUlauncher envoie `en_US`, ou `zh_CN` si sa
  propre langue est le chinois (RustCraft ne propose que ces deux langues). `options.json`
  reste prioritaire.

## 5. Les logs s'accumulent — corrigé

- **Symptôme** : chaque démarrage crée `logs\rustcraft-<millisecondes>.log`, et aucun n'est
  jamais supprimé.
- **Correction** (`2bb5da1`) : à la création d'un log, seuls les 20 plus récents sont gardés
  (test `only_the_newest_log_files_are_kept`).

## 6. 50 tests échouent sur un clone propre — non corrigé

- **Symptôme** : `cargo test -p rustcraft-game` donne 375 réussis et 50 échoués
  (`Failed to load grass color map`, etc.).
- **Cause** : ces tests lisent des textures de Mojang dans `crates\game\assets\minecraft\`,
  que le dépôt ne contient pas (et ne doit pas contenir).
- **Avec les ressources** : une fois les fichiers extraits du jar 1.8.9 dans
  `crates\game\assets\minecraft\` (exclu de git via `.git\info\exclude`), on obtient
  **425 réussis, 0 échec**.
- **Piste** : faire chercher les ressources par les tests via une variable
  (`RUSTCRAFT_TEST_ASSETS`), et les ignorer avec un message quand elle est absente.

## 7. Compte du launcher impossible à retirer dans RustCraft — non corrigé (choix)

Le compte transmis par le launcher réapparaît si on le retire dans le gestionnaire de comptes
de RustCraft : c'est le launcher qui le possède, et il n'est pas enregistré. On peut quand même
sélectionner un autre compte pour la partie.

## 8. Dossier des logs hors d'un dossier de jeu — non corrigé

`logging::init()` s'exécute avant `configure_runtime_directory()`. Si RustCraft démarre dans
un dossier sans `assets\minecraft`, ses logs vont dans `CARGO_MANIFEST_DIR\..\..\logs`, un
chemin du PC de compilation inscrit dans l'exe. Sans effet avec YOUlauncher, qui lance toujours
RustCraft dans un dossier de jeu préparé. **Piste** : choisir le dossier d'exécution avant
d'ouvrir le fichier de log.

## 9. FSR 3 indisponible — non corrigé

`build.rs` copie `third_party\FidelityFX-SDK\...\amd_fidelityfx_vk.dll` si elle existe, mais ce
sous-module ne fait pas partie du dépôt public (avertissement à la compilation). Le reste du
rendu n'en dépend pas.

## 10. Déconnexion d'un serveur vanilla — corrigé

- **Symptôme** : sur le serveur officiel 1.8.9, RustCraft reste sur « Loading world… » et le
  serveur écrit `Joueur lost connection: ... DecoderException: java.io.IOException: Bad packet id 6`.
- **Cause** : la boucle de jeu tourne aussi pendant le chargement. Juste après « Login
  Success », le client envoyait sa position par défaut (C06, 33 octets), puis C03 à chaque tick,
  C09 et C13. Un serveur vanilla garde la connexion en état LOGIN jusqu'à ce qu'il envoie
  « Join Game », et coupe au premier paquet de jeu reçu avant. Le vrai client n'envoie rien sur
  le joueur avant d'avoir été placé (S01 puis S08).
- **Correction** (`0ee1f4d`) : objet en main, capacités et déplacements attendent la position
  initiale (S08). Vérifié : connexion au serveur officiel 1.8.9 tenue, jeu, menu pause,
  inventaire, F3, mort et réapparition, commandes dans le chat, déconnexion.

## 11. Clés de traduction affichées brutes — corrigé

- **Cause** : `UiText::get` ne connaît que les clés listées dans `UI_TEXT_KEYS` ; 14 clés
  utilisées n'y étaient pas (liste des serveurs, ajout de serveur, contrôles, mods, menu pause).
- **Correction** (`7a905d6`) : clés ajoutées, et un test parcourt le code et échoue si une clé
  utilisée manque à la liste (`every_key_the_client_reads_is_preloaded`).

## 12 et 13. Mise en page des écrans Contrôles et Comptes — corrigé

- Contrôles : la liste descendait jusqu'à 10 px du bas, sous les boutons Done / Reset Keys (à
  29 px). Elle s'arrête maintenant 32 px au-dessus du bas.
- Comptes : les 4 boutons (100 px de large, 4 px d'écart) commençaient à −154 au lieu de −206
  du centre, donc décalés de 52 px. (`a6da73b`)

## 14. Score absent sur l'écran de mort — non corrigé

Le vrai jeu affiche « Score: » suivi du score en jaune ; RustCraft affiche seulement « Score ».
**Piste** : passer le score du joueur (paquet S06 / statistiques) au texte de l'écran de mort.

## 15. Solo — ajouté

RustCraft n'a pas de serveur intégré. Le bouton Singleplayer rejoint maintenant le serveur local
que le launcher passe dans `RUSTCRAFT_SINGLEPLAYER_SERVER` (`19d1c19`). Le premier essai laissait
le bouton grisé : l'état n'était copié vers l'écran que sur les pages Multijoueur ; il l'est
maintenant sur tous les écrans (`f5af97f`). Le deuxième essai connectait le joueur sans quitter
l'écran titre : le bouton passe maintenant par l'écran « Connecting », comme Multijoueur > Join
(`59b0305`). Vérifié : Singleplayer → monde du serveur officiel ; à la fermeture du jeu, monde
sauvegardé et serveur arrêté. Côté launcher : `crates\core\src\local_server.rs` (voir
README_RUSTCRAFT.md, « Monde solo »).

## 16. Journal figé par Java 8 — corrigé (YOUlauncher)

- **Symptôme** : le monde solo ne démarrait jamais (« n'a pas démarré en 180 s ») alors que le
  serveur avait écrit `Done` dans son propre log.
- **Cause** : le launcher lisait la sortie des processus avec `lines().map_while(|l| l.ok())`,
  qui s'arrête à la première ligne qui n'est pas en UTF-8. Java 8 écrit dans la page de code du
  système (Windows-1252 sur un Windows français : « Le fichier spécifié est introuvable »). Le
  même lecteur servait au journal de tous les jeux : avec Java 8, il se figeait au premier accent,
  et un pipe plein pouvait bloquer le jeu.
- **Correction** (`c79246c`) : `util::lossy_lines` décode ces lignes avec remplacement et continue
  de vider le pipe (test `a_line_in_another_encoding_does_not_end_the_stream`).

## 17. « Ne répond pas » au démarrage — non corrigé

- **Symptôme** : fenêtre blanche, puis Windows affiche « rustcraft.exe ne répond pas » si on
  clique pendant le chargement.
- **Cause** : RustCraft crée sa fenêtre puis charge ressources, atlas et modèles sur le même
  thread, sans traiter les messages de Windows ; au-delà de 5 s, Windows considère la fenêtre
  comme figée. Normalement 6 à 9 s ; mesuré à plus de 2 min un jour où le disque était saturé.
- **Contournement** : attendre l'apparition du menu sans cliquer.
- **Piste** : charger les ressources sur un autre thread et afficher un écran de chargement
  pendant ce temps (remaniement de `client/app/bootstrap.rs` et `lifecycle.rs`).

## Limites constatées (pas des bugs)

- Le bouton « Solo » du menu est désactivé : RustCraft n'a pas de solo, il rejoint des serveurs 1.8.9.
- RustCraft n'a que deux langues d'interface : anglais et chinois.
- La nuit est sombre et les monstres attaquent : c'est le jeu vanilla du serveur, pas un bug.
- Les FPS chutent (4 à 12) quand la fenêtre n'est pas au premier plan ; 70 à 95 FPS sinon.
- Le HUD du mod d'exemple « Keystrokes » se superpose à l'écran F3 (même coin, en haut à gauche).
