# Acceptation V1 des badges, branche `feature/badges`

**Systèmes :** Linux/Bazzite puis Windows, séparément.  
**Référence visuelle :** v0.3, avec les arbitrages V1 des badges.  
**Statut :** protocole à exécuter. Aucune case n’est cochée par l’environnement de rédaction.  
**Règle :** les tests unitaires et la compilation ne valident ni les pixels, ni les halos, ni les animations sur GPU.

## A. Contrôles automatisés et dimensions

- [ ] `cargo fmt --all -- --check` réussit sur la tête exacte testée.
- [ ] `cargo test --all-targets --locked` réussit, y compris les 19 seuils et le décodage des 38 PNG.
- [ ] `cargo clippy --all-targets --locked -- -D warnings` réussit.
- [ ] `cargo build --release --locked` réussit avec Rust stable et Rust 1.75.0.
- [ ] Le ZIP de développement contient `DEV-BUILD.txt`, `SHA256SUMS.txt`, les licences et `tests/ACCEPTATION-V1-BADGES.md`, et son fichier `.zip.sha256` est vérifié.
- [ ] Les zones utiles restent **250 × 80 px** en Compact, **360 × 202 px** en Normal et **360 × 560 px** pour les paramètres à l’échelle 1.
- [ ] Les viewports et les marges transparentes de **64 px** restent celles de la v0.3, sans clipping nouveau.
- [ ] Le chargement avec un PNG illisible ou de mauvaises dimensions affiche une erreur explicite avant le démarrage de la capture.

## B. Palier 00 et progression

Utiliser uniquement une sauvegarde jetable avec `--data-dir` et une méthode de préparation approuvée. Ne jamais modifier la sauvegarde réelle.

- [ ] Aux totaux **0 à 499**, aucun badge ni nom n’apparaît.
- [ ] En Compact sous 500 clics, la disposition v0.3 du total et de la roue est conservée, sans espace réservé au badge.
- [ ] En Normal sous 500 clics, la hauteur reste **202 px**, sans ancien visuel abstrait ni nom de badge.
- [ ] À chaque seuil, le nouveau badge remplace le précédent et reste affiché jusqu’au seuil suivant.
- [ ] Un clic après un seuil ne débloque pas un badge supplémentaire.
- [ ] Après un Reset, le total revient au palier 00 et aucun badge ne reste affiché.
- [ ] Fermer puis rouvrir avec un total déjà élevé affiche le badge correspondant, sans débloquer les paliers intermédiaires visuellement.

| Vérification à chaque ligne | Total avant | Total au seuil | Badge attendu |
|---|---:|---:|---|
| Rang 01 | 499 | 500 | Pince de désamorçage |
| Rang 02 | 999 | 1 000 | Mitaines |
| Rang 03 | 1 999 | 2 000 | Bottes tactiques |
| Rang 04 | 2 999 | 3 000 | Béret |
| Rang 05 | 3 999 | 4 000 | Gilet tactique |
| Rang 06 | 4 999 | 5 000 | Stabba PIG |
| Rang 07 | 9 999 | 10 000 | Gladius |
| Rang 08 | 14 999 | 15 000 | FAMAS |
| Rang 09 | 19 999 | 20 000 | Pendentif Counterspell |
| Rang 10 | 29 999 | 30 000 | Blason officiel |
| Rang 11 | 39 999 | 40 000 | Delicia |
| Rang 12 | 49 999 | 50 000 | Hyoe |
| Rang 13 | 99 999 | 100 000 | Marace |
| Rang 14 | 199 999 | 200 000 | Ordo |
| Rang 15 | 299 999 | 300 000 | Gerbi |
| Rang 16 | 399 999 | 400 000 | Milamber |
| Rang 17 | 499 999 | 500 000 | Zukkun |
| Rang 18 | 749 999 | 750 000 | Nyarace |
| Rang 19 | 999 999 | 1 000 000 | iWD Transcendance |

- [ ] Pour chaque ligne, le badge précédent est visible juste avant le seuil et le badge attendu apparaît exactement au seuil.
- [ ] Le nom **Milamber** est bien associé au fichier `iWD_16_0400000_Evilsmile.png`.
- [ ] Le total reste lisible après **1 000 000 clics** et ne déborde pas de sa zone.

## C. Compact

- [ ] Avec un badge, une seule ligne centrée verticalement contient **badge 64 × 64 | total | roue 38 px**.
- [ ] Les espacements restent dans la zone de **250 × 80 px**, sans agrandir la viewport utile.
- [ ] Le total reste centré dans l’espace disponible et sa taille de police s’adapte aux grands nombres.
- [ ] La roue reste cliquable et ouvre seule les paramètres.
- [ ] Les rangs Classiques sont intégrés sans halo ajouté.
- [ ] Les rangs **12 à 18** produisent une lumière blanche diffuse qui illumine discrètement l’IHM sans masquer le total ou la roue.
- [ ] Le rang **19** produit une lumière rose nettement plus forte, sans rendre le total illisible.
- [ ] Les transitions Compact/Normal ne clippent pas durablement le badge et ne bloquent pas le comptage.

## D. Normal

- [ ] Avec un badge, l’image mesure **128 × 128 px** une fois la transition terminée.
- [ ] Le badge est sous le compteur, dans la zone utile de **360 × 202 px**.
- [ ] À droite du badge figure uniquement son nom, sans rang, rareté, seuil ou texte additionnel.
- [ ] Les noms longs, notamment **Pendentif Counterspell** et **iWD Transcendance**, restent dans la fenêtre.
- [ ] La signature, le total, `CLICS` et la roue restent lisibles.
- [ ] Les halos Ultra Collector et Ultime sont comparés visuellement sur un GPU réel, en Compact et en Normal.
- [ ] Les messages d’erreur restent lisibles ou accessibles par survol et ne chevauchent pas durablement le badge.
- [ ] L’entrée animée de **360 ms** est observée à chaque nouveau palier, y compris avec la réduction système des animations activée.

## E. Sons et périmètre GitFlow

- [ ] Il est consigné qu’**aucun déclencheur sonore n’est implémenté sur cette branche** et qu’aucun essai auditif n’est déclaré réussi.
- [ ] `homm3-levelup.wav` et `softer-danger-alarm.mp3` ne sont pas ajoutés à `feature/badges`.
- [ ] La branche n’est pas fusionnée dans `develop` avant validation interactive et autorisation explicite.
- [ ] Après validation et fusion des badges, `feature/soundDesign` est rebasée sur le nouveau `develop` avant l’implémentation des sons.
