# Acceptation Linux du prototype iWD Clicker Counter

**Machine cible :** Bazzite, KDE Plasma Wayland, portable ASUS ROG/TUF.  
**Statut :** protocole à exécuter. Aucune case n’est cochée dans l’environnement de rédaction.

## A. Compilation et tests automatiques

- [ ] Le conteneur Fedora est créé et les dépendances sont installées.
- [ ] Le script applique `cargo fmt`, puis `cargo fmt --check` réussit.
- [ ] `cargo clippy --all-targets -- -D warnings` réussit.
- [ ] `cargo test` réussit pour les 21 tests écrits.
- [ ] `cargo build --release` réussit.
- [ ] Le message complet de toute erreur est conservé pour correction.

Commandes :

```bash
cd /chemin/vers/clicker-counter
bash scripts/build-bazzite.sh
```

## B. Démarrage sans capture

- [ ] `--no-capture` ouvre un widget de 252 × 144 px.
- [ ] Le widget contient un total unique, le label `CLICS`, la marque iWD et Reset.
- [ ] Aucun compteur gauche/droit, niveau, badge, jauge ou barre de progression n’apparaît.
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
- [ ] Annuler conserve le total.
- [ ] Les clics sur Annuler et Confirmer ne sont pas comptés.
- [ ] Confirmer remet le total à zéro et revient au premier visuel logique.
- [ ] Le test automatique vérifie la nouvelle époque et la suppression de l’ancienne clé.
- [ ] Une ancienne sauvegarde ne peut plus être rechargée après suppression de sa clé.

## F. Position et focus

- [ ] Sous X11, le widget est positionné à 16 px du bord droit et du bord inférieur.
- [ ] Sous KDE Wayland, le comportement réel est consigné sans supposer que la position est supportée.
- [ ] Le toujours-au-dessus est vérifié dans chaque session supportée.
- [ ] Le démarrage ne vole pas le focus : résultat observé et consigné.
- [ ] Le comportement en borderless et plein écran est consigné.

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
