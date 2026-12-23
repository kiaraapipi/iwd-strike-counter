# Acceptation Linux du prototype iWD Clicker Counter

**Machine cible :** Bazzite, KDE Plasma Wayland, portable ASUS ROG/TUF.  
**Statut :** protocole à exécuter. Aucune case n’est cochée dans l’environnement de rédaction.

## A. Compilation et tests automatiques

- [ ] Le conteneur Fedora est créé et les dépendances sont installées.
- [ ] Le script applique `cargo fmt`, puis `cargo fmt --check` réussit.
- [ ] `cargo clippy --all-targets -- -D warnings` réussit.
- [ ] `cargo test` réussit pour tous les tests écrits.
- [ ] `cargo build --release` réussit.
- [ ] Le message complet de toute erreur est conservé pour correction.

Commandes :

```bash
cd /chemin/vers/clicker-counter
bash scripts/build-bazzite.sh
```

## B. Démarrage sans capture

- [ ] `--no-capture` ouvre un widget fermé de **210 × 120 pixels à l’échelle 1** (base de **168 × 96 points logiques**), puis une vue ouverte de **210 × 260 pixels** lorsque le backend permet le panneau attaché.
- [ ] Le panneau normal mesure **210 × 140 pixels à l’échelle 1** (base de **168 × 112 points logiques**) et toute l’interface, textes et commandes compris, est agrandie de **25 %**.
- [ ] Le backend réellement utilisé est consigné pour `--window-backend auto`, `x11` et `wayland`, sans déduire ce backend de la seule apparence.
- [ ] Le widget contient un total unique, le label `CLICS`, la marque iWD, Reset et la roue dentée.
- [ ] Les coins arrondis sont réellement transparents autour de la viewport, sans rectangle noir ou blanc résiduel.
- [ ] Le visuel provisoire réduit est placé sous le compteur.
- [ ] Aucun compteur gauche/droit, niveau, badge, jauge ou barre de progression n’apparaît.
- [ ] Les messages d’erreur restent lisibles ou accessibles par survol dans la hauteur réduite.
- [ ] Le premier lancement crée `counter.v1` sans total en clair.
- [ ] Une indisponibilité du trousseau produit une erreur explicite, jamais un fichier en clair.

```bash
./target/release/iwd-clicker-counter --no-capture
```

## C. Capture evdev réelle

- [ ] La règle udev est installée avec le script demandé.
- [ ] La souris est reconnectée et la session Plasma rouverte.
- [ ] Un appui gauche ajoute exactement 1.
- [ ] Un appui droit ajoute exactement 1 au même total.
- [ ] Le relâchement n’ajoute rien.
- [ ] Un maintien avec répétition matérielle n’ajoute pas de clics supplémentaires.
- [ ] Un double-clic gauche ajoute exactement 2, puis un double-clic droit ajoute exactement 2 au même total.
- [ ] Les mouvements, la molette, le bouton central et le clavier n’ajoutent rien.
- [ ] La limite acceptée est consignée : les clics injectés Linux peuvent être comptés, aucun filtrage fiable n’est déclaré avec `evdev`.
- [ ] Les clics sur le widget suivent la même règle, hors confirmation de Reset.
- [ ] Après dix ouvertures et fermetures des Options, sans Reset, les clics physiques suivants augmentent encore exactement le total.
- [ ] Des clics pendant le panneau ouvert et pendant sa transition sont enregistrés ; le total affiché rattrape l’état partagé sans action sur Reset.
- [ ] Fermer l’application arrête le comptage.

```bash
bash scripts/install-input-access.sh
./target/release/iwd-clicker-counter
```

## D. Persistance et récupération

- [ ] L’aide indique `--save-interval-secs` avec un défaut de 300 secondes (5 minutes).
- [ ] Après des clics, une sauvegarde périodique est observée sans fermer l’application.
- [ ] Pendant plus de 5 minutes sans clic ni échec de sauvegarde, `counter.v1` n’est pas réécrit.
- [ ] Fermer immédiatement après des clics déclenche la sauvegarde finale, sans attendre le réveil périodique.
- [ ] Fermer sans changement depuis la dernière sauvegarde ne réécrit pas `counter.v1`.
- [ ] Fermer puis rouvrir conserve le total.
- [ ] `counter.v1.bak` contient la précédente sauvegarde valide.
- [ ] Les tests automatiques de falsification échouent à l’authentification.
- [ ] Les tests automatiques restaurent la copie valide lorsqu’elle existe.
- [ ] Les tests automatiques bloquent le démarrage si aucune copie valide n’existe.
- [ ] Ne pas falsifier l’unique sauvegarde réelle pour un test manuel : utiliser les tests unitaires ou une copie jetable.

## E. Reset

- [ ] Reset ouvre une confirmation intégrée.
- [ ] Le bouton Reset est rouge `#C8283C`, avec bord `#FF7E92` et survol `#E8374E`, tout en conservant la forme de la maquette.
- [ ] Annuler conserve le total.
- [ ] Les clics sur Annuler et Confirmer ne sont pas comptés.
- [ ] Confirmer remet le total à zéro et revient au premier visuel logique.
- [ ] Le test automatique vérifie la nouvelle époque et la suppression de l’ancienne clé.
- [ ] Une ancienne sauvegarde ne peut plus être rechargée après suppression de sa clé.

## F. Backend, déplacement, options, position et focus

- [ ] Avec `DISPLAY` disponible, le mode `auto` et le mode explicite `x11` sont essayés ; le backend réel et la présence de XWayland sont consignés.
- [ ] Sans `DISPLAY` utilisable, le mode `auto` puis le mode explicite `wayland` sont essayés ; toute erreur de connexion est conservée au lieu d’être masquée.
- [ ] Une demande `x11` sans `DISPLAY`, une demande `wayland` sans variables Wayland et une valeur invalide produisent une erreur explicite avant l’ouverture de l’interface.
- [ ] Sous X11, le positionnement initial à **16 points logiques**, soit **20 pixels à l’échelle 1**, du bord droit et du bord inférieur est mesuré sans le présumer acquis.
- [ ] Sous Wayland natif, la position réelle est consignée sans supposer qu’un positionnement natif a été demandé ou obtenu.
- [ ] Sous X11, glisser `iWD` déplace la fenêtre fermée puis le bloc complet ouvert, lors de plusieurs essais successifs.
- [ ] Sous Wayland natif, le glissement est bien désactivé et le libellé `INTÉGRÉ` est visible ; aucune commande de déplacement n’est présentée comme garantie.
- [ ] Un clic sur la roue dentée la fait devenir rose et tourner de **35°**, sans ouvrir de fenêtre native secondaire.
- [ ] **Bug à rejouer :** les Options ne masquent ni le total, ni `CLICS`, ni Reset, ni la roue. La croix et la roue restent accessibles et ferment chacune le panneau.
- [ ] Sous X11, le panneau de **210 × 140 pixels à l’échelle 1** se déploie au-dessus en **180 ms**, avec la même largeur, aucun écart et le compteur maintenu à sa position.
- [ ] Sous Wayland natif, le repli intégré conserve le total, Reset, la roue et la fermeture dans la hauteur réelle ; les textes secondaires peuvent être clippés sans masquer ces commandes.
- [ ] La fermeture suit le mouvement inverse et la roue revient à **0°**. Plusieurs ouvertures et fermetures rapides ne font ni dériver ni bloquer le compteur.
- [ ] Le glissement est indisponible pendant la transition de 180 ms lorsqu’il est supporté, puis fonctionne depuis `iWD` et depuis la barre `Options` une fois le panneau ouvert.
- [ ] Près du bord supérieur et sur un second écran, la position réelle et le clipping sont consignés sans supposer de repli automatique.
- [ ] Les coins arrondis, les couleurs, les textes et l’absence de scintillement ou de retard visible sont comparés à la maquette agrandie.
- [ ] **Défaut à rejouer sous X11 :** avec `Toujours au-dessus` coché, cliquer dans une autre application et vérifier si elle passe devant. Décocher puis recocher et consigner séparément l’état visuel et l’effet réel. Ne cocher une correction que si le défaut ne se reproduit plus.
- [ ] Sous Wayland natif, l’interrupteur est inactif et mentionne la règle KWin `keepAbove` ou le backend X11. Si une règle KWin est configurée, son effet réel est testé séparément.
- [ ] Le comportement est consigné avec un jeu fenêtré, borderless et plein écran lorsque ces modes sont disponibles, sans garantie préalable.
- [ ] Le démarrage ne vole pas le focus : résultat observé et consigné.
- [ ] Les dimensions physiques fermée **210 × 120**, panneau **210 × 140** et ouverte **210 × 260** sont relevées à l’échelle 1, puis avec la mise à l’échelle Plasma réellement configurée.

## G. Ressources du processus

- [ ] Une session au repos est mesurée pendant au moins 5 minutes.
- [ ] Une session de comptage est mesurée pendant au moins 5 minutes.
- [ ] RSS maximal et CPU moyen sont consignés.
- [ ] Les cibles ≤ 40 Mo et ≤ 0,5 % sont comparées aux mesures, sans les déclarer atteintes avant résultat.

```bash
bash scripts/measure-process.sh ./target/release/iwd-clicker-counter
```

| Session | Durée | RSS maximal | CPU moyen | Observations |
|---|---:|---:|---:|---|
| Repos |  |  |  |  |
| Comptage |  |  |  |  |

## H. Jeu vidéo, jalon ultérieur

- [ ] Même scène reproductible, application fermée puis active.
- [ ] Modes fenêtré, borderless et plein écran lorsque supportés.
- [ ] FPS moyens et frame times consignés.
- [ ] Saccades, focus, latence des entrées, widget et sons examinés.
- [ ] Toute différence reproductible est corrigée ou explicitement acceptée.

**Tant que cette section n’est pas exécutée, aucune affirmation de performance ou d’absence de gêne en jeu n’est valide.**
