# Acceptation V1 des badges et correctifs, branche `release/V1`

**Systèmes :** Linux/Bazzite puis Windows, séparément.  
**Référence visuelle :** v0.3, avec les arbitrages V1 et les retours du 2026-12-26.  
**Statut :** protocole à exécuter sur la nouvelle tête. Aucune case n’est cochée par l’environnement de rédaction.  
**Règle :** les tests unitaires et la compilation ne valident ni les pixels, ni les halos, ni la capture réelle, ni les sons à l’oreille.

## A. Contrôles automatisés et paquet

- [ ] Les cinq jobs de la tête exacte sont verts : Linux stable avec le contrôle de format, Windows stable, Linux Rust 1.75, Windows Rust 1.75 et Fedora 45 release.
- [ ] `cargo fmt --all -- --check`, `cargo test --all-targets --locked`, `cargo clippy --all-targets --locked -- -D warnings` et `cargo build --release --locked` réussissent avec Rust stable et Rust 1.75.0 selon les jobs applicables.
- [ ] Les cinq enveloppes audio Base64 sont décodées et leurs cinq SHA-256 sont vérifiés. Quatre sons sont embarqués ; l’ancienne alarme reste seulement archivée. Le test `embedded_sounds_decode_to_nonempty_samples` vérifie aussi que chaque son embarqué produit des échantillons décodés, sans remplacer l’écoute interactive.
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
TEST_DIR="$(mktemp -d /tmp/iwd-v1-admin.XXXXXX)"
./iwd-clicker-counter \
  --window-backend x11 \
  --data-dir "$TEST_DIR" \
  --allow-total-edit
```

Retirer `--window-backend x11` pour tester le choix automatique, ou remplacer `x11` par `wayland` pour un essai Wayland séparé.

### Windows

```powershell
$TEST_DIR = Join-Path $env:TEMP ("iwd-v1-admin-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $TEST_DIR | Out-Null
.\iwd-clicker-counter.exe --data-dir $TEST_DIR --allow-total-edit
```

- [ ] Sans `--allow-total-edit`, le champ **Mode test** est absent et `--help` ne l’annonce pas sur un build non éligible.
- [ ] Sur `main` et `master`, l’option est absente de l’aide et refusée, même avec un `--data-dir`.
- [ ] Sur un build éligible, l’option sans `--data-dir`, ou avec le dossier réel, est refusée avant l’ouverture de l’IHM.
- [ ] Le champ **Mode test** apparaît dans le bas des Options sur le nouveau build `release/V1`.
- [ ] `--data-dir` isole les fichiers, pas les entrées du trousseau système. Aucun `counter.v1` ou `counter.v1.bak` réel n’a été copié ou ouvert en écriture.

## C. Procédure exacte pour tester chaque seuil

Dans la version préparée, **la capture reste active partout**. Les clics sur le champ, Appliquer, la roue, la croix, le clavier du Reset ou la fermeture comptent donc aussi. Pour éviter toute ambiguïté, utiliser **Entrée**, puis un seul clic dans la zone d’affichage basse :

1. Ouvrir les Options et cliquer dans le champ **Mode test**. Ces clics peuvent modifier le total courant, mais la saisie suivante le remplacera.
2. Saisir **N − 1**, où N est le seuil de la ligne à tester.
3. Appuyer sur **Entrée**, sans cliquer sur Appliquer, puis attendre le message de succès.
4. Sans fermer les Options et sans aucun autre clic, cliquer **exactement une fois** dans la zone d’affichage basse du compteur principal.
5. Vérifier que le total affiché est **N**, que le badge attendu apparaît avec son animation et que le son de sa rareté joue une fois. Avant ce clic, contrôler que le total est bien **N − 1** ; sinon, ne pas cocher la ligne et consigner l’écart de comptage.

| Rang | Total à saisir | Clic de validation | Badge et son attendus |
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

- [ ] Chaque ligne est exécutée sans clic parasite entre le message de succès et le clic de validation.
- [ ] Le badge précédent est visible avant le seuil et le nouveau reste affiché après, sans cycle ni retour au premier.
- [ ] Appliquer directement **N** affiche le badge et son animation, mais ne joue pas le son de franchissement : ce son est déclenché par le clic natif qui fait passer le total de **N − 1 à N**.
- [ ] Les sons sont `homm3-levelup.wav` pour Classique, `win-battle.mp3` pour Ultra Collector et `win-scenario.mp3` pour Ultime.
- [ ] Les noms de fichiers historiques des rangs 18 et 19 sont conservés, sans utiliser leurs anciens nombres comme seuils logiques.
- [ ] Après avoir noté le total effectivement affiché, fermer avec **Alt+F4** pour éviter un clic de souris, puis relancer avec le même `TEST_DIR` : le total et le badge persistent.
- [ ] Un nouveau dossier créé avec `mktemp -d` ou un nouveau GUID repart de zéro.
- [ ] À `u64::MAX`, le total reste lisible et un clic supplémentaire signale la limite sans le modifier.

## D. Correctifs IHM et comptage à tester

- [ ] Pendant la confirmation du Reset, le tiroir mécanique commence sous les **614 px** des Paramètres d’origine. `open here` reste entièrement visible et cliquable.
- [ ] La croix des Paramètres ferme le panneau pendant la confirmation.
- [ ] La roue dentée principale ferme aussi les Paramètres pendant la confirmation.
- [ ] `open here` annule toujours la confirmation et referme le couvercle.
- [ ] Les clics continuent dans le compteur, sur le logo, sur la roue, sur la croix, sur `open here`, sur Reset, sur chaque touche du clavier, sur BACKSPACE et sur CONFIRMER.
- [ ] Chaque appui physique gauche ou droit ajoute exactement **1**, sans double comptage ajouté par l’IHM. Le relâchement n’ajoute rien et un double-clic ajoute **2**.
- [ ] Les clics dans les Options admin suivent la règle arbitrée : dans cette candidate ils comptent aussi, y compris Appliquer et la fermeture.
- [ ] En Normal, avec et sans badge, presque toute la bande haute est prenable pour déplacer la fenêtre. Seules la roue et sa petite marge sont exclues.
- [ ] Une ligne discrète sépare cette bande de la zone basse. La zone basse ne lance aucun glissement et ne contient aucune commande de clic.
- [ ] Le Compact conserve sa zone de **250 × 80 px** et son comportement antérieur.
- [ ] Les dimensions à l’échelle 1 sont : Paramètres **360 × 614 px**, confirmation **360 × 854 px**, viewport Normal avec confirmation **488 × 1184 px**, viewport Compact avec confirmation **488 × 1062 px**.
- [ ] Les contrôles sont refaits à la mise à l’échelle DPI réellement configurée, sans recouvrement ni zone invisible.

## E. Nouvelle alarme du couvercle

- [ ] Le son entendu est bien le nouveau `reset-cover-alarm.mp3`, pas `softer-danger-alarm.mp3`.
- [ ] Son empreinte attendue est `71c1a1a023da949bfdd24c27450ba14409e5c72ea1dd9e8cd30560b846574621`.
- [ ] L’ouverture du couvercle lance **trois lectures séquentielles maximum**, sans chevauchement.
- [ ] Après la troisième lecture, l’alarme s’arrête même si le Reset n’est pas terminé.
- [ ] Refermer le couvercle interrompt immédiatement la lecture en cours et les boucles restantes.
- [ ] Fermer les Paramètres interrompt aussi l’alarme.
- [ ] Après un Reset réussi, la lecture en cours et les boucles restantes s’interrompent immédiatement.
- [ ] Le toggle **« Activer les sons de passage de palier »** ne coupe pas cette alarme et reste indépendant, valable pour la session.
- [ ] Le test est fait à l’oreille sur Linux et Windows. Le décodage MP3 et les tests unitaires ne suffisent pas à cocher ces cases.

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
