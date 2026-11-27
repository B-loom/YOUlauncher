# Guide d'utilisation

## Premier lancement

1. **Comptes** : ajoute un compte Microsoft (voir `microsoft-auth.md` pour le client ID) ou un
   profil hors ligne (pseudo local, sans authentification, pour le solo et les serveurs qui
   l'autorisent explicitement).
2. **Jouer › Nouvelle instance** : nom, version de Minecraft, modloader (Vanilla, Fabric, Quilt).
   YOUlauncher télécharge le jeu, ses bibliothèques, ses ressources et le bon Java.
3. **JOUER**. Le journal du jeu est accessible depuis la page Jouer.

Le bouton **JOUER** de l'accueil relance la dernière instance utilisée.

Raccourci vers une page : `YOUlauncher.exe --page mods` (aussi `jouer`, `versions`, `modpacks`,
`comptes`, `serveurs`, `mondes`, `telechargements`, `parametres`).

## Instances

Chaque instance a son dossier de jeu (`instances\<nom>\minecraft`) : mods, configs, mondes,
resource packs, shaders, captures. Menu « ⋯ » : ouvrir le dossier, dupliquer, exporter en .zip,
réparer (revérifie chaque fichier par son empreinte), supprimer (corbeille). L'icône réglages
permet de personnaliser mémoire, arguments JVM, résolution et Java pour cette instance.

## Versions

Toutes les versions du manifeste officiel de Mojang : releases, snapshots, bêta et alpha
historiques. « Jouer » crée (ou réutilise) une instance Vanilla de cette version.

## Mods

Choisis une instance Fabric ou Quilt. Onglet *Rechercher* : mods Modrinth compatibles avec la
version et le loader de l'instance ; « Installer » ajoute aussi les dépendances obligatoires et
refuse un mod déclaré incompatible avec un mod présent. Onglet *Installés* : activer / désactiver
(`.jar.disabled`), retirer. Onglet *Mises à jour* : comparaison des empreintes avec Modrinth.

Chaque mod affiche son type : « Mod Java · Fabric » (exécuté par la JVM) ou « Incompatible » avec
la raison (mod Forge dans une instance Fabric, instance Vanilla…).

## Modpacks

- Importer un `.mrpack` ou installer un modpack Modrinth (Fabric / Quilt) : une nouvelle instance
  est créée avec ses mods et sa configuration.
- Exporter une instance en `.mrpack` : les mods Modrinth sont référencés par lien, les autres
  fichiers inclus.

## Serveurs

Ajoute un serveur (nom, adresse `hôte` ou `hôte:port`, instance à utiliser). État, joueurs,
version, message et latence viennent de la réponse du serveur. « Rejoindre » lance l'instance et
se connecte directement (Quick Play pour 1.20+, `--server` avant).

## Captures et mondes

Par instance : mondes (nom, version, mode, taille, date), sauvegarde en .zip dans `backups\`
(hors de l'instance), restauration (jamais par écrasement : nouveau dossier si le nom existe),
duplication, export, import, suppression (corbeille). Captures : vignettes, ouverture, suppression.

## Téléchargements

Progression, taille, vitesse, temps restant, fichiers. « Pause » arrête une installation en gardant
les fichiers terminés ; « Reprendre » repart de là, même après avoir fermé le launcher.

## Paramètres

Mémoire, arguments JVM, résolution, Java (détectés + téléchargement Mojang 8/17/21/25),
téléchargements parallèles, client ID Microsoft, dossiers, animations, notifications, image de
l'accueil.
