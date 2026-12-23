# iWD Clicker Counter : candidate de test Linux et Windows 0.1.0-test.2

## Statut honnête

Ce projet a été écrit dans un environnement Linux sans compilateur Rust, sans session graphique et sans périphériques d’entrée exposés. **La copie locale n’a donc pas été compilée ni exécutée.** La fonctionnalité IHM a été développée sur `feature/compact-window-options`, puis intégrée dans `develop` par la [PR #9](https://github.com/kiaraapipi/iwd-strike-counter/pull/9). Sur la tête feature `2e10c3a96ac16f5ccf835d0f2456c7b0afa2205c`, le [run `51270449671`](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51270449671) a obtenu trois succès pour Format, Linux et Windows. Ces preuves appartiennent à la feature et ne sont pas transposées à la présente release.

La base exacte de `release/0.1.0-test.2` est le commit `ffdf79397db5710fc8021ae08ca9958a8fd4f155` sur `develop`, issu de cette fusion. Cette branche ne modifie que le versionnement, l’aide, la documentation, les notes, le packaging et les validations. **Ses propres checks doivent être lus sur sa tête de release.**

La candidate `0.1.0-test.1` a été validée par l’utilisateur sur les essais explicitement cochés, puis fusionnée dans `main` par la [PR #6](https://github.com/kiaraapipi/iwd-strike-counter/pull/6), avant son report dans `develop` par la [PR #7](https://github.com/kiaraapipi/iwd-strike-counter/pull/7). Les essais non réalisés n’ont jamais été considérés comme réussis.

Les retours IHM sont consignés dans [ROADMAP-V1.md](ROADMAP-V1.md) : format 168 × 72 points logiques, visuel sous le compteur, fenêtre déplaçable, roue dentée, options accolées et option « Toujours au-dessus ». Leur présence dans le code ne valide pas leur comportement interactif.

Les ZIP sont produits par GitHub Actions après succès des jobs de cette PR de release. La PR reste en **draft** pendant les essais et ne doit pas être fusionnée dans `main` sans une nouvelle validation explicite. Aucun exécutable n’est stocké dans le dépôt.

Ce jalon écrit un backend Linux `evdev` et un backend Windows `WH_MOUSE_LL`. Ce n’est ni la V1 finale, ni un paquet AppImage, ni une version Windows validée.

## Fonctionnalités écrites

- Capture Linux `evdev` en lecture passive, sans `grab` exclusif.
- Capture Windows `WH_MOUSE_LL` écrite dans un thread dédié, avec boucle de messages et arrêt par `WM_QUIT`.
- Filtrage Linux sur `BTN_LEFT` et `BTN_RIGHT`, uniquement avec la valeur d’appui `1`.
- Filtrage Windows sur `WM_LBUTTONDOWN` et `WM_RBUTTONDOWN`, avec rejet des indicateurs `LLMHF_INJECTED` et `LLMHF_LOWER_IL_INJECTED`. Une donnée de hook absente entraîne aussi le rejet du clic. Les deux appuis d’un double-clic sont comptés séparément, sans ajouter les messages `DBLCLK`.
- Un seul total cumulé, sans compteur gauche/droit séparé.
- Widget egui compact de **168 × 72 points logiques maximum**, palette iWD et confirmation de Reset intégrée.
- Visuel provisoire réduit sous le compteur, avec le nom du graphisme logique accessible par survol.
- Déplacement de la fenêtre en glissant la zone `iWD` de la barre supérieure.
- Bouton `⚙` ouvrant une fenêtre d’options native secondaire lorsque la plateforme le permet, avec repli compact intégré sinon.
- Options accolées au-dessus de la fenêtre principale lorsque l’espace le permet, sinon placées en dessous.
- Option `Toujours au-dessus` pour la session, appliquée à la fenêtre principale et au panneau d’options. La case est cochée au lancement, sans préjuger de l’effet réel du système.
- Sauvegarde groupée à un réveil périodique toutes les 5 minutes (300 secondes) par défaut, dans un thread séparé et uniquement si le compteur a changé. Une fermeture normale tente aussi une sauvegarde finale dans ce cas.
- AES-256-GCM avec nonce aléatoire, en-tête authentifié et total chiffré.
- Clé de 32 octets dans le trousseau système via `keyring`, sans repli silencieux vers un fichier en clair.
- Écriture temporaire, synchronisation, revérification puis renommage atomique.
- Copie `counter.v1.bak` de la précédente sauvegarde valide.
- Reset avec nouvelle époque, nouvelle clé et suppression de l’ancienne clé.
- Cycle logique de dix visuels et événements de paliers 1 000/10 000.

Références techniques : [noyau Linux, codes d’événements](https://www.kernel.org/doc/html/latest/input/event-codes.html), [evdev 0.12.1](https://docs.rs/evdev/0.12.1/evdev/), [AES-GCM 0.10.3](https://docs.rs/aes-gcm/0.10.3/aes_gcm/), [keyring 3.6.2](https://docs.rs/crate/keyring/3.6.2/source/README.md), [eframe 0.27.2](https://docs.rs/eframe/0.27.2/eframe/), [egui 0.27.2](https://docs.rs/egui/0.27.2/egui/).

Références du filtrage : [Microsoft, `MSLLHOOKSTRUCT`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-msllhookstruct), [Microsoft, `LowLevelMouseProc`](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelmouseproc), [Microsoft, `WM_LBUTTONDBLCLK`](https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-lbuttondblclk), [Microsoft DevBlogs, conversion des clics](https://devblogs.microsoft.com/oldnewthing/20041015-00/?p=37553/), [`windows-sys 0.59.0`](https://docs.rs/windows-sys/0.59.0/windows_sys/Win32/UI/WindowsAndMessaging/struct.MSLLHOOKSTRUCT.html), [`evdev::InputEvent`](https://docs.rs/evdev/0.12.1/evdev/struct.InputEvent.html), [noyau Linux, `uinput`](https://www.kernel.org/doc/html/latest/input/uinput.html).

## Limites de ce jalon

- Les doubles-clics Windows reposent sur deux notifications `DOWN`, sans ajout des messages `DBLCLK` destinés aux fenêtres. Les tests unitaires couvrent cette séquence, mais seule une souris réelle permettra de confirmer exactement +2 sans double comptage dans le hook.
- Les clics injectés Windows sont filtrés par le code, mais ce filtrage et la récupération après un clic injecté restent à valider interactivement.
- **Limite Linux acceptée :** `evdev` ne fournit pas dans `InputEvent` d’indicateur équivalent à `LLMHF_INJECTED`, et `uinput` peut déclarer un périphérique virtuel avec un bus USB. Les clics injectés Linux peuvent donc encore être comptés ; aucun filtrage fiable n’est déclaré.
- Capture Windows interactive, performance du hook et fermeture du thread non validés sur une machine Windows.
- Aucun son joué : `DisabledAudio` sert uniquement de point d’extension.
- Graphismes définitifs non chargés : le widget affiche `iWD PROVISOIRE`.
- Sous Linux, pas de branchement à chaud des souris : les périphériques sont énumérés au démarrage.
- Position initiale bottom-right, déplacement par `StartDrag` et attachement des options à valider sous X11 et KDE Wayland. L’intégration KWin/Wayland peut limiter ces commandes.
- L’option `Toujours au-dessus` utilise `ViewportCommand::WindowLevel`. Son effet réel avec le focus, Wayland et les jeux plein écran reste à observer, sans garantie préalable.
- L’option `Toujours au-dessus` n’est pas persistée entre deux lancements dans cette candidate.
- Le focus initial ne peut pas être garanti par `with_active(false)` sur Linux : comportement à mesurer.
- Multi-écrans et comportement en plein écran non validés.
- Dimensions et marge sont exprimées en points logiques egui : leur conversion en pixels physiques avec la mise à l’échelle Plasma reste à mesurer.
- La déduplication utilise les chemins des périphériques ; plusieurs nœuds exposant la même souris restent à tester.
- Pas de backend XRecord distinct : evdev est le seul backend Linux de ce prototype, y compris si la session X11 l’utilise avec les droits appropriés.
- Pas de mesures RAM, CPU, FPS, frame times ou latence. Les cibles du CDC ne sont pas validées.
- La fenêtre de perte en cas de crash ou d’arrêt forcé peut atteindre l’intervalle de sauvegarde, réglé à 5 minutes par défaut, plus l’écriture en cours. Ces arrêts ne déclenchent pas la sauvegarde finale de fermeture normale.

## 1. Préparer la compilation sur Bazzite

La compilation se fait dans un conteneur Fedora pour ne pas installer la chaîne de développement sur le système atomic. Adapter le chemin du projet après extraction de l’archive.

```bash
distrobox create --name clicker-counter --image registry.fedoraproject.org/fedora-toolbox:45
distrobox enter clicker-counter

sudo dnf install -y \
  rust cargo rustfmt clippy gcc pkgconf-pkg-config dbus-devel \
  libX11-devel libXcursor-devel libXrandr-devel libXi-devel libXinerama-devel \
  libwayland-devel libxkbcommon-devel libxkbcommon-x11-devel

cd /chemin/vers/clicker-counter
bash scripts/build-bazzite.sh
```

Le script applique `cargo fmt`, vérifie le format avec `cargo fmt --check`, puis enchaîne `clippy -D warnings`, `cargo test` et `cargo build --release`. **S’il échoue, conserver le message complet** : il servira à corriger le prototype.

Environnement de conteneur : [Distrobox](https://distrobox.it/), [Fedora Toolbox](https://docs.fedoraproject.org/en-US/toolbox/), [Bazzite](https://www.bazzite.gg/).

Pour les lancements et l’installation de la règle udev, revenez dans un terminal de **l’hôte Bazzite**, pas dans le conteneur, avec `exit`. Le dossier personnel reste accessible après extraction. Si le binaire ne trouve pas une bibliothèque sur l’hôte, consignez l’erreur complète avant toute installation supplémentaire.

## 2. Premier lancement sans capture

```bash
./target/release/iwd-clicker-counter --no-capture
```

Ce mode permet de vérifier l’ouverture du widget et le stockage sans accès aux périphériques. Les clics ne sont pas comptés dans ce mode.

Au premier lancement, KWallet ou le service de secrets peut demander une autorisation. Si le trousseau est indisponible, l’application doit afficher une erreur au lieu de créer une sauvegarde en clair.

Emplacement par défaut :

```text
$XDG_DATA_HOME/iwd/clicker-counter/counter.v1
```

ou, si `XDG_DATA_HOME` est absent :

```text
~/.local/share/iwd/clicker-counter/counter.v1
```

Sous Windows, l’emplacement prévu est :

```text
%LOCALAPPDATA%\iWD\ClickerCounter\counter.v1
```

Options utiles :

```text
--data-dir CHEMIN          utilise un autre dossier de sauvegarde
--save-interval-secs N     intervalle de 1 à 3600 secondes, défaut 300 (5 minutes)
--no-capture               désactive la capture native
-h, --help                 affiche l’aide
```

`--data-dir` isole les fichiers, pas les entrées du trousseau. Les clés sont nommées par époque dans le service `fr.iwd.clicker-counter`.

## 3. Autoriser la capture souris

L’application ne demande pas à tourner en root. La règle fournie utilise `uaccess` pour la session active et exclut les périphériques marqués comme claviers.

```bash
bash scripts/install-input-access.sh
```

Le script demande confirmation, installe la règle avec `sudo`, recharge udev et déclenche une réévaluation. Ensuite :

1. Reconnecter la souris.
2. Fermer puis rouvrir la session Plasma.
3. Lancer `./target/release/iwd-clicker-counter` sans `--no-capture`.
4. Vérifier qu’aucun message « Aucune souris accessible » ne reste affiché.

Pour inspecter un périphérique :

```bash
udevadm info --query=property --name=/dev/input/eventX
```

Remplacer `eventX` par le nœud concerné. Un périphérique marqué à la fois `ID_INPUT_MOUSE=1` et `ID_INPUT_KEYBOARD=1` est volontairement exclu par cette première règle.

Pour retirer l’autorisation :

```bash
bash scripts/uninstall-input-access.sh
```

Références : [systemd, règles uaccess](https://cgit.freedesktop.org/systemd/systemd/tree/src/login/70-uaccess.rules), [manpages udev](https://www.freedesktop.org/software/systemd/man/latest/udev.html), [documentation evdev du noyau](https://www.kernel.org/doc/html/latest/input/event-codes.html).

## 4. Tests et mesures

Les protocoles détaillés sont dans `tests/ACCEPTATION-LINUX.md` et `tests/ACCEPTATION-WINDOWS.md`. Les contrôles locaux initiaux sont consignés dans `tests/VALIDATION-STATIQUE.md` et les résultats CI dans `tests/VALIDATION-CI.md`.

Mesure du processus pendant une session :

```bash
bash scripts/measure-process.sh ./target/release/iwd-clicker-counter
```

Le script produit du CSV avec RSS et CPU, puis un maximum de RSS et une moyenne CPU. Il ne mesure ni les FPS, ni les frame times, ni la latence des entrées. Ces mesures de jeu resteront à faire selon la section 7 du CDC.

## 5. Organisation

```text
src/core.rs               total, paliers, cycle visuel, état partagé
src/capture.rs            cycle de vie commun et choix du backend
src/capture/linux.rs      énumération et lecture evdev passive
src/capture/windows.rs    hook WH_MOUSE_LL, thread et filtrage Windows
src/storage.rs            AES-GCM, format, atomicité, copie et récupération
src/keystore.rs           trousseau système et clés par époque
src/saver.rs              thread de sauvegarde groupée et Reset
src/app.rs                widget egui et confirmation intégrée
src/audio.rs              point d’extension audio, actuellement silencieux
src/main.rs               configuration et assemblage
```

## 6. Prochaine étape

Après les trois jobs verts de cette PR de release, télécharger les artefacts Linux et Windows depuis le run, vérifier leurs empreintes SHA-256 puis exécuter les protocoles interactifs des deux plateformes. Consigner chaque essai réalisé et chaque essai non réalisé dans `ROADMAP-V1.md`. La PR reste en draft pendant ces validations. Aucun développement de fonctionnalité ne doit être commité sur `release/*` et aucune fusion dans `main` n’est autorisée sans validation explicite.
