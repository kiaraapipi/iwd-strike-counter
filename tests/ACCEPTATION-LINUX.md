# Acceptation Linux de iWD Strike Counter v0.3 et candidate V1

**Candidate `release/V1` :** [ACCEPTATION-V1-BADGES.md](ACCEPTATION-V1-BADGES.md) prévaut pour les badges, le mode admin, le comptage continu, le Reset, l’alarme du couvercle et ses arrêts, les dimensions étendues et le déplacement Normal. Les anciens cycles de dix visuels conservés plus bas décrivent uniquement la base historique v0.3.

**Machine cible :** Bazzite, KDE Plasma, portable ASUS ROG/TUF ou PC de bureau disponible.  
**Backend prioritaire :** X11/XWayland. Wayland natif fait l’objet de contrôles séparés, sans reprendre les garanties de X11.  

Si le total ne bouge plus, lancer l’application depuis un terminal et relever la sortie suivante **sans modifier les permissions** :

```bash
for e in /dev/input/event*; do
  printf '\n%s: ' "$e"
  cat "/sys/class/input/$(basename "$e")/device/name"
  udevadm info -q property -n "$e" | grep -E '^(ID_INPUT_MOUSE|ID_INPUT_KEYBOARD|ID_VENDOR_ID|ID_MODEL_ID)='
  ls -l "$e"
done
```

Joindre aussi les lignes `capture`/`evdev` du terminal. Cette collecte ne confirme pas à elle seule la cause du blocage.
**Statut :** protocole à exécuter. Aucune case n’est cochée dans l’environnement de rédaction.  
**Règle :** une compilation ou un test unitaire ne coche pas un contrôle visuel, matériel ou interactif.

## A. Compilation, diagnostic graphique et contexte

- [ ] Le conteneur Fedora est créé et les dépendances sont installées.
- [ ] `cargo +stable fmt --all -- --check` réussit.
- [ ] `cargo +stable clippy --all-targets --locked -- -D warnings` réussit.
- [ ] `cargo +1.75.0 test --all-targets --locked` réussit.
- [ ] `cargo +1.75.0 build --release --locked` réussit.
- [ ] `python3 scripts/check_render_shaders.py` valide les quatre shaders en GLSL 3.30 avec `glslangValidator`.
- [ ] Le message complet de toute erreur est conservé pour correction.
- [ ] Le journal de démarrage indique les versions OpenGL et GLSL, le vendeur et le renderer.
- [ ] Le GPU réellement sélectionné, son pilote, le compositeur, le backend X11/XWayland/Wayland, la résolution et le facteur DPI sont consignés.
- [ ] Le contexte expose au minimum **OpenGL desktop 3.3 et GLSL 3.30**. Dans le cas contraire, l’application affiche une erreur explicite et ne démarre ni la capture ni le thread de sauvegarde.
- [ ] Le test de refus d’un contexte insuffisant est réalisé uniquement sur une machine ou une configuration de test appropriée, sans désactiver la sécurité ni dégrader le pilote de la machine principale.

```bash
cd /chemin/vers/clicker-counter
bash scripts/build-bazzite.sh
./target/release/iwd-clicker-counter --no-capture
```

## B. Dimensions, modes et fidélité à la maquette

- [ ] Le titre visible est **iWD Strike Counter** et la signature dans le widget est **iWD!**.
- [ ] Le mode Normal fermé mesure **360 × 202 px de zone utile** et **488 × 330 px de viewport native** à l’échelle 1.
- [ ] Le mode Compact fermé mesure **250 × 80 px de zone utile** et **378 × 208 px de viewport native** à l’échelle 1.
- [ ] Les paramètres mesurent **360 × 614 px de zone utile**, dans la même viewport native et au-dessus du compteur.
- [ ] Une marge transparente de **64 px par côté** entoure les zones utiles. L’ensemble Normal ouvert mesure **360 × 816 px utile / 488 × 944 px natif** et l’ensemble Compact ouvert **360 × 694 px utile / 488 × 822 px natif**.
- [ ] Pendant la confirmation du Reset, les Paramètres s’étendent à **360 × 752 px**. Les viewports atteignent **488 × 1082 px** en Normal et **488 × 960 px** en Compact.
- [ ] En Compact ouvert, le compteur conserve sa position et le panneau déborde de **55 px** de chaque côté dans la zone utile, hors marges transparentes.
- [ ] Les ombres externes ne sont pas clippées par la viewport et les marges restent transparentes, sans rectangle noir ou blanc résiduel.
- [ ] Seule la roue dentée ouvre les paramètres. Aucun bouton `OPTIONS` additionnel n’apparaît.
- [ ] Le sélecteur **Compact / Normal** fonctionne dans les paramètres et le Reset reste dans les paramètres.
- [ ] En Compact, le total et la roue de **38 px** sont alignés horizontalement et centrés verticalement, sans `CLICS` ni graphisme.
- [ ] En Normal avec badge, le total est à droite du badge et centré verticalement sur la fenêtre, avec `CLICS` juste en dessous ; sa police s’adapte aux totaux courts et longs, et le nom réduit reste tout en bas à droite sans débordement.
- [ ] Seuls les quatre fichiers **Lato 400/700/800/900** sont embarqués. Les replis **650→700, 750→800, 850→900, 950→900** et les chiffres tabulaires sont contrôlés visuellement.
- [ ] Les espacements, dégradés, coins arrondis, bordures et compositions alpha sont comparés à la maquette de référence.
- [ ] La roue et l’icône Power sont bien les créations vectorielles originales du projet, sans reprise des contours ou assets **nucleo-sharp**. La coche reste vectorielle car **✓ U+2713 est absent de Lato**.
- [ ] Les ombres internes, externes et `drop-shadow` sont comparées. Tout écart malgré les marges de 64 px est consigné et corrigé ou arbitré, sans être masqué par un recadrage.
- [ ] Les marges transparentes ne masquent pas le bureau et leur comportement de clic est consigné : aucune zone invisible ne doit intercepter les clics sans arbitrage explicite.
- [ ] Pour la candidate V1, les **19 badges**, leurs halos et leurs noms sont comparés selon `ACCEPTATION-V1-BADGES.md`. Les dix vignettes abstraites v0.3 ne sont plus la référence visuelle courante.
- [ ] Les messages d’erreur restent lisibles ou accessibles par survol sans introduire de cadre jaune de debug ou d’aide technique parasite.
- [ ] Les conversions physiques sont relevées à l’échelle 1 puis avec la mise à l’échelle Plasma réellement configurée.

**Les écarts documentés dans `docs/v0.3-rendering-spike.md` doivent être corrigés ou explicitement arbitrés avant de cocher la fidélité visuelle.**

## C. Capture evdev et continuité du comptage

La recette doit couvrir dynamiquement le Touchpad seul, une souris seule, plusieurs souris, le Bluetooth, le débranchement/rebranchement et le changement de port USB, sans adapter le code à un nom ou à un numéro `eventX`. Ces scénarios matériels restent à exécuter.

- [ ] L’installateur fourni installe la règle `72`, traite l’éventuelle ancienne règle `99` seulement après accord explicite, puis le Diagnostic est actualisé avec **Réessayer la détection**.
- [ ] Le Diagnostic distingue capture active, partielle et inactive. Il ne liste que les erreurs des pointeurs candidats, sans ouvrir les nœuds explicitement exclus.
- [ ] Un nœud qui expose `BTN_LEFT` ou `BTN_RIGHT` sans axes `REL_X`/`REL_Y` ou `ABS_X`/`ABS_Y` sur le même nœud est bien capturé.
- [ ] Un appui gauche ajoute exactement 1.
- [ ] Un appui droit ajoute exactement 1 au même total.
- [ ] Le relâchement n’ajoute rien.
- [ ] Un maintien avec répétition matérielle n’ajoute pas de clics supplémentaires.
- [ ] Un double-clic gauche ajoute exactement 2, puis un double-clic droit ajoute exactement 2.
- [ ] Les mouvements, la molette, le bouton central et le clavier n’ajoutent rien.
- [ ] La limite acceptée est consignée : les clics injectés Linux peuvent être comptés, aucun filtrage fiable n’est déclaré avec `evdev`.
- [ ] Les clics sur le widget suivent la même règle, y compris pendant la confirmation du Reset.
- [ ] Les clics pendant l’ouverture, la fermeture et l’affichage des Options sont enregistrés.
- [ ] Les clics pendant les transitions Compact/Normal sont enregistrés.
- [ ] Après dix ouvertures et fermetures des Options et dix changements de mode, sans Reset, les clics suivants augmentent encore exactement le total.
- [ ] Les clics sur `open here`, le couvercle, Reset, la croix, la roue, les touches du clavier, BACKSPACE et CONFIRMER sont comptés.
- [ ] La capture n’est suspendue ni par les Options admin ni par la confirmation. Chaque appui physique ajoute exactement **1**, sans incrémentation manuelle supplémentaire par l’IHM.
- [ ] Annuler ou fermer les Paramètres conserve le total et laisse la capture active. Après un Reset réussi, le comptage continue sur le nouveau total.
- [ ] Fermer l’application arrête le comptage.

```bash
bash scripts/install-input-access.sh
./target/release/iwd-clicker-counter
```

## D. Anciens graphismes et paliers v0.3, historique

**Ne pas appliquer cet ancien cycle de dix visuels à `release/V1`.** Pour la candidate courante, utiliser les 19 badges et les seuils de `ACCEPTATION-V1-BADGES.md`.

- [ ] Le premier visuel est Béret aux totaux de 0 à 1 999.
- [ ] Le visuel change à **2 000 clics**, puis tous les 2 000 clics.
- [ ] Les dix visuels apparaissent dans l’ordre validé et Delicia est suivi d’un retour à Béret à **20 000 clics**.
- [ ] Aucun graphisme n’apparaît en Compact, y compris pendant la transition de mode.
- [ ] L’animation d’entrée de **360 ms** est observée à chaque changement.
- [ ] Les événements logiques de **1 000** et **10 000 clics** sont conservés, avec priorité à 10 000.
- [ ] Il est consigné que `DisabledAudio` ne joue aucun son : aucun essai auditif n’est déclaré réussi.

Pour éviter des milliers de clics manuels, utiliser un jeu de données de test isolé avec `--data-dir` et une méthode de test approuvée. Ne jamais falsifier l’unique sauvegarde réelle.

## E. Reset protégé et confirmation

- [ ] Le couvercle fermé empêche l’accès au bouton Reset.
- [ ] Deux charnières apparentes sont positionnées au-dessus du couvercle et leurs vis sont visibles.
- [ ] Le bouton **open here** mesure **104 × 32 px**, reste relié au couvercle et commande son ouverture et sa fermeture. Pendant la confirmation, il reste entièrement visible au-dessus du tiroir, qui commence à **y = 512 px**.
- [ ] L’ouverture est une véritable rotation autour de l’axe des charnières, de **0 à 105°**, avec perspective **900**, épaisseur visible et durée **700 ms**.
- [ ] La courbe `cubic-bezier(.2,.8,.2,1)` et le flou candidat de **3 px** sont comparés visuellement à la maquette.
- [ ] Le couvercle et la confirmation restent dans le panneau opaque. Le flou est comparé à la maquette en vérifiant que le callback copie le framebuffer de l’application après le contenu sous-jacent et avant le verre ou le formulaire. Toute nécessité de capturer le bureau doit être démontrée par un écart, sans ajout aveugle de capture desktop.
- [ ] Le couvercle ouvert illumine le Reset en rouge et déclenche le gyrophare de **1,15 s**.
- [ ] Un clic sur Reset ouvre la confirmation dans la même fenêtre, avec le voile et le flou candidat de **7 px**.
- [ ] Le formulaire conserve une largeur maximale de **300 px** et sa hauteur est comparée à la hauteur automatique CSS de la maquette.
- [ ] Seuls les chiffres sont acceptés dans la saisie.
- [ ] Une valeur vide, incorrecte ou supérieure à `u64::MAX` ne réinitialise rien et affiche une erreur.
- [ ] La valeur courante exacte est requise. Les zéros initiaux sont acceptés seulement si la valeur numérique reste exacte.
- [ ] Annuler conserve le total et ferme le flux de Reset sans interrompre la capture.
- [ ] La croix et la roue ferment les Paramètres pendant la confirmation, hors écriture effective en cours.
- [ ] Confirmer remet le total à zéro, revient au premier badge et ferme les Options.
- [ ] `Alarme-3x-atelier.wav` joue une seule fois à l’ouverture, sans boucle, et s’arrête lors de toute fermeture effective du couvercle ou du flux Reset, notamment par `open here`, par les Options ou après un Reset réussi.
- [ ] Ouvrir la confirmation ou échouer le Reset ne demande pas l’arrêt de l’alarme ; les trois sons de badges restent indépendants de ce comportement.
- [ ] Le test automatique vérifie la nouvelle époque, la nouvelle clé et la suppression de l’ancienne clé.
- [ ] Une ancienne sauvegarde ne peut plus être rechargée après suppression de sa clé.

## F. Animations malgré la réduction système

- [ ] Le réglage système de réduction des animations est activé pour ce test, puis restauré ensuite.
- [ ] Le panneau poursuit sa transition de **180 ms**.
- [ ] Le changement Compact/Normal poursuit sa transition de **180 ms**.
- [ ] L’interrupteur poursuit sa transition de **160 ms**.
- [ ] Le graphisme poursuit son animation de **360 ms**.
- [ ] Le couvercle poursuit sa rotation de **700 ms**.
- [ ] Le gyrophare continue tant que le couvercle est ouvert hors confirmation.
- [ ] Tout arrêt d’animation constaté est consigné comme un écart avec l’arbitrage utilisateur.

## G. Persistance et récupération

- [ ] L’aide indique `--save-interval-secs` avec un défaut de 300 secondes.
- [ ] Après des clics, une sauvegarde périodique est observée sans fermer l’application.
- [ ] Pendant plus de 5 minutes sans clic ni échec de sauvegarde, `counter.v1` n’est pas réécrit.
- [ ] Fermer immédiatement après des clics déclenche la sauvegarde finale.
- [ ] Fermer sans changement depuis la dernière sauvegarde ne réécrit pas `counter.v1`.
- [ ] Fermer puis rouvrir conserve le total.
- [ ] `counter.v1.bak` contient la précédente sauvegarde valide.
- [ ] Les tests automatiques de falsification échouent à l’authentification.
- [ ] Les tests automatiques restaurent la copie valide lorsqu’elle existe.
- [ ] Les tests automatiques bloquent le démarrage si aucune copie valide n’existe.
- [ ] Une indisponibilité du trousseau produit une erreur explicite, jamais un fichier en clair.
- [ ] Ne pas falsifier l’unique sauvegarde réelle : utiliser les tests unitaires ou une copie jetable.

## H. Position, déplacement, Options et toujours-au-dessus

- [ ] Le backend réel est consigné pour `--window-backend auto`, `x11` et `wayland`, sans le déduire de la seule apparence.
- [ ] Une demande de backend impossible ou une valeur invalide produit une erreur explicite avant l’ouverture de l’interface.
- [ ] Sous X11/XWayland, la position initiale conserve **16 px à l’échelle 1 entre le compteur visible et les bords droit et inférieur**. Elle est mesurée sans la présumer acquise ; la viewport native et ses marges transparentes peuvent dépasser de l’écran.
- [ ] Sous Wayland natif, la position réelle est consignée sans supposer qu’un positionnement natif a été demandé ou obtenu.
- [ ] Sous X11/XWayland, glisser dans la bande haute Normal déplace la fenêtre fermée puis le bloc complet ouvert. Toute la largeur disponible est prenable, sauf la roue et sa petite marge.
- [ ] Une ligne discrète sépare cette bande de la zone basse. La zone basse ne lance aucun glissement.
- [ ] Le glissement depuis la barre Paramètres est testé lorsque le panneau est ouvert.
- [ ] Sous Wayland natif, le glissement est désactivé et aucune commande de déplacement n’est présentée comme garantie.
- [ ] Le panneau se déploie au-dessus sans écart et sans déplacer le compteur. La fermeture suit le mouvement inverse.
- [ ] Plusieurs ouvertures, fermetures et changements de mode rapides ne font ni dériver ni bloquer le compteur.
- [ ] Près du bord supérieur et sur un second écran, la position réelle, les marges hors écran et le clipping sont consignés.
- [ ] Les coins arrondis et la transparence sont contrôlés sans rectangle noir ou blanc résiduel.
- [ ] **Toujours-au-dessus est désactivé au lancement** : l’interrupteur et l’effet natif initial sont consignés séparément.
- [ ] **La première activation suffit**, sans cycle préalable désactivation/réactivation ; l’état visuel et l’effet natif réel sont consignés séparément.
- [ ] Après décochage puis recochage, l’état visuel et l’effet natif réel sont consignés séparément.
- [ ] Sous Wayland natif, l’effet de toute règle KWin `keepAbove` est testé séparément. Aucune réussite n’est déduite du seul interrupteur.
- [ ] Le comportement est consigné séparément avec un jeu fenêtré, borderless et plein écran exclusif lorsque ces modes sont disponibles. BG3 ne doit pas être déclarée compatible sur la seule activation de `AlwaysOnTop`.
- [ ] Le démarrage ne vole pas le focus : résultat observé et consigné.

## I. Ressources du processus

- [ ] Une session au repos sans animation est mesurée pendant au moins 5 minutes.
- [ ] Une session de comptage physique réel est mesurée pendant au moins 5 minutes.
- [ ] Les ouvertures/fermetures répétées, changements de mode, couvercle 3D et confirmation sont mesurés dans un scénario séparé.
- [ ] RSS maximal, CPU moyen, pics, durée et nombre d’échantillons sont consignés pour chaque scénario.
- [ ] Les cibles **RSS ≤ 40 Mo** et **CPU ≤ 0,5 %** sont comparées aux mesures, sans les déclarer atteintes avant résultat.
- [ ] La mesure est recommencée après redémarrage et après un Reset.
- [ ] Le périmètre mono-processus est documenté. PSS/cgroup peut compléter RSS pour analyser les pages partagées. Le CPU brut utilise une base où **100 % correspond à un cœur**, sans normalisation par le nombre de cœurs.

```bash
bash scripts/measure-process.sh ./target/release/iwd-clicker-counter
```

| Session | Durée | RSS maximal | CPU moyen | GPU/pilote/DPI | Observations |
|---|---:|---:|---:|---|---|
| Repos |  |  |  |  |  |
| Comptage |  |  |  |  |  |
| Animations |  |  |  |  |  |

## J. Jeu vidéo, jalon ultérieur

- [ ] Même scène reproductible, application fermée puis active.
- [ ] Modes fenêtré, borderless et plein écran lorsque supportés.
- [ ] FPS moyens et frame times consignés.
- [ ] Saccades, focus, latence des entrées, widget et sons examinés.
- [ ] Toute différence reproductible est corrigée ou explicitement acceptée.

**Tant que cette section n’est pas exécutée, aucune affirmation de performance ou d’absence de gêne en jeu n’est valide.**
