# Lot 6 - Recette Linux V2

**Statut : protocole préparé localement, non exécuté.** Aucune case n'est cochée. La compilation, les tests Rust, le GPU, la capture, l'audio et les mesures restent à établir sur la tête exacte qui sera testée.

## A. Build et démarrage

- [ ] Identifier le commit, la branche, la distribution, le noyau, le backend graphique, le GPU, le pilote, la résolution et le DPI.
- [ ] Exécuter `cargo +stable fmt --all -- --check`, `cargo +stable test --all-targets --locked` et `cargo +stable clippy --all-targets --locked -- -D warnings`, puis joindre les journaux.
- [ ] Exécuter les tests et le build release avec Rust 1.75.0 si cette toolchain reste dans la matrice CI.
- [ ] Vérifier que le diagnostic OpenGL/GLSL précède le chargement de `state.v2` et le démarrage du réseau.
- [ ] Vérifier qu'un contexte OpenGL insuffisant affiche une erreur et ne démarre ni capture, ni saver, ni réseau.
- [ ] Vérifier qu'un `counter.v1` sentinelle et son backup sont ignorés et préservés, sans lecture, migration, archive ou suppression par l'application.
- [ ] Provoquer une indisponibilité réseau sur une configuration jetable : le comptage local continue, la ligne locale reste seule et le message « Réseau indisponible : classement local » est visible.

## B. Capture et Reset vivant

- [ ] Installer l'accès evdev selon le protocole déjà validé, sans élargir les permissions au-delà de la recette.
- [ ] Compter exactement un clic par appui gauche ou droit physique ; ne compter ni relâchement, ni mouvement, ni molette, ni bouton central.
- [ ] Consigner la politique Linux pour les clics injectés : ils peuvent être comptés avec evdev, sans déclarer un filtrage non implémenté.
- [ ] Vérifier le comptage pendant les panneaux, leurs transitions de 180 ms, les changements Compact/Normal et le déplacement.
- [ ] Ouvrir le couvercle, écouter l'alarme, tester chaque touche du clavier et tous les arrêts de l'alarme.
- [ ] Tester une confirmation vide, incorrecte, avec zéros initiaux et avec la valeur vivante exacte.
- [ ] Vérifier l'ordre physique du clic CONFIRMER, de sa capture, de la lecture du total vivant, de la comparaison et de la transaction. Aucun clic IHM synthétique ne doit être ajouté.
- [ ] Faire arriver des clics pendant la persistance du Reset et vérifier qu'ils appartiennent à la nouvelle époque, sans perte ni double comptage.
- [ ] Après Reset, vérifier les deux compteurs à zéro, l'inventaire vide, le taux à zéro, le sac masqué, la nouvelle époque/génération et le rejet des anciens événements.

## C. Admin, badges, sons et inventaire

- [ ] Utiliser uniquement une capability admin compilée sur une branche éligible et un dossier `--data-dir` jetable.
- [ ] Tester des ajustements signés positifs et négatifs, y compris `0`, `u64::MAX` et les refus hors plage.
- [ ] Vérifier que seul le compteur virtuel change, que les deltas signés alimentent le taux et que `clics/h` reste au minimum à zéro.
- [ ] Après une diminution, vérifier la conservation des badges et du plus haut badge courant, puis l'absence de rejeu sonore lors d'une remontée.
- [ ] Vérifier les 19 seuils, PNG 64/128, halos, noms, raretés et descriptions, ainsi que le seul son du plus haut nouveau badge.
- [ ] Écouter à l'oreille les trois raretés et l'alarme ; consigner le périphérique audio et tout cas silencieux.
- [ ] Vérifier le sac conditionnel en Normal, son absence en Compact, la grille de quatre colonnes, l'ordre d'obtention, le scroll et l'overlay 128 px avec son propre scroll.
- [ ] Fermer les panneaux par bouton, fond et Échap ; vérifier la fermeture préalable de 180 ms lors d'un changement de panneau.

## D. Persistance et récupération

- [ ] Observer une sauvegarde groupée à 300 secondes et l'absence de réécriture lorsque l'état est propre.
- [ ] Fermer après des clics et vérifier la sauvegarde finale, puis rouvrir et comparer compteurs, inventaire et taux.
- [ ] Sur des copies jetables, tester nonce frais, altération, mauvaise clé, troncature, backup corrompu, quarantaine et régression de séquence.
- [ ] Atteindre l'alerte de 80 % puis la limite de 262 144 octets : le comptage continue, l'état non sauvegardé est signalé, la dernière sauvegarde et son backup sont préservés, sans export.
- [ ] Mesurer la latence de modification du pseudo, dont l'écriture et la relecture sont actuellement synchrones dans le thread IHM, et consigner tout blocage visible.

## E. IHM native et ressources

- [ ] Comparer Normal, Compact, Paramètres, Classement et Inventaire à la maquette à l'échelle 1 puis au DPI réel.
- [ ] Mesurer transparence, marges de 64 px, ombres, clipping, glissement, ancrage, toujours-au-dessus et absence de vol de focus sur X11/XWayland.
- [ ] Répéter les contrôles applicables sous Wayland natif sans leur transposer les garanties X11.
- [ ] Mesurer au repos, en comptage, panneaux ouverts et après Reset pendant au moins cinq minutes par scénario : RSS, CPU, écritures, bande passante et démarrage.
- [ ] Comparer les mesures aux objectifs RSS ≤ 40 Mo, CPU ≤ 0,5 % et démarrage ≤ 2 s sans les déclarer atteints d'avance.

```bash
bash scripts/measure-process.sh ./target/release/iwd-clicker-counter
```

| Scénario | Durée | RSS max | CPU moyen | Écritures | Bande passante | Démarrage | Écarts |
|---|---:|---:|---:|---:|---:|---:|---|
| Repos |  |  |  |  |  |  |  |
| Comptage |  |  |  |  |  |  |  |
| Panneaux ouverts |  |  |  |  |  |  |  |
| Après Reset |  |  |  |  |  |  |  |
