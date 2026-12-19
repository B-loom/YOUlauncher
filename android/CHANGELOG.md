# YOUlauncher pour Android : builds de test

Chaque build de test a son numéro ici ; le launcher montre la section de la build installée.
Ce fichier n'est jamais publié tel quel : une version publique a ses nouveautés dans NOUVEAUTES.md.

## Build 15 — 19/12/2026

- **Logo YOUlauncher** : le vrai logo (en petit) à côté du pseudo, au lieu du bloc d'herbe.
- **Logo chez l'hôte d'un monde en LAN** : il s'affiche aussi à côté des joueurs qui le rejoignent.
- **Zones vides sur certains serveurs** (Pika…) avec une petite distance d'affichage : les chunks
  autour de toi sont construits même si le serveur ne déplace jamais son centre.

## Build 14 — 19/12/2026

- **Zones vides sur les serveurs 1.21.8 (Pika…)** : le jeu garde ses propres biomes au lieu de
  ceux du serveur, écrits dans l'ancien format et mal lus (eau et sol affichés comme du ciel).
- **Actualités Minecraft** : l'accueil les affiche dès qu'elles arrivent, sans toucher l'écran.
- **Clavier** : toucher un autre champ (l'adresse du serveur sous son nom) ouvre le clavier.
- **Mondes en LAN du PC et de la Switch** : le téléphone écoute leurs annonces (verrou multicast du
  Wi-Fi pris pendant que YOUlauncher est ouvert).
- **Logo YOUlauncher en LAN** : l'hôte d'un monde l'affiche aussi à côté des joueurs qui le
  rejoignent.
- **Options graphiques** : à la manette, gauche et droite règlent directement les curseurs.

## Build 13 — 19/12/2026

- **Actualités Minecraft** : nouvel essai toutes les 15 s si le réseau n'est pas encore prêt (une
  seule erreur au lancement les faisait disparaître).
- **Menus du jeu au style du PC** (Options en rangées, cases à cocher), plus les boutons de
  Minecraft.
- **Version du serveur : 26.3** par défaut, même si Auto était enregistré.
- **Logo YOUlauncher** à côté des autres joueurs YOUlauncher dans un monde en LAN.
- **Monde en LAN du PC** : l'annonce passe aussi en diffusion, pour qu'il s'affiche.
- **Nouveautés de la version 1.0.0** : la liste complète.

## Build 12 — 18/12/2026

- **Plein écran** : plus de barre de navigation (glisser depuis le bord pour la revoir) ni de bande
  noire autour de la caméra.
- **Le clavier ne cache plus** le champ où tu écris : l'écran remonte au-dessus.
- **Succès et astuces sous le compteur d'images**, plus derrière.
- **Version du serveur : 26.3** par défaut ; **ton logo** à côté de ton pseudo, même hors ligne.
- **LAN** avec le PC dans les deux sens.
- Le PC refuse d'envoyer au téléphone ce qui est fait pour la Switch, et l'inverse.

## Build 11 — 18/12/2026

- **Crédits** : le bouton ✕ les ferme.
- **Actualités Minecraft** sur l'accueil (les notes de version de Mojang, avec leurs images).
- **Plusieurs pseudos hors ligne** dans Comptes : ajouter, choisir, retirer.
- **Tutoriel** après l'assistant (5 pages), à revoir dans Paramètres.
- **Sur le PC**, les textes renvoient à Comptes > Console et téléphone > **Android** (un vrai choix
  maintenant), avec **Tout envoyer** et **Tout récupérer**.
- **Monde en LAN** ouvert aux joueurs hors ligne ; onglet **YOUlauncher** à la création du monde ;
  logo YOUlauncher à côté du nom des joueurs YOUlauncher.
- **Mise à jour obligatoire** : si une version plus récente est marquée obligatoire, Jouer attend
  qu'elle soit installée.

## Build 10 — 17/12/2026

- **Tes mondes s'ouvrent à nouveau** (« Échec de l'accès au monde » depuis la build 8) : avant d'ouvrir un monde, le jeu pose un verrou sur son fichier `session.lock`, et le stockage partagé du téléphone, où se trouve maintenant le dossier YOUlauncher, ne connaît pas les verrous. Le monde s'ouvre maintenant sans verrou là-bas : de toute façon, une seule partie tourne à la fois sur le téléphone.

## Build 9 — 17/12/2026

- **Les boutons « Ouvrir le dossier » du jeu disent quoi faire** : quand le dossier ne peut pas encore s'ouvrir (accès aux fichiers pas encore donné, ou donné mais tes fichiers pas encore rangés), une notification en haut à droite du jeu l'explique : il suffit d'appuyer sur « Quitter le jeu », et le launcher range tes mondes et packs dans le dossier YOUlauncher.
- **Plus de bulle d'aide à l'ouverture de l'inventaire** : le curseur n'est plus placé au milieu de l'écran quand un écran s'ouvre, donc l'objet qui s'y trouvait ne montre plus son nom tant que tu n'as pas touché l'écran.

## Build 8 — 17/12/2026

- **Quitter le jeu revient enfin au launcher** : en se fermant, le launcher garde son affichage à moitié détruit, et la puce graphique (Mali) croyait l'écran encore pris ; le launcher le libère maintenant complètement avant de lancer le jeu, et peut donc le reprendre au retour.
- **S'accroupir marche** avec la flèche du bas (maintenue, ou touchée deux fois pour rester accroupi), et le sprint au joystick poussé à fond aussi : le jeu relâchait à chaque image la touche Maj (ou Ctrl) des boutons, faute de vrai clavier pour la tenir.
- **Bouton Accroupir retiré** : la flèche du bas fait déjà la même chose.
- **Bouton Souris dans les menus de Minecraft** (écran titre, Solo, Multijoueur, Options…), en haut tout à droite.
- **Recherche du mode créatif** : après avoir caché le clavier, appuyer ailleurs (un objet, un onglet) ne le fait plus revenir ; seul un appui sur la barre de recherche le rouvre.
- **Plus de grosse bulle d'aide qui reste** (« La version de Minecraft… » dans Options YOUlauncher, les objets de l'inventaire) : une fois le doigt levé, plus rien n'est « survolé ».
- **Tes fichiers visibles** : avec « Accès à tous les fichiers » (Paramètres > Tes fichiers, ou les boutons « Ouvrir le dossier » du jeu), tes mondes, packs et captures vont dans un dossier **YOUlauncher** du téléphone, que Mes fichiers ouvre ; Android 15 cache Android/data à toutes les applis de fichiers.

## Build 7 — 17/12/2026

- **Tab** ne s'affiche vraiment qu'en multijoueur (il restait visible en solo).
- **Compteur de FPS** placé sous la rangée de boutons du haut : boutons et compteur restent lisibles.
- **Plus de chute à 30 FPS en jouant** : les appuis sur l'écran comptent enfin comme une activité ; le jeu ne te croit plus inactif au bout d'une minute (30 FPS) ou de dix (10 FPS).
- **Bouton Souris** : glisser le doigt, même lentement, déplace seulement la flèche ; pour glisser-déposer, reste appuyé un instant sans bouger, puis glisse.
- **Après « Quitter » dans le launcher**, l'application se ferme complètement : la rouvrir ne reste plus bloqué sur le logo.
- **Quitter le jeu** : le journal note maintenant ce que le jeu libère en partant, pour trouver pourquoi le launcher ne reprend pas l'écran.

## Build 6 — 16/12/2026

- **Boutons devant le compteur de FPS** : tous les boutons tactiles sont dessinés par-dessus, rien ne se cache dessous.
- **Bouton Souris** (à côté de Tab) : allumé, ton doigt devient un pavé tactile dans l'inventaire, les coffres, les menus et le chat, avec une flèche à l'écran. Un appui = clic gauche ; un appui avec un 2e doigt posé = clic droit ; rester appuyé puis glisser = glisser-déposer.
- **Bouton Accroupir** : un appui pour s'accroupir, un autre pour se relever.
- **Tab** ne s'affiche que sur un serveur (multijoueur) ; l'éditeur le montre toujours pour le déplacer.
- **Plus de 30 FPS bloqués** : quand une image prenait un peu trop de temps (après l'éditeur de boutons par exemple), le jeu tombait à 30 images par seconde ; il garde maintenant tout ce que le téléphone peut afficher.
- **Quitter le jeu** : le launcher attend jusqu'à 10 secondes que le jeu libère l'écran, au lieu de relancer le jeu tout seul (ce qui ressemblait à un jeu figé). Si l'écran ne se libère vraiment pas, l'application se ferme proprement ; rouvre-la, elle démarre sur le launcher.
- **Langue du launcher** : elle suit vraiment la langue du téléphone (elle restait en français).
- **Changer la langue du téléphone** pendant que YOUlauncher est ouvert ne le bloque plus (« YOUlauncher ne répond pas »).
- **Écran de chargement** : il reste affiché jusqu'au jeu, au lieu d'un écran vide.
- **Éditeur de boutons** : la touche Entrée du clavier valide le texte du bouton.
- **Chat** : un ✕ pour le fermer quand le clavier est caché.

## Build 5 — 16/12/2026

- **Écran de chargement** quand tu appuies sur Jouer : « Le jeu se lance… », comme sur la Switch, jusqu'à l'écran du jeu.
- **Quitter le jeu** te ramène au launcher au lieu de fermer l'application.
- **Plus d'écran noir** quand tu reviens sur YOUlauncher après une autre application : le jeu se met en pause et l'image revient.
- **Compte Microsoft sur les serveurs** (Hypixel...) : la session est rangée dans le dossier privé de l'application, le jeu l'accepte enfin.
- **Serveurs** : le nombre de joueurs s'affiche tout de suite, sans toucher l'écran.
- **Clavier** : dans la recherche du créatif, la liste des mondes et les autres menus, il ne s'ouvre que quand tu touches la barre de texte. Le chat, les panneaux et les livres l'ouvrent tout de suite.
- **Chat au-dessus du clavier** : tu vois ce que tu écris et les messages des autres.
- **Packs de ressources** : « Ouvrir le dossier des packs » montre l'adresse et le code pour les envoyer depuis le PC, ou un bouton « Dossier sur le téléphone » qui ouvre le dossier dans l'application Fichiers.
- **Ouvrir le dossier du monde** l'ouvre dans l'application Fichiers du téléphone.
- **Bouton ✕** en haut à droite pour fermer l'inventaire, un coffre, un four...
- **Nouveaux boutons** : Tab (liste des joueurs), Casser et Poser.
- **Éditeur de boutons** (crayon en haut à gauche) : déplace les boutons en les glissant, change leur texte, leur touche ou leur taille, supprime-les ou ajoutes-en ; ils sont gardés.
- **Langue** : le launcher suit la langue du téléphone (français, anglais, espagnol, allemand, italien, portugais).

## Build 4 — 16/12/2026

- **Le launcher YOUlauncher** : le même que sur PC et sur la Switch (Accueil, Jouer, Serveurs, Captures et mondes, Comptes, Paramètres, nouveautés), au doigt. La touche Retour d'Android revient en arrière.
- **Premier lancement** : thème, qualité de l'image, Minecraft vérifié une fois sur ton PC, puis les ressources du jeu reçues du PC par le Wi-Fi.
- **Commandes tactiles en jeu** : joystick à gauche (poussé à fond, tu cours), caméra en glissant à droite, appui court pour utiliser ou poser, appui long pour casser ou attaquer, boutons sauter, s'accroupir (deux appuis : reste accroupi), inventaire, jeter, chat et pause ; un appui sur la barre d'objets choisit l'emplacement.
- **Échanges avec le PC** : mondes et packs de ressources dans les deux sens, comme la Switch, et les ressources du jeu.
- **Échanges avec la Switch** : récupère les mondes de ta Switch, envoie-lui tes mondes et tes packs.
- **Compte Microsoft** : la session envoyée par le PC pour les serveurs en ligne, avec ta tête de skin.
- **Mises à jour** : YOUlauncher cherche une nouvelle version sur GitHub ; le navigateur la télécharge, tu l'installes par-dessus (tes mondes restent).
- **Retour au launcher** quand tu quittes le jeu.
