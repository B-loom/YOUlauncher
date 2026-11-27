# Connexion Microsoft : obtenir un client ID

Mojang n'autorise la connexion à `api.minecraftservices.com` qu'aux **applications Azure qu'il a
approuvées**. Une application non approuvée reçoit `403 Invalid app registration` à la dernière
étape. YOUlauncher n'utilise jamais l'identifiant d'une autre application (launcher officiel ou
autre launcher) : c'est interdit et ces identifiants peuvent être révoqués.

## 1. Créer l'application Azure (gratuit)

1. https://portal.azure.com → **Microsoft Entra ID** → **Inscriptions d'applications** → **Nouvelle inscription**.
2. Nom : `YOUlauncher` (affiché sur la page de consentement).
3. Types de comptes : **Comptes Microsoft personnels uniquement**.
4. URI de redirection : plateforme **« Client mobile et de bureau »** → `http://localhost`
   (connexion par le navigateur ; Microsoft ignore le port pour localhost, YOUlauncher en choisit un
   libre à chaque connexion).
5. Après création : **Authentification** → **Paramètres avancés** → **Autoriser les flux de clients
   publics : Oui**.
6. Copier l'**ID d'application (client)** (un GUID).

## 2. Demander l'accès à l'API Minecraft

Formulaire de Mojang : https://aka.ms/mce-reviewappid (« Minecraft Java App ID review »). Indiquer le
client ID, le nom, une description (« launcher Minecraft open source en Rust ; connecte les joueurs
avec leur compte Microsoft ») et l'adresse du projet. L'approbation prend de quelques jours à
quelques semaines.

## 3. Le renseigner dans YOUlauncher

Au choix :

- Paramètres → Connexion Microsoft → Client ID Azure (ou directement dans la page Comptes) ;
- variable d'environnement `YOULAUNCHER_MSA_CLIENT_ID` ;
- à la compilation : `YOULAUNCHER_MSA_CLIENT_ID=… cargo build --release` (les client ID sont
  publics, ce n'est pas un secret).

## Ce que fait YOUlauncher

1. **Par le navigateur (bouton principal, comme les autres launchers)** : YOUlauncher ouvre un
   serveur local à usage unique sur `127.0.0.1`/`::1` (port libre), puis ouvre dans le navigateur
   `login.microsoftonline.com/consumers/oauth2/v2.0/authorize` (code d'autorisation + PKCE S256,
   `state` aléatoire vérifié, portée `XboxLive.signin offline_access`). Après connexion, Microsoft
   redirige vers `http://localhost:<port>/?code=…` ; le code est échangé avec le `code_verifier`.
   Délai : 10 minutes, annulable.
   **Avec un code (lien secondaire)** : `…/devicecode` → code affiché, page `microsoft.com/link`
   ouverte ; attente de validation (`authorization_pending`, `slow_down` respectés).
3. Xbox Live (`user.auth.xboxlive.com`), XSTS (`xsts.auth.xboxlive.com`) avec messages clairs pour
   les codes `XErr` (pas de profil Xbox, pays, compte enfant…).
4. `login_with_xbox` → jeton Minecraft (24 h), puis `minecraft/profile` (pseudo, UUID, skin). Un
   compte sans profil Java Edition est refusé avec explication.
5. Jeton de renouvellement et jeton Minecraft dans le Gestionnaire d'identifiants Windows ; le jeton
   est renouvelé automatiquement s'il expire dans moins de 10 minutes.

Tant que le client ID n'est pas approuvé, les **profils hors ligne** fonctionnent pour le solo et
les serveurs qui autorisent explicitement le mode hors ligne.
