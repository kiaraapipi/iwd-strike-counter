# Acceptation V1 des badges et correctifs, branche `release/V1`

**Systèmes :** Linux/Bazzite puis Windows, séparément.  
**Référence visuelle :** v0.3, avec les arbitrages V1 et les retours du 2026-12-26.  
**Statut :** protocole à exécuter sur la nouvelle tête. Aucune case n’est cochée par l’environnement de rédaction.  
**Règle :** les tests unitaires et la compilation ne valident ni les pixels, ni les halos, ni la capture réelle, ni les sons à l’oreille.

## A. Contrôles automatisés et paquet

- [ ] Les cinq jobs de la tête exacte sont verts : Linux stable avec le contrôle de format, Windows stable, Linux Rust 1.75, Windows Rust 1.75 et Fedora 45 release.
- [ ] `cargo fmt --all -- --check`, `cargo test --all-targets --locked`, `cargo clippy --all-targets --locked -- -D warnings` et `cargo build --release --locked` réussissent avec Rust stable et Rust 1.75.0 selon les jobs applicables.
- [ ] Les quatre enveloppes audio Base64 sont décodées et leurs quatre SHA-256 sont vérifiés. Trois sons de badges et `Alarme-3x-atelier.wav` sont embarqués, tandis que les deux anciennes alarmes sont absentes. Le test `embedded_sounds_decode_to_nonempty_samples` vérifie aussi que chaque fichier embarqué produit des échantillons décodés, sans remplacer l’écoute interactive.
- [ ] Les sondes vérifient la présence du mode admin sur les branches éligibles et son absence sur `main` et `master`. Les tests unitaires vérifient aussi le refus de `master`, des branches invalides et du dossier de sauvegarde réel.
- [ ] Le ZIP et son fichier `.zip.sha256` sont vérifiés. Le ZIP contient les notes 1.0, ce protocole, le protocole de la plateforme, les licences et son propre `SHA256SUMS.txt`.
- [ ] La présence et le contenu des artefacts sont contrôlés dans la section **Artifacts** du run, pas déduits du seul job d’upload vert.

## B. Mode admin : capabilité et lancement

La capabilité est déterminée à la **compilation**, pas seulement à l’exécution :

| Branche source compilée | Mode admin compilé |
|---|---|
| `develop` | Oui |
| `feature/*` | Oui |
| `release/*`, dont `release/V1` | Oui |
| `main` ou `master` | Non |
| Autre branche ou source sans branche éligible | Non |

Pour une PR, la branche source fait foi. Un binaire construit avant l’élargissement aux branches `release/*` ne peut pas activer ce mode, même avec les bons arguments. Il faut utiliser le nouveau build.

### Linux/Bazzite

```bash
TEST_DIR="$(mktemp -d /tmp/iwd-badges-admin.XXXXXX)"
./iwd-clicker-counter \
  --window-backend x11 \
  --data-dir "$TEST_DIR" \
  --allow-total-edit
```

Retirer `--window-backend x11` pour tester le choix automatique, ou remplacer `x11` par `wayland` pour un essai Wayland séparé.

### Windows

```powershell
$TEST_DIR = Join-Path $env:TEMP ("iwd-badges-admin-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $TEST_DIR | Out-Null
.\iwd-clicker-counter.exe --data-dir $TEST_DIR --allow-total-edit
```

- [ ] Sans `--allow-total-edit`, le champ **Mode test** est absent et `--help` ne l’annonce pas sur un build non éligible.
- [ ] Sur `main` et `master`, l’option est absente de l’aide et refusée, même avec un `--data-dir`.
- [ ] Sur un build éligible, l’option sans `--data-dir`, ou avec le dossier réel, est refusée avant l’ouverture de l’IHM.
- [ ] Le champ **Mode test** apparaît dans le bas des Options sur le nouveau build `release/V1`.
- [ ] `--data-dir` isole les fichiers, pas les entrées du trousseau système. Aucun `counter.v1` ou `counter.v1.bak` réel n’a été copié ou ouvert en écriture.

## C. Procédure exacte pour tester chaque seuil

Deux passages complémentaires sont nécessaires : la saisie admin directe teste la chaîne audio sans dépendre de la capture, puis le clic natif teste la capture et le son au franchissement réel.

### Passage A : saisie admin directe

1. Ouvrir les Options et placer le focus dans le champ **Mode test**. Les clics peuvent modifier le total courant, mais la saisie suivante le remplacera.
2. Si le total courant est supérieur ou égal au seuil N de la ligne, saisir d’abord **0**, appuyer sur **Entrée** et attendre le message de succès. Conserver le focus dans le champ.
3. Saisir **N**, la valeur de la colonne **Clic de validation** du tableau, puis appuyer sur **Entrée**, sans cliquer sur Appliquer.
4. Vérifier que le total affiché est **N**, que le badge attendu apparaît avec son animation et que le son de sa rareté joue **une fois** lors de la transition, au plus tard avec le message de succès. Si plusieurs paliers ont été sautés depuis le total précédent, seul le son du plus haut palier franchi est attendu.

### Passage B : capture native et clic de validation

1. Ouvrir les Options et cliquer dans le champ **Mode test**. Ces clics peuvent modifier le total courant, mais la saisie suivante le remplacera.
2. Saisir **N − 1**, où N est le seuil de la ligne à tester.
3. Appuyer sur **Entrée**, sans cliquer sur Appliquer, puis attendre le message de succès.
4. Sans fermer les Options et sans aucun autre clic, cliquer **exactement une fois** dans la zone d’affichage basse du compteur principal.
5. Vérifier que le total affiché est **N**, que le badge attendu apparaît avec son animation et que le son de sa rareté joue une fois. Avant ce clic, contrôler que le total est bien **N − 1** ; sinon, ne pas cocher la ligne et consigner l’écart de comptage.

| Rang | Total à saisir pour le clic | Clic de validation / total admin direct N | Badge et son attendus |
|---|---:|---:|---|
| 01 | 499 | 500 | Pince de désamorçage, Classique |
| 02 | 999 | 1 000 | Mitaines, Classique |
| 03 | 1 999 | 2 000 | Bottes tactiques, Classique |
| 04 | 2 999 | 3 000 | Béret, Classique |
| 05 | 3 999 | 4 000 | Gilet tactique, Classique |
| 06 | 4 999 | 5 000 | Stabba PIG, Classique |
| 07 | 9 999 | 10 000 | Gladius, Classique |
| 08 | 14 999 | 15 000 | FAMAS, Classique |
| 09 | 19 999 | 20 000 | Pendentif Counterspell, Classique |
| 10 | 29 999 | 30 000 | Blason officiel, Classique |
| 11 | 39 999 | 40 000 | Delicia, Classique |
| 12 | 49 999 | 50 000 | Hyoe, Ultra Collector |
| 13 | 99 999 | 100 000 | Marace, Ultra Collector |
| 14 | 199 999 | 200 000 | Ordo, Ultra Collector |
| 15 | 299 999 | 300 000 | Gerbi, Ultra Collector |
| 16 | 399 999 | 400 000 | Milamber, Ultra Collector |
| 17 | 499 999 | 500 000 | Zukkun, Ultra Collector |
| 18 | 999 999 | 1 000 000 | Nyarace, Ultra Collector |
| 19 | 1 999 999 | 2 000 000 | iWD Transcendance, Ultime |

- [ ] Le passage A est exécuté pour chaque ligne et produit exactement un son admin direct, sans dépendre d’un clic natif.
- [ ] Le passage B est exécuté sans clic parasite entre le message de succès et le clic de validation. Si le total ne bouge pas, ne pas cocher la ligne : relever le diagnostic evdev Linux ou le journal du hook Windows avant de conclure à un problème audio.
- [ ] Une saisie admin qui saute plusieurs paliers ne joue que le son du plus haut ; une diminution ou un total identique ne joue aucun son.
- [ ] Après une diminution admin, le prochain clic natif qui franchit un palier peut à nouveau jouer son son.
- [ ] Le badge précédent est visible avant le seuil et le nouveau reste affiché après, sans cycle ni retour au premier.
- [ ] Les sons sont `homm3-levelup.wav` pour Classique, `win-battle.mp3` pour Ultra Collector et `win-scenario.mp3` pour Ultime.
- [ ] Les noms de fichiers historiques des rangs 18 et 19 sont conservés, sans utiliser leurs anciens nombres comme seuils logiques.
- [ ] Après avoir noté le total effectivement affiché, fermer avec **Alt+F4** pour éviter un clic de souris, puis relancer avec le même `TEST_DIR` : le total et le badge persistent.
- [ ] Un nouveau dossier créé avec `mktemp -d` ou un nouveau GUID repart de zéro.
- [ ] À `u64::MAX`, le total reste lisible et un clic supplémentaire signale la limite sans le modifier.

## D. Correctifs IHM et comptage à tester

- [ ] Pendant la confirmation du Reset, le tiroir mécanique commence à **y = 512 px**, soit **102 px plus haut**. Le grand vide est réduit et `open here` reste entièrement visible et cliquable.
- [ ] La croix des Paramètres ferme le panneau pendant la confirmation.
- [ ] La roue dentée principale ferme aussi les Paramètres pendant la confirmation.
- [ ] `open here` annule toujours la confirmation et referme le couvercle.
- [ ] Les clics continuent dans le compteur, sur le logo, sur la roue, sur la croix, sur `open here`, sur Reset, sur chaque touche du clavier, sur BACKSPACE et sur CONFIRMER.
- [ ] Chaque appui physique gauche ou droit ajoute exactement **1**, sans double comptage ajouté par l’IHM. Le relâchement n’ajoute rien et un double-clic ajoute **2**.
- [ ] Les clics dans les Options admin suivent la règle arbitrée : dans cette candidate ils comptent aussi, y compris Appliquer et la fermeture.
- [ ] En Normal, avec et sans badge, presque toute la bande haute est prenable pour déplacer la fenêtre. Seules la roue et sa petite marge sont exclues.
- [ ] Une ligne discrète sépare cette bande de la zone basse. La zone basse ne lance aucun glissement et ne contient aucune commande de clic.
- [ ] Le Compact conserve sa zone de **250 × 80 px** et son comportement antérieur.
- [ ] Les dimensions à l’échelle 1 sont : Paramètres **360 × 614 px**, confirmation **360 × 752 px**, viewport Normal avec confirmation **488 × 1082 px**, viewport Compact avec confirmation **488 × 960 px**.
- [ ] Les contrôles sont refaits à la mise à l’échelle DPI réellement configurée, sans recouvrement ni zone invisible.

## E. Alarme du couvercle intégrée

`Alarme-3x-atelier.wav` est le seul fichier d’alarme embarqué. Il contient déjà trois alarmes enchaînées et doit être écouté sur un périphérique réel, sous Linux puis sous Windows.

- [ ] À l’ouverture par `open here`, le fichier complet est programmé en **une seule lecture**, sans boucle ni redémarrage tant que le couvercle reste ouvert.
- [ ] Laisser le couvercle ouvert jusqu’à la fin du fichier ne provoque aucune répétition.
- [ ] `open here` pendant la lecture arrête l’alarme et referme le couvercle ; une réouverture suivante lance une nouvelle lecture unique.
- [ ] Ouvrir la confirmation Reset ne demande pas l’arrêt de l’alarme. Une valeur incorrecte ou un Reset échoué laisse le flux ouvert et ne demande pas non plus son arrêt.
- [ ] Fermer les Options par la croix ou la roue arrête l’alarme et referme tout le flux Reset, couvercle et confirmation compris.
- [ ] Un Reset réussi ferme automatiquement les Options et arrête l’alarme.
- [ ] Annuler ou changer de mode, lorsqu’ils referment le flux Reset, arrête aussi l’alarme.
- [ ] L’interrupteur des sons de palier ne déclenche ni n’arrête l’alarme ; les trois sons de badges restent audibles selon ce toggle.
- [ ] L’absence des deux anciens assets et de leurs boucles est confirmée dans le paquet et dans le dépôt de `release/V1`.
- [ ] Le comportement réel, y compris l’arrêt immédiat et la fin naturelle sans répétition, est consigné séparément pour Linux et Windows. Les tests unitaires ne cochent aucune de ces cases.

## F. Affichage des badges et Reset

- [ ] Aux totaux **0 à 499**, aucun badge ni nom n’apparaît.
- [ ] En Compact avec badge : **badge 64 px | total adaptatif | roue 38 px**, sans débordement.
- [ ] En Normal : badge **128 px** à gauche, total à droite centré verticalement, `CLICS` dessous et nom en bas à droite.
- [ ] Les rangs 12 à 18 ont leur halo blanc progressif ; le rang 19 a son double halo rose. Ils sont observés sur GPU réel.
- [ ] L’entrée animée de **360 ms** et le toggle sonore de session sont testés, y compris avec la réduction système des animations.
- [ ] Après un Reset réussi, le total et les badges repartent de zéro et une nouvelle époque de sauvegarde est créée.

## G. Périmètre Git

- [ ] Seule `release/V1` a été modifiée pour ces correctifs. `main`, `develop` et la PR V2 #22 n’ont pas été touchés.
- [ ] Aucune fusion, aucun tag et aucune publication ne sont considérés comme autorisés par ce protocole. Ils demanderont un feu vert explicite séparé après les essais.
