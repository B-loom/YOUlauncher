# Crates tierces modifiées pour la Nintendo Switch

Copies de crates de crates.io, avec la seule différence que la Switch demande. Le système de la
Switch s'appelle Horizon OS (`target_os = "horizon"`, comme la 3DS) : ces crates prenaient
`target_os = "horizon"` pour la 3DS (ARM 32 bits, sockets de libctru). La Switch est en aarch64
avec libnx, dont les sockets suivent FreeBSD. `switch/Cargo.toml` les branche par `[patch.crates-io]`.
Chaque crate garde sa licence (fichiers LICENSE* de son dossier).

| Crate | Version | Modification |
|---|---|---|
| `libc` | 0.2.191 | Module `src/unix/newlib/switch` : types, structures et constantes de devkitA64/libnx (64 bits). Valeurs lues dans les en-têtes (`tools/libc_probe.py`), vérifiées à la compilation (`tools/libc-check`). |
| `winit` | 0.30.13 | Plate-forme `src/platform_impl/switch` : fenêtre `NWindow` de libnx (720p portable, 1080p docké), écran tactile vu comme une souris, clavier et souris USB, focus du menu HOME, fermeture demandée par le système. Fenêtre remise à EGL comme une fenêtre Android. |
| `rustix` | 1.1.5 | cfg `switch` (`build.rs`) : `sockaddr` avec `sa_len`, famille sur 8 bits, `pollfd` en `short`, pas de `MSG_MORE`, `ClockId` sur 64 bits. |
| `mio` | 1.2.4 | `pollfd` en `short`, `sin_len` dans `sockaddr_in`, `Waker` par une paire de sockets UDP en boucle locale (ni tube ni `eventfd` sur la Switch). |
| `socket2` | 0.5.10 | La Switch suit les listes `cfg` de la Vita (newlib, sockets BSD limités), sauf `set_nonblocking` par `fcntl` et le keepalive TCP complet (`TCP_KEEPINTVL`, `TCP_KEEPCNT`). Pas d'`accept4`. |
| `os_pipe` | 1.2.3 | Pas de tubes sur la Switch : `Unsupported`. |
| `fs4` | 1.1.0 | Pas de `flock` : les verrous sont accordés (aucun autre processus). `allocate` par `set_len`, `statvfs` `Unsupported`. |
| `fs-set-times` | 0.20.3 | Pas de `utimensat`/`futimens` : `Unsupported`. |
| `arboard` | 3.7.0 | Presse-papiers gardé dans le processus (`src/platform/switch.rs`). |
| `wgpu`, `wgpu-core`, `wgpu-core-deps-windows-linux-android` | 30.0.1 | Le moteur OpenGL ES accepté aussi sur Horizon OS en aarch64 (il l'était sur Windows, Linux, Android et FreeBSD). |
| `cpal` | 0.16.0 | Moteur `src/host/horizon` : la sortie son par `audout` de libnx (stéréo 16 bits, 48 kHz, 4 tampons de 1024 images), dont le C est `crates/nx-sys/src/audio.c`. Les deux viennent de Lciarallo/horizon-nx (GPL-3.0) : ce moteur et `audio.c` sont sous GPL-3.0, le reste de cpal sous Apache-2.0. |
| `ring` | 0.17.14 | Assembleur aarch64 « linux64 » (ELF) sur Horizon OS, qu'il ne connaissait que pour la 3DS. |
| `cap-std`, `cap-fs-ext` | 3.4.6 (API) | Pas une copie : l'API utilisée par le jeu, sur `std::fs` (`cap-std-switch`, `cap-fs-ext-switch`). Un `Dir` y est un chemin : pas de bac à sable, mais rien à fuir sur la carte SD (FAT sans liens) et aucun mod sur la Switch. |

Le moteur garde ses propres copies (`engine/third_party` : `wgpu-hal`, `naga`, `libmimalloc-sys`).
`wgpu-hal` y reçoit aussi le chemin Switch (EGL statique, fenêtre `NWindow`, double tampon).
