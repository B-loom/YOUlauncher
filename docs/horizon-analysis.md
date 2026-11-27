# Analyse du dépôt Horizon (horizon-rust/horizon)

Étude réalisée le 21/11/2026 sur la branche `main` (clone en lecture seule, aucun code exécuté).

## Ce qu'est Horizon

- Une réécriture de Minecraft: Java Edition **26.3** en Rust, vérifiée contre le jeu vanilla par
  des « harnais différentiels ». Licence **LGPL-3.0-or-later** (l'ancien code reste sous MIT).
- Horizon ne distribue aucun fichier de Mojang : `horizon-prepare` les extrait de **la copie du
  joueur** (version 26.3 installée, jar serveur 26.3, Java 25).
- Mods natifs : `horizon-mod-api`, `cargo-horizon-mod`, hôte WASM (`horizon-mod-wasm`), registre
  propre, outils de portage (`horizon-port-pack`).
- Distribution : GitHub Releases. Builds de jeu `nightly`, `nightly-AAAA-MM-JJ` et `vX.Y.Z`, archive
  Windows `horizon-windows-x64.zip`, avec `SHA256SUMS` signé (`SHA256SUMS.sig`). Le launcher a ses
  propres tags `launcher@X.Y.Z`.

## Leur launcher (`launcher/`)

| Sujet | Choix d'Horizon |
| --- | --- |
| Interface | `gpui-fast` (fork de GPUI, le framework de Zed), thème « glass » |
| Réseau | `reqwest` + rustls, `ureq` pour les appels simples |
| Archives | `zip`, `tar`, `flate2` |
| Secrets | `keyring` (Windows Credential Manager, Keychain, Secret Service) |
| Versions | `piston-meta.mojang.com/mc/game/version_manifest_v2.json`, mis en cache |
| Java | composants Mojang (`jre-legacy`, `java-runtime-alpha`, `-gamma`, `-delta`, `-epsilon`) |
| Loaders | Fabric (`meta.fabricmc.net/v2`), Quilt (`meta.quiltmc.org/v3`), Forge, NeoForge |
| Mods | registre Horizon + Modrinth ; CurseForge « bientôt » |
| Compte | flux *device code* Microsoft → Xbox Live → XSTS → `login_with_xbox` ; client ID fourni par configuration (`HORIZON_MSA_CLIENT_ID`), jamais celui d'une autre application |
| Données | dossier déplaçable avec pointeur séparé, copie vérifiée avant bascule |

Points retenus pour YOUlauncher :

1. **Téléchargements uniquement depuis Mojang**, chaque fichier vérifié (taille + SHA-1), fichiers
   déjà complets conservés pour reprendre.
2. **Disposition des fichiers identique au launcher officiel** (`versions/`, `libraries/`,
   `assets/`) pour rester compatible avec les outils existants, dont `horizon-prepare --minecraft-dir`.
3. **Java choisi par composant Mojang**, téléchargé si absent.
4. **Client ID Microsoft propre au projet**, approuvé par Mojang (voir `microsoft-auth.md`).
5. **Jetons dans le coffre du système**, jamais dans un fichier.

## Choix différents dans YOUlauncher

- **egui/eframe au lieu de GPUI.** GPUI compile ses shaders HLSL avec `fxc.exe` du Windows SDK et
  demande beaucoup de RAM à la compilation. egui compile avec la seule chaîne Rust (cible GNU, sans
  Visual Studio), rend en OpenGL (bien supporté par Intel UHD) et ne redessine que lorsqu'il se passe
  quelque chose : ~0 % CPU au repos, ce qui compte sur un i3-10110U / 8 Go.
- **native-tls (SChannel) au lieu de rustls** : pas de compilateur C nécessaire, magasin de
  certificats de Windows.
- **Aucun Python** : Horizon garde un repli Python pour d'anciennes versions de son préparateur ;
  YOUlauncher n'en a pas besoin.

## Intégration prévue du moteur Horizon (étape 9)

Ce qui sera fait, en s'appuyant uniquement sur les binaires publiés par Horizon :

1. Lister les releases du dépôt (API GitHub), filtrer les builds de jeu (`v*`, `nightly*`).
2. Télécharger `horizon-windows-x64.zip`, vérifier son SHA-256 contre `SHA256SUMS` (et, à terme, la
   signature avec les clés publiques d'Horizon), extraire de façon sûre dans `horizon/<tag>/`.
3. Installer Minecraft 26.3 vanilla (déjà possible) et son jar serveur, puis lancer
   `horizon-prepare --prepare --server-jar … --minecraft-dir <données YOUlauncher>` et
   `horizon-prepare sounds`, avec le Java 25 de Mojang (`java-runtime-epsilon`).
4. Démarrer `horizon-client.exe` avec une session Microsoft (`HORIZON_SESSION_FILE`). Horizon
   n'accepte **pas** de pseudo hors ligne : le mode Horizon exigera un compte Microsoft possédant le jeu.
5. Mods natifs : catalogue Horizon, distinct des mods Java ; un mod Java n'est jamais présenté comme
   fonctionnant dans Horizon. Un portage reste un travail manuel de l'auteur du mod.

Limite à connaître : Horizon suit **une seule version** de Minecraft (26.3). Toutes les autres
versions restent sur le moteur Java Edition (JVM).
