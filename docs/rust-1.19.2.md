# Minecraft 1.19.2 en Rust

L'instance « Rust 1.19.2 » (Jouer › Nouvelle instance › Moteur « Rust 1.19.2 et serveurs (Leafish) »)
joue à Minecraft 1.19.2 sans Java : le client et le monde solo sont écrits en Rust.

| | |
| --- | --- |
| Client | `youlauncher-multi.exe` : [Leafish](https://github.com/Lea-fish/Leafish) (MIT / Apache-2.0), étendu par YOUlauncher au protocole 1.19.2 (760) |
| Solo | `youlauncher-world.exe` : serveur 1.19.2 de YOUlauncher sur [Valence](https://github.com/valence-rs/valence) v0.1.0 (MIT), lancé sur l'ordinateur |
| Textures, sons | le jar 1.19.2 et ses ressources, téléchargés chez Mojang et vérifiés par le launcher |

## Le menu titre

Le jeu s'ouvre sur un menu comme celui de Minecraft :

- **Solo** démarre `youlauncher-world` (sans fenêtre) sur un port libre de `127.0.0.1`, puis rejoint
  le monde. Le monde est dans `saves/Monde Rust` du dossier de l'instance. Le serveur s'arrête quand
  tu quittes le jeu, ou une minute après ton départ.
- **Multijoueur** ouvre la liste des serveurs (avec « Retour »).
- **Options...** et **Quitter le jeu**.

Une déconnexion ramène au menu titre avec sa raison.

## Le monde solo

- Terrain généré par YOUlauncher (l'algorithme de l'exemple `terrain` de Valence) : collines, mer
  au niveau 62, herbes hautes, roche de fond. Ce n'est **pas** le générateur de Mojang : pas de
  biomes, de grottes, d'arbres ni de villages.
- Mode créatif : casser les blocs, poser ceux de la barre rapide (pierre lumineuse, terre, pierre,
  pavé, planches, bûche, verre, sable, briques).
- Chat, sauvegarde des blocs changés et de la graine.
- **Pas encore** : mobs, survie (vie, faim, dégâts), artisanat, coffres, redstone, liquides qui
  coulent, cycle jour-nuit. Valence 0.1.0 est un cadre de serveur, pas le jeu de Mojang : tout cela
  serait à écrire.

## Les serveurs 1.19.2

Le client rejoint les vrais serveurs 1.19.1 et 1.19.2. Ajouts de YOUlauncher dans Leafish
(`engine-multi/NOTICE-YOULAUNCHER.md`) :

- monde de y -64 à 319 (24 sections), pour toutes les versions ;
- connexion 1.19, configuration de dimension, chunks à palettes 1.18 et lumière 1.17 ;
- chat 1.19.2 (messages de joueurs signés lus, messages envoyés sans signature), titres, barre
  d'action, téléportation, inventaire, effets, attributs, sons, entités et items de la 1.19.2 ;
- séquences de blocs 1.19 pour casser, poser et utiliser.

Testé sur le serveur 1.19.2 officiel de Mojang, en local et hors ligne : connexion, monde affiché,
déplacement (vu par le serveur), objets et inventaire, mort et réapparition.

Limites :

- **Chat signé :** un serveur avec `enforce-secure-profile=true` (le réglage par défaut de Mojang)
  refuse les messages non signés. Le chat y est donc bloqué ; le reste marche.
- **Serveurs en ligne :** la connexion chiffrée a échoué contre Valence en mode en ligne
  (« RSA error ») ; elle n'est pas vérifiée sur un vrai serveur 1.19.2 en ligne.
- Leafish ne dessine pas tous les mobs ni toutes les entités, ni certains objets récents (icône
  manquante).

## Compiler

```
powershell -File packaging\build-multi.ps1
```

Le script compile `engine-multi` et `engine-server`, puis copie `youlauncher-multi.exe` et
`youlauncher-world.exe` dans `target\release`, à côté de `YOUlauncher.exe`.
