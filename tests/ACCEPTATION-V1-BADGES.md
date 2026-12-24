# Acceptation V1 des badges, branche `feature/badges`

**Systèmes :** Linux/Bazzite puis Windows, séparément.  
**Référence visuelle :** v0.3, avec les arbitrages V1 des badges.  
**Statut :** protocole à exécuter. Aucune case n’est cochée par l’environnement de rédaction.  
**Règle :** les tests unitaires et la compilation ne valident ni les pixels, ni les halos, ni les animations sur GPU.

## A. Contrôles automatisés et dimensions

- [ ] `cargo fmt --all -- --check` réussit sur la tête exacte testée.
- [ ] `cargo test --all-targets --locked` réussit, y compris les 19 seuils, la saisie stricte, `u64::MAX`, la persistance du total de test et le décodage des 38 PNG.
- [ ] `cargo clippy --all-targets --locked -- -D warnings` réussit.
- [ ] `cargo build --release --locked` réussit avec Rust stable et Rust 1.75.0.
- [ ] Sur un build `develop` ou `feature/*`, `--allow-total-edit` figure dans `--help` et est accepté avec un dossier jetable. Sur `main` et `release/*`, il est absent de `--help` et refusé même avec `--data-dir`, sur Linux comme sur Windows.
- [ ] Le ZIP de développement contient `DEV-BUILD.txt`, `SHA256SUMS.txt`, les licences et `tests/ACCEPTATION-V1-BADGES.md`, et son fichier `.zip.sha256` est vérifié.
- [ ] Les zones utiles restent **250 × 80 px** en Compact, **360 × 202 px** en Normal et **360 × 560 px** pour les paramètres à l’échelle 1.
- [ ] Les viewports et les marges transparentes de **64 px** restent celles de la v0.3, sans clipping nouveau.
- [ ] Le chargement avec un PNG illisible ou de mauvaises dimensions affiche une erreur explicite avant le démarrage de la capture.

## B. Palier 00 et progression

Utiliser uniquement un dossier neuf et jetable avec `--data-dir`, de préférence préparé par le mode test ci-dessous. Ne jamais modifier la sauvegarde réelle ni en copier les fichiers dans le dossier de test.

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
| Rang 18 | 999 999 | 1 000 000 | Nyarace |
| Rang 19 | 1 999 999 | 2 000 000 | iWD Transcendance |

- [ ] Pour chaque ligne, le badge précédent est visible juste avant le seuil et le badge attendu apparaît exactement au seuil.
- [ ] Le nom **Milamber** est bien associé au fichier `iWD_16_0400000_Evilsmile.png`.
- [ ] Le total reste lisible après **2 000 000 clics** et jusqu’à **18 446 744 073 709 551 615** en mode test, sans déborder de sa zone en Compact ou en Normal.
- [ ] Les noms de fichiers historiques `iWD_18_0750000_Nyarace.png` et `iWD_19_1000000_iWD_Transcendance.png` sont conservés, sans utiliser leurs anciens nombres comme seuils logiques.

## C. Compact

- [ ] Avec un badge, une seule ligne centrée verticalement contient **badge 64 × 64 | total | roue 38 px**.
- [ ] Les espacements restent dans la zone de **250 × 80 px**, sans agrandir la viewport utile.
- [ ] Le total reste centré dans l’espace disponible et sa taille de police s’adapte aux grands nombres.
- [ ] La roue reste cliquable et ouvre seule les paramètres.
- [ ] Les rangs Classiques sont intégrés sans halo ajouté.
- [ ] Les rangs **12 à 18** produisent une lumière blanche qui bouge légèrement et pulse sans masquer le total ou la roue.
- [ ] La luminosité progresse visiblement de **Hyoe**, la plus discrète, à **Nyarace**, la plus lumineuse des Ultra Collector.
- [ ] Le rang **19** produit une lumière rose très brillante, sans rendre le total illisible.
- [ ] Les transitions Compact/Normal ne clippent pas durablement le badge et ne bloquent pas le comptage hors mode test.

## D. Normal

- [ ] Avec un badge, l’image mesure **128 × 128 px** une fois la transition terminée et reste dans la zone utile de **360 × 202 px**.
- [ ] Le badge est à gauche ; le total est à droite et **centré verticalement sur la fenêtre**, avec `CLICS` juste en dessous.
- [ ] La police est nettement agrandie pour les totaux courts comme **500**, puis réduite progressivement pour les totaux longs, sans vide excessif entre le total et `CLICS` ni chevauchement.
- [ ] Le nom est plus petit et placé tout en bas à droite, sans rang, rareté, seuil ou texte additionnel.
- [ ] Les noms longs, notamment **Pendentif Counterspell** et **iWD Transcendance**, restent dans leur bande sans chevaucher le total, `CLICS` ou le badge.
- [ ] La signature, le total, `CLICS` et la roue restent lisibles.
- [ ] Les halos Ultra Collector et Ultime sont comparés visuellement sur un GPU réel, en Compact et en Normal, à plusieurs instants pour observer le mouvement et la pulsation.
- [ ] Les messages d’erreur restent lisibles ou accessibles par survol et ne chevauchent pas durablement le badge.
- [ ] L’entrée animée de **360 ms** est observée à chaque nouveau palier, y compris avec la réduction système des animations activée et lors d’un changement de total en mode test.

## E. Mode test de préparation des totaux

Depuis le dossier extrait, utiliser un dossier neuf avec la capture activée :

```bash
TEST_DIR="$(mktemp -d /tmp/iwd-badges-admin.XXXXXX)"
./iwd-clicker-counter \
  --window-backend x11 \
  --data-dir "$TEST_DIR" \
  --allow-total-edit
```

- [ ] Sans `--allow-total-edit`, le champ est absent et les clics pendant les Options sont toujours comptés. Avec l’option sans `--data-dir` explicite, ou avec le dossier par défaut, le lancement est refusé.
- [ ] Le binaire testé provient bien de `feature/badges` ou `develop`. Un binaire compilé depuis `main` ou `release/*` refuse le mode admin et ne l’annonce pas dans `--help` ; aucun contournement par `--data-dir` n’est possible.
- [ ] Le champ **Mode test** figure dans le bas libre des Options, sans déplacer les contrôles v0.3 ni changer les dimensions. Il est masqué pendant le couvercle et la confirmation du Reset, sans chevauchement.
- [ ] Les saisies vide, `-1`, `+1`, avec espaces, lettres, séparateurs ou chiffres non ASCII sont refusées sans transformation silencieuse ni changement du total. `0`, les zéros non significatifs et `u64::MAX` sont acceptés ; `18446744073709551616` est refusé.
- [ ] **Appliquer** et **Entrée** appliquent le total, l’affichent avec le badge du plus haut palier atteint et jouent son animation lors d’un changement de badge, sans animation des paliers intermédiaires.
- [ ] Pendant la sauvegarde, Reset, changement de mode, couvercle et fermeture sont verrouillés, y compris depuis la roue principale. Le succès ou l’erreur reste dans le panneau, avec survol pour un message long.
- [ ] En mode test, les clics pendant les Options ne sont pas comptés. Le clic de fermeture n’est pas compté non plus et la capture reprend après drainage des événements.
- [ ] Après avoir saisi **499** et fermé les Options, un seul clic physique produit exactement **500**, avec le rang 01 et son animation.
- [ ] Les transitions **999 999 → 1 000 000** et **1 999 999 → 2 000 000** affichent respectivement Nyarace puis iWD Transcendance, avec la bonne animation et le bon halo.
- [ ] Après application d’un total, fermeture puis relance avec le même `TEST_DIR`, le total et le badge persistent. Un nouveau dossier créé par `mktemp -d` repart de zéro.
- [ ] À `u64::MAX`, le total reste dans sa zone et un clic supplémentaire signale la limite sans le modifier.
- [ ] Hors mode test, la capture pendant les Options et la reprise après annulation ou Reset conservent leur comportement antérieur.
- [ ] La sauvegarde réelle n’a pas été ouverte en écriture et aucun `counter.v1` ou `counter.v1.bak` réel n’a été copié. Le fait que `--data-dir` n’isole pas les entrées du trousseau système est consigné.

## F. Sons et périmètre GitFlow

- [ ] Il est consigné qu’**aucun déclencheur sonore n’est implémenté sur cette branche** et qu’aucun essai auditif n’est déclaré réussi.
- [ ] `homm3-levelup.wav` et `softer-danger-alarm.mp3` ne sont pas ajoutés à `feature/badges`.
- [ ] La branche n’est pas fusionnée dans `develop` avant validation interactive et autorisation explicite.
- [ ] Après validation et fusion des badges, `feature/soundDesign` est rebasée sur le nouveau `develop` avant l’implémentation des sons.

## G. Toujours-au-dessus et BG3

- [ ] Le mode réel de BG3 est consigné : fenêtré, borderless ou plein écran exclusif, avec le backend Linux ou Windows utilisé.
- [ ] Le comportement du widget est observé séparément dans chacun de ces modes, sans déduire le résultat du seul interrupteur.
- [ ] Aucun succès n’est déclaré pour le plein écran exclusif sans preuve interactive. Une éventuelle règle KWin ou un overlay dédié fait l’objet d’un arbitrage et de tests séparés.
