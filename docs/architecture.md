# Architecture de YOUlauncher

## Vue d'ensemble

```
YOUlauncher/
├── Cargo.toml              espace de travail (versions des dépendances, profils)
├── crates/
│   ├── core/               youlauncher-core : moteur sans interface (bibliothèque)
│   └── app/                youlauncher : interface egui, produit YOUlauncher.exe
├── docs/                   documentation technique et utilisateur
└── packaging/              version portable, installateur (à venir)
```

Le moteur ne connaît pas l'interface : tout ce qu'il fait est testable seul et réutilisable (une
future interface en ligne de commande, par exemple). L'interface ne parle jamais directement au
réseau ou au disque pour les opérations longues : elle confie le travail au moteur.

## Moteur (`crates/core`)

| Module | Rôle |
| --- | --- |
| `paths` | dossier des données (`%APPDATA%\YOUlauncher`, portable, `YOULAUNCHER_HOME`) |
| `settings` | `settings.json`, mémoire totale du PC |
| `util` | JSON atomique, chemins sûrs (`safe_join`), zip sûr, corbeille, tailles |
| `http` | client HTTP unique (pool de connexions, user-agent) |
| `jobs` | travaux suivis : progression, vitesse, annulation, historique, reprise |
| `download` | moteur de téléchargement vérifié (`.part` → hash → renommage) |
| `manifest` | manifeste officiel des versions (+ copie hors ligne) |
| `version` | format JSON des versions : règles, héritage, bibliothèques, arguments |
| `assets` | index et objets de ressources, ressources « legacy » |
| `install` | installation complète d'une version / instance |
| `loaders` | profils Fabric et Quilt |
| `java` | détection, choix par version, runtimes Mojang |
| `accounts`, `microsoft`, `secrets` | comptes, OAuth Microsoft, coffre du système |
| `instance` | instances indépendantes (création, copie, export, import) |
| `launch` | construction de la ligne de commande et démarrage de la JVM, journal |
| `modrinth`, `mods`, `mrpack` | recherche, installation avec dépendances, modpacks |
| `servers` | serveurs enregistrés, Server List Ping |
| `worlds`, `nbt` | mondes (lecture de `level.dat`), sauvegardes, captures |
| `news` | notes de version Java publiées par Mojang |

### Données sur disque

```
%APPDATA%\YOUlauncher\
├── settings.json  accounts.json (sans jeton)  servers.json  downloads-history.json
├── versions/<id>/<id>.json, <id>.jar       ← partagés (disposition officielle)
├── libraries/…  assets/indexes, objects, log_configs, virtual
├── runtimes/<composant Mojang>/            ← Java téléchargés
├── natives/<version>/                      ← DLL extraites (anciennes versions)
├── instances/<id>/instance.json, mods.json, logs/, minecraft/ (dossier de jeu isolé)
├── backups/<instance>/<monde>_<date>.zip   ← hors des instances
└── cache/
```

### Garanties

- **Intégrité** : un fichier n'existe à son chemin final que si sa taille et son SHA-1 correspondent
  à la source. D'où la reprise sans risque : relancer une installation saute ce qui est déjà complet.
- **Sources** : Mojang (piston-meta, piston-data, libraries.minecraft.net,
  resources.download.minecraft.net, launchermeta), Maven de Fabric/Quilt, Modrinth (CDN). Un
  modpack ne peut télécharger que depuis les hôtes autorisés par le format `.mrpack`.
- **Chemins** : tout chemin venant d'un manifeste, d'un modpack ou d'une archive passe par
  `safe_join` (refus de `..`, des chemins absolus, des lecteurs, des flux NTFS).
- **Secrets** : jetons Microsoft et Minecraft dans le Gestionnaire d'identifiants Windows, découpés
  en morceaux (limite de 2560 octets). Aucun mot de passe n'est vu ni stocké. Le jeton est masqué
  dans les journaux.
- **Suppression** : instances, mondes, versions, captures vont à la corbeille, après confirmation.
- **Rien n'est exécuté sans action** : seul Java est lancé, quand l'utilisateur clique sur Jouer.

## Interface (`crates/app`)

- `app.rs` : fenêtre, barre supérieure, barre latérale animée, notifications, confirmations.
- `pages/*` : une page par entrée de la barre latérale, chacune avec son état.
- `theme.rs`, `icons.rs` : identité visuelle (couleurs, dégradés, icônes vectorielles maison).
- `images.rs` : textures chargées à la demande, réduites, cache borné.

Modèle d'exécution : `App::run(futur, ensuite)` lance le futur sur le runtime Tokio du moteur
(2 à 4 threads) et applique `ensuite` à l'interface au début de l'image suivante. `App::job` fait de
même en publiant la progression dans la page Téléchargements. egui ne redessine qu'en cas
d'événement ; une minuterie n'est active que pendant un téléchargement ou une partie.

## Deux moteurs, sans confusion

| | Minecraft: Java Edition | Horizon (prévu) |
| --- | --- | --- |
| Exécution | JVM (Java 8 à 25) | natif Rust |
| Versions | toutes celles du manifeste | 26.3 uniquement |
| Mods | `.jar` Fabric / Quilt (Forge, NeoForge en 0.2) | mods natifs Horizon |
| Comptes | Microsoft ou hors ligne | Microsoft uniquement |

L'interface affiche « Java Edition · JVM » sur chaque instance Java. Un `.jar` n'est jamais converti.
Un mod écrit pour un autre loader est signalé « Incompatible » avec la raison.

## Décisions documentées

- **egui plutôt que GPUI** : voir `horizon-analysis.md`.
- **Pas de SQLite** : quelques fichiers JSON écrits atomiquement suffisent ; pas de dépendance C.
- **CurseForge non intégré** : son API exige une clé privée par application, que ses conditions
  interdisent de publier dans un client distribué. Alternative : Modrinth, qui couvre la plupart des
  mods et modpacks, et l'import de `.mrpack`.
- **Forge / NeoForge reportés en 0.2** : leurs installateurs exécutent des « processeurs » Java qui
  modifient le jeu ; il faut les reproduire fidèlement plutôt que livrer une version approximative.
- **Résolution DNS SRV non faite** : demanderait un résolveur DNS complet ; l'adresse réelle
  (hôte:port) est demandée.
