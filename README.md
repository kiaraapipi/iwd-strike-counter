# iWD Strike Counter : développement Linux et Windows

## Statut de `release/V1`, candidate 1.0 en test

Cette branche conserve les **19 badges** de `feature/badges` et ajoute leurs sons selon la rareté : **Classique** → `homm3-levelup.wav`, **Ultra Collector** → `win-battle.mp3` et **Ultime** → `win-scenario.mp3`. Les seuils restent ceux de `feature/badges`, notamment **Nyarace à 1 000 000 clics** et **iWD Transcendance à 2 000 000 clics**.

Un **mode test de préparation des totaux** permet de saisir directement un total dans Options pour essayer les badges, leur animation et leurs sons. Il est compilé pour `develop`, `feature/*` et `release/*`, puis activé par `--allow-total-edit` avec un `--data-dir` explicite vers un dossier neuf et jetable. Les binaires de `main`, `master` ou sans branche éligible refusent l’option et ne l’affichent pas dans `--help`. Pour une PR, la branche source fait foi. La capture native reste active partout et l’IHM n’ajoute plus de clic manuel, y compris dans Options et sur le clavier du Reset. Le comptage effectif dépend de la capture evdev ou du hook Windows et reste à valider interactivement.

Sous le sélecteur Compact/Normal, l’interrupteur **« Activer les sons de passage de palier »** est activé par défaut pour la session. Un clic natif ou une saisie admin qui franchit un palier joue le son de sa rareté ; si plusieurs paliers sont franchis entre deux rafraîchissements, seul le plus haut joue. Les deux anciennes alarmes et leurs boucles restent supprimées. `Alarme-3x-atelier.wav` est maintenant embarqué : le fichier, qui contient déjà trois alarmes, est lu **une seule fois**, sans boucle, à l’ouverture du couvercle par `open here`. Il s’arrête lors de toute fermeture effective du couvercle ou du flux Reset, notamment lorsque `open here` referme le couvercle, lorsque les Options sont fermées, ce qui referme tout le flux Reset, ou après un Reset réussi. Ouvrir la confirmation ou échouer le Reset ne demande pas l’arrêt de l’alarme ; la lecture en cours suit son cours sans boucle. Cette alarme est indépendante de l’interrupteur des sons de palier. Le code et les tests unitaires ne constituent pas une validation à l’oreille : les essais Linux et Windows et le feu vert explicite de l’utilisateur restent requis avant toute fusion.

Les ressources sont documentées dans [assets/visuals/README.md](assets/visuals/README.md) et [assets/sounds/README.md](assets/sounds/README.md), et le protocole des badges dans [tests/ACCEPTATION-V1-BADGES.md](tests/ACCEPTATION-V1-BADGES.md). Les sections qui mentionnent `release/0.3` ci-dessous décrivent la **base historique**, pas une release en cours de création sur cette branche.

## Référence historique de `release/0.3`

Le développement v0.3 a été intégré dans `develop` par la [PR #19](https://github.com/kiaraapipi/iwd-strike-counter/pull/19), puis la candidate `release/0.3` a été fusionnée dans `main` par la [PR #20](https://github.com/kiaraapipi/iwd-strike-counter/pull/20) après le feu vert explicite. La [PR #21](https://github.com/kiaraapipi/iwd-strike-counter/pull/21) a ensuite synchronisé `develop` depuis `main`, base de `feature/badges`. La présente candidate `release/V1` reprend ce socle et les arbitrages V1 décrits au début de ce document. Les sections ci-dessous conservent le contexte historique de la version 0.3.

Le choix de rendu est **Rust + OpenGL**, avec `eframe`, `egui`, `glow` et des callbacks de peinture. La cible est **OpenGL desktop 3.3 / GLSL 3.30 ou plus récent**, sur des PC de 2020 ou plus récents sous Linux et Windows. Ce n’est pas une promesse de compatibilité avec toutes les cartes graphiques : le contexte et les versions exposées dépendent du GPU, du pilote et du système. Le diagnostic de démarrage affiche les versions, le vendeur et le renderer, puis refuse explicitement un contexte insuffisant avant de démarrer la capture et la sauvegarde. Références : [registre Khronos OpenGL](https://registry.khronos.org/OpenGL/index_gl.php), [implémentations OpenGL documentées par Microsoft](https://learn.microsoft.com/en-us/windows/win32/opengl/generic-implementation-and-hardware-implementations), [pilotes et rendu Mesa](https://docs.mesa3d.org/).

L’environnement local de rédaction ne contient ni compilateur Rust, ni session graphique, ni périphériques d’entrée exposés. **La copie locale n’a donc pas été compilée ni exécutée.** Les checks GitHub de la PR attestent uniquement des contrôles automatisés de leur tête exacte. Ils ne valident ni les shaders sur un GPU physique, ni les pixels, ni la capture réelle, ni le positionnement, ni le toujours-au-dessus, ni les ressources.

La validation visuelle prioritaire doit avoir lieu sur **Bazzite avec X11/XWayland**. Wayland natif et Windows seront testés interactivement séparément. Une compilation Windows réussie ne permet pas de déclarer Windows validé.

## Versionnement, Rust 1.75 et GitFlow

Sur `release/0.3`, `Cargo.toml` et le `Cargo.lock` de l’application portent **0.3.0**, tandis que `PACKAGE_VERSION` porte **0.3**. Les notes et les artefacts utilisent **RELEASE-NOTES-0.3.md** et le nom court **0.3**. Ces changements de version sont limités à la branche de release.

La cible de compilation reste **Rust 1.75**. Le `Cargo.lock` de l’application est commité et les checks Linux/Windows utilisent `--locked`, avec des jobs dédiés à Rust **1.75.0** en plus des jobs stables. La compatibilité Rust 1.75 n’est déclarée que lorsque ces jobs sont verts sur la tête exacte de la PR de release ; leurs résultats sont consignés dans ses checks plutôt que recopiés ici, où ils deviendraient obsolètes à chaque commit.

La candidate sert au **second test utilisateur** des trois corrections. Les cinq checks verts de sa PR de release sont requis avant de proposer ses ZIP, puis les essais interactifs restent obligatoires. Aucune fusion vers `main`, aucun tag et aucune publication finale ne sont autorisés avant le feu vert explicite suivant ce test. Les essais Windows et les mesures restent obligatoires avant de déclarer la candidate validée.

La CI publie des ZIP de release uniquement pour une PR dont la branche source commence par `release/`. Pour une PR dont la branche source commence par `feature/`, le job Linux stable construit également, après ses checks, une archive de développement dans un conteneur **Fedora 45**, à partir du **commit exact de la branche** et non du commit temporaire de fusion. Le nom de l’artefact contient la branche et le commit. L’archive contient `DEV-BUILD.txt`, les protocoles d’acceptation applicables, ses sommes SHA-256 et les licences, et reste explicitement **non validée** : sa construction ne prouve ni la compatibilité du PC cible, ni la fidélité visuelle, ni la capture ou les ressources. Elle se télécharge depuis le run GitHub Actions, sans compilation locale. Sur toute PR, les jobs Linux et Windows stables exécutent aussi un test réel de création et de vérification de ZIP temporaires, avec leurs SHA-256, les licences Lato et `METADATA.pb`, afin de détecter les erreurs de packaging avant la release.

## Fonctionnalités écrites dans la branche

Les éléments suivants sont implémentés et couverts par des tests unitaires lorsque cela est possible. **Leur présence dans le code ne constitue pas une validation interactive.**

- Capture Linux `evdev` en lecture passive et capture Windows `WH_MOUSE_LL`, avec un total commun pour les boutons gauche et droit. Sous Linux, les nœuds déclarant `BTN_LEFT` ou `BTN_RIGHT` sont capturés même sans axes de déplacement sur le même nœud ; les ouvertures refusées et les captures actives sont journalisées pour distinguer défaut applicatif et permissions.
- Comptage dans les threads de capture, indépendant de la boucle graphique. Il continue pendant les Options, les changements de mode, le mode test et la confirmation du Reset. Les commandes de l’IHM n’incrémentent plus manuellement le total : la capture native reste l’unique source, ce qui évite les doubles comptages sur le clavier mécanique.
- Double-clic compté comme deux appuis. Les clics injectés Windows sont filtrés par les indicateurs du hook. Sous Linux, la limite `evdev` reste documentée : aucun filtrage fiable des clics injectés n’est déclaré.
- Nom visible **iWD Strike Counter** et signature **iWD!**, sans renommer les identifiants techniques, chemins, clés, binaires ou sauvegardes.
- Quatre fichiers **Lato 400/700/800/900** embarqués, chiffres tabulaires et replis **650→700, 750→800, 850→900, 950→900**. Roue et Power sont des créations vectorielles originales, sans reprise des assets **nucleo-sharp**. La roue conserve **38 px**, avec huit dents et une couronne épaisse sans rayons de gouvernail.
- Zones utiles : mode Normal **360 × 202 px**, mode Compact **250 × 80 px**, paramètres **360 × 614 px**, dans la même viewport native. Pendant la confirmation, le panneau s’étend à **360 × 752 px** et le tiroir de **240 px** commence à **y = 512 px**, soit **102 px plus haut**, sans recouvrir `open here`, la croix ou la roue.
- Marges transparentes de **64 px par côté** pour les ombres : viewports natives **488 × 330** en Normal fermé, **378 × 208** en Compact fermé, **488 × 944** en Normal ouvert et **488 × 822** en Compact ouvert. Avec confirmation du Reset, elles atteignent **488 × 1082** en Normal et **488 × 960** en Compact.
- En Normal, toute la bande haute disponible est prenable pour déplacer la fenêtre, sauf la roue et sa marge de 8 px. Une ligne discrète marque le seuil ; la zone d’affichage inférieure ne lance aucun glissement.
- En Compact sous 500 clics, total et roue de **38 px** conservent la disposition v0.3, sans libellé `CLICS`. Avec un badge, la ligne centrée verticalement devient **badge 64 px | total adaptatif | roue 38 px**. Le panneau centré déborde toujours de **55 px** de chaque côté dans la zone utile et le compteur visible reste ancré.
- Position initiale calculée pour conserver **16 px entre le compteur visible et les bords droit et inférieur de l’écran**. Les marges transparentes peuvent dépasser de l’écran.
- Ouverture des paramètres uniquement par la roue dentée, sélecteur **Compact / Normal**, interrupteur **« Activer les sons de passage de palier »** sous ce sélecteur, Reset dans les paramètres et aucun bouton `OPTIONS` additionnel.
- Transitions écrites de **180 ms** pour le panneau et le mode, **160 ms** pour les interrupteurs et **360 ms** pour l’entrée du badge. Toutes les animations sont jouées même si le système demande une réduction des animations, conformément à l’arbitrage utilisateur.
- **19 badges** sélectionnés selon le plus haut palier atteint, sans cycle ni retour au premier. En Normal, le PNG de **128 px** reste à gauche, le total est à droite et **centré verticalement sur la fenêtre**, avec `CLICS` juste en dessous. Sa police s’adapte à la longueur du total : plus grande pour les totaux courts, réduite pour les totaux longs. Le nom utilise une police plus petite dans une bande tout en bas à droite. Les rangs 12 à 18 ont un halo blanc animé, progressif de Hyoe à Nyarace ; le rang 19 a un double halo rose très lumineux. La table complète est dans [assets/visuals/README.md](assets/visuals/README.md).
- Mode test `--allow-total-edit`, compilé depuis `develop`, `feature/*` ou `release/*`, jamais depuis `main`, `master` ou une source non éligible : champ numérique strict dans le bas des Options, application par bouton ou Entrée, sauvegarde immédiate sérialisée avec les autres écritures, message de succès ou d’erreur dans le panneau et animation lors d’un changement de badge. Une transition directe vers un total supérieur joue une fois le son du plus haut palier franchi ; une diminution ou un total identique ne joue rien. Les contrôles de Reset, de mode et de fermeture sont verrouillés pendant l’écriture. Les totaux jusqu’à `u64::MAX` sont acceptés. La politique de branche est partagée par `build.rs` et `build_mode.rs` ; les sondes stable vérifient sa présence sur les sources éligibles et son absence sur `main`.
- Paliers logiques de **1 000** et **10 000 clics** conservés sans leur ajouter de son. Les **19 déblocages de badges** choisissent le son de leur rareté depuis les transitions du total partagé vivant, pour un clic natif comme pour une saisie admin. Si plusieurs paliers sont franchis entre deux rafraîchissements, seul le plus haut joue.
- Toujours-au-dessus **désactivé au lancement**, avec commutation pendant la session et resynchronisation du niveau natif à la configuration initiale. La première activation doit suffire, mais son effet réel reste à tester sous X11, XWayland, Wayland, Windows et en jeu. `WindowLevel::AlwaysOnTop` ne garantit pas le passage au-dessus d’un jeu en **plein écran exclusif** : le cas BG3 doit être distingué du mode borderless et n’est pas déclaré corrigé.
- Reset protégé par un couvercle en verre, deux charnières et le bouton **open here** de **104 × 32 px**. Le rendu candidat utilise une rotation 3D de **0 à 105°**, une perspective de **900**, une durée de **700 ms**, la courbe `cubic-bezier(.2,.8,.2,1)` et un flou de **3 px**.
- Ouverture du couvercle avec illumination rouge, gyrophare et lecture unique de `Alarme-3x-atelier.wav`, sans boucle. Le bouton Reset ouvre ensuite une confirmation dans la même fenêtre, avec flou candidat de **7 px** et comparaison au total vivant au moment où CONFIRMER est traité, sans demander l’arrêt de l’alarme.
- Pendant la confirmation, les clics continuent partout et sont comptés exactement une fois, y compris sur les touches et CONFIRMER. La croix, la roue et `open here` restent utilisables pour annuler ; ils ne se verrouillent que pendant l’écriture effective. Les événements de clic liés à une ancienne époque ne rejouent pas de son de badge après le Reset.
- Sauvegarde groupée toutes les **300 secondes** par défaut, uniquement si le compteur a changé, avec tentative de sauvegarde finale lors d’une fermeture normale.
- AES-256-GCM, clé dans le trousseau système, écriture atomique, copie `counter.v1.bak`, nouvelle époque et nouvelle clé lors du Reset.

## Fidélité visuelle et limites connues

La reproduction **n’est pas encore déclarée exacte**. Le couvercle et la confirmation sont prévus dans un panneau opaque : leurs callbacks copient le framebuffer applicatif après le contenu sous-jacent et avant le verre ou le formulaire. Une capture du bureau n’est donc pas a priori nécessaire pour cette maquette, mais l’invariant et le flou restent à comparer visuellement. Les marges transparentes de 64 px sont écrites pour éviter le clipping des ombres externes ; leur rendu et le comportement natif DWM/KWin restent à valider. Le flou à 17 échantillons et le tri par profondeur moyenne approchent le CSS sans équivalence pixel par pixel démontrée. Les badges, halos, dégradés et compositions alpha restent à comparer visuellement. Le formulaire utilise une hauteur calculée à partir des textes Lato, et non une hauteur fixe.

Le détail et les arbitrages requis sont consignés dans [docs/v0.3-rendering-spike.md](docs/v0.3-rendering-spike.md). Aucun écart ne doit être silencieusement présenté comme fidèle. Les vérifications visuelles et les mesures sur machine restent obligatoires.

Autres limites conservées :

- pas de branchement à chaud des souris sous Linux : les périphériques sont énumérés au démarrage ;
- sous Wayland natif, le glissement et le positionnement natif ne sont pas garantis, et le toujours-au-dessus peut dépendre d’une règle KWin `keepAbove` ;
- aucun overlay système spécifique à BG3 n’est implémenté : un plein écran exclusif peut rester au-dessus du widget malgré l’option, tandis qu’un mode borderless offre une piste de test différente ;
- la position initiale du compteur visible, le DPI, les écrans multiples, la transparence des marges, leur comportement de clic et le comportement près des bords restent à mesurer ;
- la validation auditive des trois sons de badges, de l’alarme du couvercle, du toggle et des transitions admin reste à effectuer sur Linux et Windows ; sans périphérique de sortie, le repli est silencieux ;
- les cibles **RSS ≤ 40 Mo** et **CPU ≤ 0,5 %** ne sont pas déclarées atteintes sans mesures sur les machines cibles ;
- un crash ou un arrêt forcé peut perdre jusqu’à l’intervalle de sauvegarde configuré, plus l’écriture en cours.

## 1. Préparer la compilation sur Bazzite

La compilation se fait dans un conteneur Fedora pour ne pas installer la chaîne de développement sur le système atomic. Adapter le chemin après extraction de l’archive.

```bash
distrobox create --name clicker-counter --image registry.fedoraproject.org/fedora-toolbox:45
distrobox enter clicker-counter

sudo dnf install -y \
  gcc python3 glslang pkgconf-pkg-config dbus-devel \
  libX11-devel libXcursor-devel libXrandr-devel libXi-devel libXinerama-devel \
  wayland-devel libxkbcommon-devel libxkbcommon-x11-devel libxcb-devel

# Installer Rust avec rustup (https://rustup.rs/), puis :
rustup toolchain install stable --profile minimal
rustup component add rustfmt clippy --toolchain stable
rustup toolchain install 1.75.0 --profile minimal --component rustfmt

cd /chemin/vers/clicker-counter
bash scripts/build-bazzite.sh
```

Le script utilise explicitement Rust **1.75.0** : il vérifie le format sans modifier les sources, exécute `cargo +1.75.0 test --all-targets --locked`, valide les quatre shaders avec `glslangValidator` lorsqu’il est disponible, puis lance `cargo +1.75.0 build --release --locked`. Clippy stable avec `-D warnings` reste exécuté séparément dans la CI et dans le protocole d’acceptation. **S’il échoue, conserver le message complet.**

Environnement : [Distrobox](https://distrobox.it/), [Fedora Toolbox](https://docs.fedoraproject.org/en-US/toolbox/), [Bazzite](https://www.bazzite.gg/). Pour les lancements et la règle udev, revenir dans un terminal de **l’hôte Bazzite** avec `exit`.

## 2. Premier lancement sans capture

Pour une compilation locale :

```bash
./target/release/iwd-clicker-counter --no-capture
```

L’artefact GitHub Actions contient le ZIP interne et son fichier `.zip.sha256`. Après avoir extrait l’artefact, remplacer `NOM_DU_PAQUET` par le nom indiqué dans le run, puis vérifier et extraire le ZIP interne :

```bash
sha256sum -c NOM_DU_PAQUET.zip.sha256
unzip NOM_DU_PAQUET.zip
cd NOM_DU_PAQUET
chmod +x iwd-clicker-counter
./iwd-clicker-counter --window-backend x11 --no-capture
```

Ce mode vérifie l’interface et le stockage sans accès aux périphériques. Les clics ne sont pas comptés dans ce mode. Au premier lancement, le trousseau peut demander une autorisation. S’il est indisponible, l’application doit afficher une erreur au lieu de créer une sauvegarde en clair.

Emplacement Linux par défaut, inchangé pour préserver les sauvegardes :

```text
$XDG_DATA_HOME/iwd/clicker-counter/counter.v1
```

ou, si `XDG_DATA_HOME` est absent :

```text
~/.local/share/iwd/clicker-counter/counter.v1
```

Sous Windows, l’emplacement technique prévu reste :

```text
%LOCALAPPDATA%\iWD\ClickerCounter\counter.v1
```

Options :

```text
--data-dir CHEMIN          utilise un autre dossier de sauvegarde
--save-interval-secs N     intervalle de 1 à 3600 secondes, défaut 300
--no-capture               désactive la capture native
--allow-total-edit         builds develop, feature/*, release/*, avec --data-dir jetable
--window-backend auto|x11|wayland
                           backend graphique sous Linux, défaut auto
-h, --help                 affiche l’aide
```

`--data-dir` isole les fichiers, pas les entrées du trousseau. Les clés restent nommées par époque dans le service technique `fr.iwd.clicker-counter`.

### Mode test des totaux et des badges

Cette option n’existe que dans les binaires compilés depuis `develop`, `feature/*` ou `release/*`. Sur `main` et toute source non éligible, elle est absente de l’aide et son utilisation est refusée, même avec un `--data-dir`. Pour une PR, c’est la branche source qui détermine la capabilité, pas sa cible. Les sondes Linux et Windows stable vérifient les deux comportements ; elles ne prouvent pas l’activation visuelle de l’IHM.

Depuis le dossier extrait d’un build éligible, y compris `release/V1`, créer un dossier neuf puis lancer avec la capture :

```bash
TEST_DIR="$(mktemp -d /tmp/iwd-badges-admin.XXXXXX)"
./iwd-clicker-counter \
  --window-backend x11 \
  --data-dir "$TEST_DIR" \
  --allow-total-edit
```

Dans **Options**, saisir le total dans le champ **Mode test** en bas du panneau, puis cliquer sur **Appliquer** ou appuyer sur **Entrée**. Le badge correspondant et son animation apparaissent directement lorsque le palier change. La capture reste active : le clic sur Appliquer, sur la croix, sur la roue ou ailleurs compte également. Pour vérifier un seuil sans ambiguïté, saisir **499**, appliquer avec **Entrée**, attendre le message de succès, puis effectuer **exactement un clic** dans la zone d’affichage basse pour atteindre **500**. Ne pas fermer les Options avant ce clic, car cette fermeture compterait aussi. Reproduire **999 999 → 1 000 000** pour Nyarace et **1 999 999 → 2 000 000** pour iWD Transcendance.

Conserver `TEST_DIR` et relancer la même commande avec cette même valeur pour vérifier la persistance après fermeture. Pour un nouveau scénario isolé, recréer un dossier avec `mktemp -d`.

**Sécurité :** ne jamais copier `counter.v1` ou `counter.v1.bak` depuis la sauvegarde réelle et ne jamais utiliser le dossier réel. L’option refuse le dossier par défaut, mais elle ne peut pas déterminer si un autre dossier est jetable. `--data-dir` isole les fichiers, pas le trousseau système : un nouveau dossier peut créer une nouvelle entrée de clé par époque. Le Reset ne doit être essayé que dans ce dossier de test.

Sans `--allow-total-edit`, le champ est absent et le comptage continue normalement. Avec `--no-capture`, la saisie reste utilisable mais aucun clic physique n’est compté.

Sous Linux, `auto` privilégie X11/XWayland si `DISPLAY` est disponible, sinon Wayland natif. Pour comparer les deux chemins :

```bash
./target/release/iwd-clicker-counter --window-backend x11
./target/release/iwd-clicker-counter --window-backend wayland
```

## 3. Autoriser la capture des pointeurs sous Linux

L’application ne demande pas à tourner en root. Elle classe les nœuds dynamiquement à partir des propriétés udev, avec repli sur les capacités exposées par sysfs : aucun nom matériel, port USB ou numéro `eventX` n’est écrit en dur. Le code prévoit les souris, Touchpads, pointingsticks, les périphériques multiples et leur réénumération à chaud ; la recette avec le matériel réel reste nécessaire.

Le ZIP contient son installateur. Il demande confirmation avant toute action `sudo`, installe la règle `72-iwd-clicker-counter.rules`, recharge udev et déclenche une réévaluation :

```bash
bash scripts/install-input-access.sh
```

Si l’ancienne règle `99-iwd-clicker-counter.rules` est présente, sa suppression demande un second accord explicite. Après l’installation, relancer `./target/release/iwd-clicker-counter` sans `--no-capture`, ouvrir **Paramètres > Diagnostic**, puis utiliser **Réessayer la détection**. Si un accès reste refusé, reconnecter le pointeur et fermer puis rouvrir la session Plasma.

Le Diagnostic distingue désormais **capture active**, **capture partielle** et **inactive**. Les nœuds explicitement non candidats ne sont plus ouverts et ne remplissent plus la liste d’erreurs. Un périphérique marqué à la fois comme pointeur et comme clavier demeure exclu par cette version simple, afin de ne pas exposer les frappes clavier.

Pour retirer l’autorisation, le désinstallateur liste les fichiers concernés et demande confirmation avant de les supprimer :

```bash
bash scripts/uninstall-input-access.sh
```

Références : [règles systemd `73-seat-late`](https://github.com/systemd/systemd/blob/main/rules.d/73-seat-late.rules.in), [classification des entrées](https://github.com/systemd/systemd/blob/main/rules.d/60-input-id.rules), [manuel udev](https://www.freedesktop.org/software/systemd/man/latest/udev.html), [événements d’entrée du noyau](https://www.kernel.org/doc/html/latest/input/event-codes.html).

## 4. Tests et mesures

Le protocole des badges est dans [tests/ACCEPTATION-V1-BADGES.md](tests/ACCEPTATION-V1-BADGES.md). Les protocoles transverses conservés de la v0.3 sont dans [tests/ACCEPTATION-LINUX.md](tests/ACCEPTATION-LINUX.md) et [tests/ACCEPTATION-WINDOWS.md](tests/ACCEPTATION-WINDOWS.md), à adapter aux nouveaux badges plutôt qu’à leur ancien cycle. Aucune case n’est cochée par l’environnement de rédaction.

Sous Linux, mesurer le processus pendant une session :

```bash
bash scripts/measure-process.sh ./target/release/iwd-clicker-counter
```

Le script produit du CSV avec RSS et CPU, puis les moyennes, les maxima et le nombre d’échantillons. Fermer l’application pour terminer la mesure. Le CPU brut utilise une base où **100 % correspond à un cœur**, sans normalisation par le nombre de cœurs. Ce périmètre convient à l’architecture Rust mono-processus, mais ne mesure ni FPS, ni frame times, ni latence. Il faut aussi consigner OS, compositeur, GPU, pilote, DPI et scénario testé. Sous Windows, `scripts/measure-process.ps1` mesure `WorkingSet64`, qui ne doit pas être assimilé silencieusement au RSS Linux.

## 5. Organisation

```text
src/core.rs               total, 19 paliers de badges, état partagé
src/badges.rs             38 PNG embarqués, décodage et textures 64/128 px
src/fonts.rs              quatre graisses Lato, replis et contrôles typographiques
src/capture.rs            cycle de vie commun et choix du backend
src/capture/linux.rs      énumération et lecture evdev passive
src/capture/windows.rs    hook WH_MOUSE_LL, thread et filtrage Windows
src/storage.rs            AES-GCM, format, atomicité, copie et récupération
src/keystore.rs           trousseau système et clés par époque
src/saver.rs              sauvegardes groupées, Reset et total de test sérialisés
src/app.rs                IHM Compact/Normal, Options, Reset et mode test
src/rendering.rs          diagnostic OpenGL, shaders, verre et rotation 3D
src/audio.rs              trois sons de badges, alarme du couvercle et toggle de session
src/main.rs               configuration, viewport et assemblage
build.rs                  détection de branche et constante de compilation du mode test
build_mode.rs             allowlist partagée develop, feature/* et release/*
```

## 6. Prochaine étape

Exécuter [tests/ACCEPTATION-V1-BADGES.md](tests/ACCEPTATION-V1-BADGES.md) sur la tête exacte de `release/V1`, en consignant séparément Linux et Windows. Vérifier notamment les 19 seuils et leur correspondance sonore, les transitions admin directes, le toggle de session, les trois raretés, la lecture unique et les arrêts de l’alarme du couvercle, le tiroir compacté sans recouvrement, la fermeture par croix/roue, le comptage continu, la bande de glissement Normal, le mode admin et sa persistance. Le blocage de capture Linux signalé fait l’objet d’un diagnostic evdev séparé, sans élargissement aveugle des droits. Toute fusion vers `main` ou resynchronisation de `develop` attend la validation interactive et une autorisation explicite séparée.

La candidate **1.0** existe sur demande explicite pour cette campagne de test. Sa publication finale, tout tag et toute fusion vers `main` restent soumis à un feu vert séparé après les essais.
