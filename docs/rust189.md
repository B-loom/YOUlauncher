# Minecraft 1.8.9 en Rust (`crates/rust189`)

Moteur écrit par YOUlauncher (MIT), indépendant d'Horizon. Programme : `youlauncher-189.exe`,
placé à côté de `YOUlauncher.exe`. Aucune JVM n'est utilisée.

## Lancement

Le launcher (instance « Rust natif 1.8.9 ») télécharge depuis Mojang le JSON de version et le jar
client 1.8.9 (SHA-1 vérifié). Il lance ensuite :

```
youlauncher-189 --jar <versions/1.8.9/1.8.9.jar> --saves <instance>/minecraft/saves --name <pseudo> [--width W --height H | --fullscreen]
```

Options de test : `--world <dossier>` ouvre un monde, `--new <nom> [--seed <graine>]` en crée un,
`--selftest` fait marcher, sauter, casser et poser un bloc, puis sauvegarde et quitte en affichant
chaque résultat.

Le jar ne sert qu'à lire les textures (`assets/minecraft/textures/blocks/*.png`). Aucun code de
Mojang n'est exécuté et aucun fichier de Mojang n'est distribué.

## Modules

| Fichier | Rôle |
| --- | --- |
| `nbt.rs` | NBT lu et écrit (level.dat, chunks), tailles et profondeur bornées |
| `region.rs` | fichiers Anvil `.mca` (zlib/gzip), réécriture atomique |
| `world.rs` | chunks 16×256×16 (`id << 4 \| meta`), chargement et sauvegarde, `level.dat`, joueur |
| `gen.rs` | générateur de terrain de YOUlauncher (bruit de valeur fractal, biomes simples, arbres, minerais) |
| `blocks.rs` | table des blocs 1.8.9 : noms français, forme, opacité, collision, textures, teinte |
| `atlas.rs` | atlas de textures construit depuis le jar du joueur |
| `mesh.rs` | maillage des chunks : faces visibles, ombrage par face, ombre sous les blocs |
| `render.rs` | OpenGL via le contexte glow d'eframe : opaque, découpe alpha, translucide trié, contour |
| `player.rs` | physique à 20 ticks/s avec les constantes de 1.8.9, collisions, lancer de rayon |
| `main.rs` | fenêtre, menu des mondes, contrôles, interface (barre, sélecteur, pause, F3) |

## Compatibilité des mondes

- **Lecture :** mondes Anvil (`level.dat` version 19133, sans `DataVersion`). Un monde de la 1.9
  ou plus récent est refusé avec un message.
- **Écriture :** sections `Blocks` / `Data` / `Add`, `HeightMap`, `Biomes`, `TerrainPopulated = 1`
  et `LightPopulated = 0`, pour que Minecraft 1.8.9 recalcule la lumière.
- **Données conservées :** les entités et tuiles d'un chunk existant.
- **Joueur :** position, rotation et vol, dans `level.dat` › `Player`.

## Vérifié

- **Tests :** NBT aller-retour, région aller-retour, monde créé → modifié → sauvegardé → rouvert,
  marche sur terrain plat (8 à 9,2 blocs en 2 s).
- **`--selftest` sur un vrai monde :** saut de 1,252 bloc (valeur de Minecraft), bloc cassé, bloc
  posé, sauvegarde.
- **Rendu :** 60 FPS (synchro écran) à 8 chunks de distance.
- **Lancement depuis le launcher :** aucun processus Java.

Pas encore vérifié : l'ouverture d'un monde créé ici dans Minecraft Java 1.8.9.

## Étapes suivantes

1. Lumière réelle (ciel et blocs, torches) et cycle jour/nuit.
2. Eau et lave qui coulent ; gravité du sable et du gravier.
3. Formes exactes : escaliers, barrières, vitres, portes, torches murales.
4. Survie : vie, faim, chute, inventaire, objets lâchés, craft.
5. Entités et mobs (déplacement, IA de base).
6. Multijoueur : protocole 47 (1.8.x), connexion aux serveurs avec un compte Microsoft.
7. Sons (ressources du joueur).
