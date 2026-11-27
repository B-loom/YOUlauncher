# Multijoueur en Rust : Leafish (`engine-multi/`)

Le moteur « Rust natif multijoueur » est un vrai client Minecraft écrit en Rust :
[Leafish](https://github.com/Lea-fish/Leafish), fork de Stevenarella, de Thinkofdeath, iceiix,
terrarier2111 et leurs contributeurs (MIT ou Apache-2.0). Il parle le vrai protocole de Minecraft
et rejoint de vrais serveurs. Le serveur fait tourner le jeu (monde, mobs, combats, redstone). Le
client l'affiche et envoie les actions du joueur. Aucune JVM n'est utilisée.

## Versions

Le client parle les versions 1.16.x, 1.15.x, 1.14.x, 1.13.2, 1.12.2, 1.11.x, 1.10.2, 1.9.2,
**1.8.9** et 1.7.10. Il détecte la version du serveur.

Pas de solo : ces versions n'ont pas de serveur écrit en Rust. Pour le solo en Rust, il y a le
prototype 1.8.9 ([rust189.md](rust189.md)) et le moteur 26.3.

## Lancement

Le launcher télécharge chez Mojang le jar client 1.19.2 et ses ressources (hash vérifié), comme
pour n'importe quelle version. Le client dessine avec ces textures, quelle que soit la version du
serveur. Puis le launcher démarre `youlauncher-multi.exe`, placé à côté de `YOUlauncher.exe` :

```
youlauncher-multi --launcher-session --game-dir <instance>/minecraft --client-jar <versions/1.19.2/1.19.2.jar> --assets-dir <assets> --asset-index 1.19 [--server hôte:port]
```

- **Session :** le pseudo, l'UUID et le jeton Minecraft passent sur l'entrée standard, en une ligne
  JSON. Ils restent en mémoire : ni ligne de commande, ni fichier.
- **Compte Microsoft :** serveurs en ligne (Hypixel, etc.) et hors ligne.
- **Profil hors ligne :** serveurs en mode hors ligne seulement.
- **Sans `--server` :** le client ouvre sa liste de serveurs.
- **Bouton « Rejoindre »** de la page Serveurs : il passe `--server`.

## Compiler

`packaging\build-multi.ps1` compile `engine-multi` et copie l'exécutable en
`target\release\youlauncher-multi.exe`. Changements faits par YOUlauncher :
`engine-multi/NOTICE-YOULAUNCHER.md`.

## Limites (celles de Leafish)

Leafish ne savait pas attaquer : YOUlauncher l'a ajouté (clic gauche sur un joueur ou un mob,
portée de 3 blocs). Leafish marque toutes ses versions « protocole géré, fonctions manquantes ».
Par exemple :

- pistons mal rendus ;
- selon les serveurs, certains blocs ou entités s'affichent mal.
