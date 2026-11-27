# Compiler YOUlauncher

Aucun Python, Node.js ni Visual Studio n'est nécessaire.

## Windows

1. Installer Rust avec rustup (https://rustup.rs) en choisissant la chaîne **GNU**, qui embarque son
   propre éditeur de liens :

   ```
   rustup-init.exe -y --default-host x86_64-pc-windows-gnu --profile minimal
   ```

   La chaîne MSVC fonctionne aussi si « Desktop development with C++ » est installé.
2. Compiler :

   ```
   cargo build --release
   ```

   Résultat : `target\release\YOUlauncher.exe` (environ 10 Mo, aucune DLL à côté).
3. Tests du moteur :

   ```
   cargo test --workspace
   ```

Sur un i3 / 8 Go, la première compilation prend 5 à 10 minutes (les dépendances), les suivantes
quelques dizaines de secondes. Les dépendances sont compilées optimisées même en mode debug
(`[profile.dev.package."*"]`), pour que l'interface reste fluide pendant le développement.

## Version portable

Créer un fichier vide `portable.txt` à côté de `YOUlauncher.exe` : les données vont alors dans
`data\` à côté de l'exécutable (clé USB, autre disque). Le script `packaging\make-portable.ps1`
prépare un dossier prêt à zipper.

## Linux (préparé, non testé à ce jour)

Le code n'utilise que des crates multiplateformes (`eframe` glow/wayland/x11, `keyring` Secret
Service, `rfd`, `trash`). Dépendances système attendues : bibliothèques X11/Wayland et OpenGL,
GTK 3 pour les boîtes de dialogue, un service Secret Service (GNOME Keyring, KWallet).

```
cargo build --release
```

## Options de compilation

- `YOULAUNCHER_MSA_CLIENT_ID` : client ID Microsoft intégré à l'exécutable (voir
  `microsoft-auth.md`).
- `YOULAUNCHER_HOME` (à l'exécution) : dossier de données alternatif.
