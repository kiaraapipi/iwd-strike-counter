# iWD Clicker Counter : développement Linux et Windows

## Statut de la candidate 0.2

Cette branche `release/0.2` part du `develop` intégré au commit `0a517aadcac057bf40f464ae26296e03c8e346b5`, issu de la [PR #11](https://github.com/kiaraapipi/iwd-strike-counter/pull/11). Elle porte la maquette validée avec une interface normale agrandie de **25 %** : base logique de **168 × 96 points**, soit **210 × 120 pixels à l’échelle 1**, panneau de **168 × 112 points**, soit **210 × 140 pixels**, et vue ouverte de **168 × 208 points**, soit **210 × 260 pixels**. Les coins sont arrondis, la roue dentée rose s’incline de **35°**, la transition dure **180 ms** et Reset conserve les couleurs d’arrêt d’urgence.

La fonctionnalité initiale a été développée séparément sur `feature/attached-ihm`, puis intégrée dans `develop` avec un commit de fusion. Ses checks finaux sont verts sur le run [51282697643](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51282697643). Ces preuves appartiennent à la feature et ne sont pas réutilisées comme checks de la présente release. À l’origine, `src/app.rs` était identique à celui du `develop` intégré. À la demande explicite de l’utilisateur, les défauts trouvés pendant les essais sont traités sur des branches `bugfix/*` créées depuis cette release et destinées à être fusionnées dans la release. Ces correctifs ne seront pas fusionnés dans `main` ou `develop` sans une nouvelle validation interactive explicite.

L’environnement local de rédaction ne contient ni compilateur Rust, ni session graphique, ni périphériques d’entrée exposés. **La copie locale n’a donc pas été compilée ni exécutée.** La release doit obtenir ses propres checks Format, Linux et Windows. Les preuves de la feature sont dans `tests/VALIDATION-IHM-ATTACHED.md` et celles de cette candidate dans `tests/VALIDATION-RELEASE-0.2.md`.

La candidate `0.1.0-test.1` a été validée pour une première version de test puis fusionnée dans `main` par la [PR #6](https://github.com/kiaraapipi/iwd-strike-counter/pull/6), avant son report dans `develop` par la [PR #7](https://github.com/kiaraapipi/iwd-strike-counter/pull/7). Le défaut de sauvegarde à 300 secondes est documenté dans la [PR #5](https://github.com/kiaraapipi/iwd-strike-counter/pull/5). Ni l’ancienne tête invalide de la PR #8, ni les checks ou artefacts de `0.1.0-test.2` ne sont repris ici.

La PR de cette release vers `main` devra rester en **draft** pendant les essais. Les ZIP et leurs empreintes sont produits par GitHub Actions, sans exécutable stocké dans le dépôt. `main` ne doit pas être modifié avant validation interactive explicite. Les retours et les cases restant à tester sont consignés dans [ROADMAP-V1.md](ROADMAP-V1.md).

Le nom utilisateur et les artefacts restent **0.2** dans `PACKAGE_VERSION`. Cargo exige une version semver complète : `Cargo.toml` porte donc **0.2.0** en interne, et la CI vérifie cette correspondance avant de produire des paquets nommés **0.2**.

Ce jalon écrit un backend Linux `evdev` et un backend Windows `WH_MOUSE_LL`. Ce n’est ni la V1 finale, ni un paquet AppImage, ni une version Windows validée.

## Fonctionnalités écrites

- Capture Linux `evdev` en lecture passive, sans `grab` exclusif.
- Capture Windows `WH_MOUSE_LL` écrite dans un thread dédié, avec boucle de messages et arrêt par `WM_QUIT`.
- Incrément du total dans les threads de capture, sous le mutex de `SharedState`, avant toute notification à egui. La boucle graphique lit ce total et joue les jalons, mais ne conditionne plus le comptage.
- Filtrage Linux sur `BTN_LEFT` et `BTN_RIGHT`, uniquement avec la valeur d’appui `1`.
- Filtrage Windows sur `WM_LBUTTONDOWN` et `WM_RBUTTONDOWN`, avec rejet des indicateurs `LLMHF_INJECTED` et `LLMHF_LOWER_IL_INJECTED`. Une donnée de hook absente entraîne aussi le rejet du clic. Les deux appuis d’un double-clic sont comptés séparément, sans ajouter les messages `DBLCLK`.
- Un seul total cumulé, sans compteur gauche/droit séparé.
- Widget egui de **168 × 96 points logiques** fermé et de **168 × 208 points** ouvert, avec facteur d’interface **1,25** : **210 × 120** puis **210 × 260 pixels à l’échelle 1**, coins arrondis et viewport native transparente.
- Visuel provisoire réduit sous le compteur, avec le nom du graphisme logique accessible par survol et séparateurs de milliers français.
- Déplacement du bloc entier en glissant la zone `iWD` ou la barre du panneau sous X11 et Windows, hors transition animée. Ce geste est désactivé sous Wayland natif plutôt que de promettre une commande non garantie.
- Roue dentée vectorielle dessinée dans egui, rose lorsque le panneau est actif et inclinée de **35°** à l’ouverture.
- Panneau d’options de **168 × 112 points logiques**, soit **210 × 140 pixels à l’échelle 1**, attaché au-dessus sous X11 et Windows dans la même viewport native. Sous Wayland natif, il devient un repli intégré plafonné par la hauteur réelle, sans fenêtre secondaire.
- Déploiement et fermeture du panneau en **180 ms**, avec conservation de l’ancrage sous X11 et Windows. Le layout adaptatif réserve au moins **54 points logiques** au compteur lorsque la hauteur disponible le permet, afin de conserver total, Reset et roue visibles.
- Sous Linux, `--window-backend auto|x11|wayland` choisit le backend. Le mode `auto` privilégie X11/XWayland si `DISPLAY` est disponible, sinon Wayland natif ; les demandes explicites invalides produisent une erreur avant la création de la fenêtre.
- Bouton Reset rouge `#C8283C`, survol `#E8374E` et bord `#FF7E92`, avec confirmation intégrée conservée.
- Option `Toujours au-dessus` pour la session sous X11 et Windows, avec niveau natif demandé à la création puis à chaque changement. Sous Wayland natif, l’interrupteur est inactif et indique qu’une règle KWin `keepAbove` ou le backend X11 est requis. **L’effet réel reste à valider : le défaut signalé n’est pas déclaré corrigé par le seul code.**
- Sauvegarde groupée à un réveil périodique toutes les 5 minutes (300 secondes) par défaut, dans un thread séparé et uniquement si le compteur a changé. Une fermeture normale tente aussi une sauvegarde finale dans ce cas.
- AES-256-GCM avec nonce aléatoire, en-tête authentifié et total chiffré.
- Clé de 32 octets dans le trousseau système via `keyring`, sans repli silencieux vers un fichier en clair.
- Écriture temporaire, synchronisation, revérification puis renommage atomique.
- Copie `counter.v1.bak` de la précédente sauvegarde valide.
- Reset avec nouvelle époque, nouvelle clé et suppression de l’ancienne clé.
- Cycle logique de dix visuels et événements de paliers 1 000/10 000.

Références techniques : [noyau Linux, codes d’événements](https://www.kernel.org/doc/html/latest/input/event-codes.html), [evdev 0.12.1](https://docs.rs/evdev/0.12.1/evdev/), [AES-GCM 0.10.3](https://docs.rs/aes-gcm/0.10.3/aes_gcm/), [keyring 3.6.2](https://docs.rs/crate/keyring/3.6.2/source/README.md), [eframe 0.27.2](https://docs.rs/eframe/0.27.2/eframe/), [egui 0.27.2](https://docs.rs/egui/0.27.2/egui/).

Références du backend et des limites natives : [sélection Linux de winit 0.29.15](https://docs.rs/crate/winit/0.29.15/source/src/platform_impl/linux/mod.rs), [`WindowLevel` de winit](https://docs.rs/winit/0.29.15/winit/window/enum.WindowLevel.html), [API et règles de fenêtres KWin](https://develop.kde.org/docs/plasma/kwin/api/).

Références du filtrage : [Microsoft, `MSLLHOOKSTRUCT`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-msllhookstruct), [Microsoft, `LowLevelMouseProc`](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelmouseproc), [Microsoft, `WM_LBUTTONDBLCLK`](https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-lbuttondblclk), [Microsoft DevBlogs, conversion des clics](https://devblogs.microsoft.com/oldnewthing/20041015-00/?p=37553/), [`windows-sys 0.59.0`](https://docs.rs/windows-sys/0.59.0/windows_sys/Win32/UI/WindowsAndMessaging/struct.MSLLHOOKSTRUCT.html), [`evdev::InputEvent`](https://docs.rs/evdev/0.12.1/evdev/struct.InputEvent.html), [noyau Linux, `uinput`](https://www.kernel.org/doc/html/latest/input/uinput.html).

## Limites de ce jalon

- Les doubles-clics Windows reposent sur deux notifications `DOWN`, sans ajout des messages `DBLCLK` destinés aux fenêtres. Les tests unitaires couvrent cette séquence, mais seule une souris réelle permettra de confirmer exactement +2 sans double comptage dans le hook.
- Les clics injectés Windows sont filtrés par le code, mais ce filtrage et la récupération après un clic injecté restent à valider interactivement.
- **Limite Linux acceptée :** `evdev` ne fournit pas dans `InputEvent` d’indicateur équivalent à `LLMHF_INJECTED`, et `uinput` peut déclarer un périphérique virtuel avec un bus USB. Les clics injectés Linux peuvent donc encore être comptés ; aucun filtrage fiable n’est déclaré.
- Capture Windows interactive, performance du hook et fermeture du thread non validés sur une machine Windows.
- Aucun son joué : `DisabledAudio` sert uniquement de point d’extension.
- Graphismes définitifs non chargés : le widget affiche l’emplacement `GRAPHISME FUTUR` sous le compteur.
- Sous Linux, pas de branchement à chaud des souris : les périphériques sont énumérés au démarrage.
- Position initiale bottom-right, déplacement par `StartDrag`, redimensionnement par `InnerSize`, positionnement par `OuterPosition` et transparence native à valider sous X11/XWayland et Windows. Sous Wayland natif, le correctif n’envoie plus ces commandes fragiles de panneau : le repli intégré et les limites du compositeur doivent être testés.
- Le rendu arrondi, l’animation de 180 ms, la rotation de la roue et la fidélité pixel par pixel à la maquette ne sont pas validés interactivement. Le comportement près du bord supérieur et sur plusieurs écrans reste à tester.
- **Défaut à revalider :** le correctif choisit X11/XWayland automatiquement lorsque c’est possible et n’affiche pas une superposition active sous Wayland natif. Cela ne prouve pas que les autres fenêtres ne passeront plus devant le compteur. Le focus, les règles KWin, X11, Windows et les jeux plein écran doivent faire l’objet d’essais réels avant de cocher une correction.
- L’option `Toujours au-dessus` n’est pas persistée entre deux lancements dans cette implémentation.
- Le focus initial ne peut pas être garanti par `with_active(false)` sur Linux : comportement à mesurer.
- Multi-écrans et comportement en plein écran non validés.
- Les dimensions de base restent en points logiques egui et sont multipliées par **1,25**. Les cibles à l’échelle 1 sont **210 × 120**, **210 × 140** et **210 × 260 pixels** ; leur conversion réelle avec la mise à l’échelle Plasma ou Windows reste à mesurer.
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
--window-backend auto|x11|wayland
                           backend graphique sous Linux, défaut auto
-h, --help                 affiche l’aide
```

`--data-dir` isole les fichiers, pas les entrées du trousseau. Les clés sont nommées par époque dans le service `fr.iwd.clicker-counter`.

Sous Linux, le mode `auto` retire les variables Wayland avant la création de la fenêtre lorsque X11 est disponible, afin de sélectionner X11/XWayland. Pour comparer les deux chemins sur la machine de test :

```bash
./target/release/iwd-clicker-counter --window-backend x11
./target/release/iwd-clicker-counter --window-backend wayland
```

Le second chemin utilise les Options intégrées, désactive le glissement et n’affiche pas le toujours-au-dessus comme actif. Une règle KWin `keepAbove` reste nécessaire si vous voulez tester cette voie native.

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

Les protocoles détaillés sont dans `tests/ACCEPTATION-LINUX.md` et `tests/ACCEPTATION-WINDOWS.md`. Les contrôles locaux initiaux sont consignés dans `tests/VALIDATION-STATIQUE.md` et les résultats CI historiques dans `tests/VALIDATION-CI.md`. Les preuves propres à la feature sont dans `tests/VALIDATION-IHM-ATTACHED.md`, celles de cette release dans `tests/VALIDATION-RELEASE-0.2.md` et celles des correctifs dans `tests/VALIDATION-BUGFIX-0.2.md`.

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
src/app.rs                widget egui, panneau attaché animé et confirmation intégrée
src/audio.rs              point d’extension audio, actuellement silencieux
src/main.rs               configuration et assemblage
```

## 6. Prochaine étape

Les branches `bugfix/*` doivent obtenir leurs propres checks Format, Linux et Windows, puis être fusionnées uniquement dans `release/0.2`. Les protocoles interactifs Linux et Windows restent ensuite à exécuter avant toute fusion de cette release dans `main` ou `develop`.

Le mode **normal/compact** est volontairement exclu de ces correctifs. Il devra faire l’objet d’une branche `feature/*` créée après l’intégration validée de la release dans `develop`.

Pour les prochaines versions, l’utilisateur a fixé la règle **0.1, 0.2, etc.** : le premier chiffre est le majeur, le second est le mineur et s’incrémente à chaque test. La version **1.0** ne sera créée que sur demande explicite après de nombreux essais. Les anciennes candidates ne sont pas renumérotées et le nom du prochain paquet sera demandé avant sa création.
