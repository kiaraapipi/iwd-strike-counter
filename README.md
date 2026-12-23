# iWD Clicker Counter : développement Linux et Windows

## Statut de la candidate 0.1.0-test.3

Cette branche `release/0.1.0-test.3` part du `develop` intégré au commit `0a517aadcac057bf40f464ae26296e03c8e346b5`, issu de la [PR #11](https://github.com/kiaraapipi/iwd-strike-counter/pull/11). Elle porte la maquette validée : fenêtre principale de **168 × 96 points logiques**, panneau attaché de **168 × 112 points** au-dessus, vue ouverte de **168 × 208 points**, coins arrondis, roue dentée rose inclinée de **35°**, transition de **180 ms** et Reset aux couleurs d’arrêt d’urgence.

La fonctionnalité initiale a été développée séparément sur `feature/attached-ihm`, puis intégrée dans `develop` avec un commit de fusion. Ses checks finaux sont verts sur le run [51282697643](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51282697643). Ces preuves appartiennent à la feature et ne sont pas réutilisées comme checks de la présente release. À l’origine, `src/app.rs` était identique à celui du `develop` intégré. À la demande explicite de l’utilisateur, les défauts trouvés pendant les essais sont maintenant corrigés sur des branches `bugfix/*` créées depuis cette release, puis fusionnés dans la release. Elles ne sont pas fusionnées dans `main` ou `develop` sans une nouvelle validation interactive explicite.

L’environnement local de rédaction ne contient ni compilateur Rust, ni session graphique, ni périphériques d’entrée exposés. **La copie locale n’a donc pas été compilée ni exécutée.** La release doit obtenir ses propres checks Format, Linux et Windows. Les preuves de la feature sont dans `tests/VALIDATION-IHM-ATTACHED.md` et celles de cette candidate dans `tests/VALIDATION-RELEASE-0.1.0-test.3.md`.

La candidate `0.1.0-test.1` a été validée pour une première version de test puis fusionnée dans `main` par la [PR #6](https://github.com/kiaraapipi/iwd-strike-counter/pull/6), avant son report dans `develop` par la [PR #7](https://github.com/kiaraapipi/iwd-strike-counter/pull/7). Le défaut de sauvegarde à 300 secondes est documenté dans la [PR #5](https://github.com/kiaraapipi/iwd-strike-counter/pull/5). Ni l’ancienne tête invalide de la PR #8, ni les checks ou artefacts de `0.1.0-test.2` ne sont repris ici.

La PR de cette release vers `main` reste en **draft** pendant les essais. Les ZIP et leurs empreintes sont produits par GitHub Actions, sans exécutable stocké dans le dépôt. `main` ne doit pas être modifié avant validation interactive explicite. Les retours et les cases restant à tester sont consignés dans [ROADMAP-V1.md](ROADMAP-V1.md).

Ce jalon écrit un backend Linux `evdev` et un backend Windows `WH_MOUSE_LL`. Ce n’est ni la V1 finale, ni un paquet AppImage, ni une version Windows validée.

## Fonctionnalités écrites

- Capture Linux `evdev` en lecture passive, sans `grab` exclusif.
- Capture Windows `WH_MOUSE_LL` écrite dans un thread dédié, avec boucle de messages et arrêt par `WM_QUIT`.
- Incrément du total dans les threads de capture, sous le mutex de `SharedState`, avant toute notification à egui. La boucle graphique lit ce total et joue les jalons, mais ne conditionne plus le comptage.
- Filtrage Linux sur `BTN_LEFT` et `BTN_RIGHT`, uniquement avec la valeur d’appui `1`.
- Filtrage Windows sur `WM_LBUTTONDOWN` et `WM_RBUTTONDOWN`, avec rejet des indicateurs `LLMHF_INJECTED` et `LLMHF_LOWER_IL_INJECTED`. Une donnée de hook absente entraîne aussi le rejet du clic. Les deux appuis d’un double-clic sont comptés séparément, sans ajouter les messages `DBLCLK`.
- Un seul total cumulé, sans compteur gauche/droit séparé.
- Widget egui de **168 × 96 points logiques** fermé et de **168 × 208 points** ouvert, avec coins arrondis et viewport native transparente.
- Visuel provisoire réduit sous le compteur, avec le nom du graphisme logique accessible par survol et séparateurs de milliers français.
- Déplacement du bloc entier en glissant la zone `iWD` ou la barre du panneau, hors transition animée.
- Roue dentée vectorielle dessinée dans egui, rose lorsque le panneau est actif et inclinée de **35°** à l’ouverture.
- Panneau d’options de **168 × 112 points**, attaché au-dessus de la fenêtre principale dans la même viewport native, sans fenêtre secondaire ni repli en dessous.
- Déploiement et fermeture du panneau en **180 ms**, avec conservation de l’ancrage de la fenêtre principale pendant les commandes natives de taille et de position.
- Bouton Reset rouge `#C8283C`, survol `#E8374E` et bord `#FF7E92`, avec confirmation intégrée conservée.
- Option `Toujours au-dessus` pour la session, appliquée à la viewport unique. La case est cochée au lancement, mais le défaut signalé par l’utilisateur reste explicitement non résolu.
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
- Graphismes définitifs non chargés : le widget affiche l’emplacement `GRAPHISME FUTUR` sous le compteur.
- Sous Linux, pas de branchement à chaud des souris : les périphériques sont énumérés au démarrage.
- Position initiale bottom-right, déplacement par `StartDrag`, redimensionnement par `InnerSize`, positionnement par `OuterPosition` et transparence native à valider sous X11, KDE Wayland et Windows. L’intégration du gestionnaire de fenêtres peut limiter ou décaler ces commandes.
- Le rendu arrondi, l’animation de 180 ms, la rotation de la roue et la fidélité pixel par pixel à la maquette ne sont pas validés interactivement. Le comportement près du bord supérieur et sur plusieurs écrans reste à tester.
- **Défaut non résolu :** l’option `Toujours au-dessus` utilise toujours `ViewportCommand::WindowLevel`, sans correction native dans cette branche. Les autres fenêtres peuvent encore passer au-dessus et rendre le compteur invisible ; son effet réel avec le focus, Wayland et les jeux plein écran doit être consigné.
- L’option `Toujours au-dessus` n’est pas persistée entre deux lancements dans cette implémentation.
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

Les protocoles détaillés sont dans `tests/ACCEPTATION-LINUX.md` et `tests/ACCEPTATION-WINDOWS.md`. Les contrôles locaux initiaux sont consignés dans `tests/VALIDATION-STATIQUE.md` et les résultats CI historiques dans `tests/VALIDATION-CI.md`. Les preuves propres à la feature sont dans `tests/VALIDATION-IHM-ATTACHED.md`, celles de cette release dans `tests/VALIDATION-RELEASE-0.1.0-test.3.md`.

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

Faire vérifier les checks de la PR `feature/attached-ihm`, corriger les éventuelles erreurs CI sur cette branche de fonctionnalité, puis l’intégrer dans `develop` avec un commit de fusion après revue. Ce n’est qu’ensuite qu’une nouvelle branche `release/*` pourra être créée depuis le nouveau `develop` pour préparer une candidate et ses artefacts. Aucun développement de fonctionnalité ne doit être commité sur `release/*`, et la PR de release existante ne doit pas être fusionnée sans validation interactive explicite.
