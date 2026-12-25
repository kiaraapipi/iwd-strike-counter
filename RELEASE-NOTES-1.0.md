# Notes de version 1.0

## Base et statut

- Candidate `release/V1` préparée sur instruction explicite de l’utilisateur. Il s’agit d’une campagne de validation, pas d’une publication finale validée.
- La branche part de `develop` après la [PR #26](https://github.com/kiaraapipi/iwd-strike-counter/pull/26), fusionnée sans CI dans le commit `193ac67f0ba9e64dea142dedbcbe5e28d7ca4b7b`.
- `PACKAGE_VERSION` porte **1.0**. `Cargo.toml` et l’entrée de l’application dans `Cargo.lock` portent **1.0.0**.
- Aucune fusion vers `main`, aucun tag et aucune publication ne sont créés automatiquement. Ils demanderont une validation interactive séparée.
- Les checks automatisés ne valident ni le GPU physique, ni le rendu visuel, ni la capture réelle, ni le positionnement, ni le toujours-au-dessus, ni la sortie audio, ni les ressources sur les machines cibles.

## Contenu V1 implémenté à tester

Ces éléments décrivent le code intégré. Ils ne sont pas déclarés validés sur machine avant les retours d’acceptation.

- **Badges :** les 19 badges V1, leurs seuils et leurs déclinaisons 64/128 px, avec collection remise à zéro par le Reset.
- **Reset :** le nouveau processus mécanique avec couvercle, confirmation et conservation des protections contre les remises à zéro accidentelles.
- **Sons de palier :** `homm3-levelup.wav` pour Classique, `win-battle.mp3` pour Ultra Collector et `win-scenario.mp3` pour Ultime, avec le toggle « Activer les sons de passage de palier » actif par défaut pour la session.
- **Alarme du Reset :** `softer-danger-alarm.mp3` à l’ouverture du couvercle, arrêt à la fermeture et lecture laissée jusqu’au bout après un Reset réussi.
- **Référence visuelle :** les acquis de la version 0.3 restent la référence, sous réserve des arbitrages V1 déjà consignés dans la roadmap et les protocoles d’acceptation.

## Préparation des ressources audio dans la CI

Le dépôt conserve les quatre fichiers sources en Base64. Chacun des quatre jobs Linux/Windows, stable/Rust 1.75, effectue avant le cache et les checks :

1. le décodage des fichiers `.b64` vers les noms inclus par `src/audio.rs` ;
2. la vérification des quatre SHA-256 attendus ;
3. `cargo metadata` sans `--locked`, afin de régénérer `Cargo.lock` dans le workspace CI avec `rodio` et ses dépendances avant les commandes `--locked`.

Le job Fedora 45 release effectue ces mêmes opérations dans son conteneur jetable avant ses checks. Cette préparation ne committe ni les binaires décodés ni le lock régénéré et ne supprime aucun `.b64`. Pour une compilation locale, il faut reproduire ces étapes dans une copie de travail. Le lock présent dans le commit porte la version 1.0.0 de l’application ; sa résolution complète des dépendances audio est précisément l’un des points que cette campagne CI doit vérifier. Chaque workspace résout encore son lock indépendamment : un run vert ne rend pas encore cette résolution reproductible entre jobs.

## Vérifications automatisées demandées

- Format Rust, tests et Clippy sous Linux et Windows stable.
- Builds de release Linux et Windows.
- Métadonnées, tests et builds avec Rust 1.75 sous Linux et Windows.
- Tests, Clippy, vérifications Rust 1.75, build de release et packaging sous Fedora 45.
- Vérification des shaders, des scripts et du packaging de test.

Les pushes `release/*` et les PR de release déclenchent ces cinq jobs et publient les ZIP comme artefacts, sans autoriser leur fusion. Pour la campagne courante, le push de `release/V1` est utilisé car la PR #27 présente un conflit de fusion avec `main`. La PR reste en draft pendant les tests et `main` n’est pas fusionné dans la release pour contourner ce blocage.

Artefacts Actions attendus :

- `iwd-strike-counter-1.0-linux-x86_64-files` ;
- `iwd-strike-counter-1.0-windows-x86_64-files` ;
- `iwd-strike-counter-1.0-linux-fedora45-x86_64-files`.

Leur présence et leur contenu devront être contrôlés dans la section **Artifacts** du run. Un job d’upload vert ne remplace pas ce contrôle.

## Acceptation interactive restant à faire

- [ ] Contrôler les 19 paliers, les raretés, les badges et leur remise à zéro.
- [ ] Contrôler le couvercle, la confirmation du Reset et les intersections avec les sons.
- [ ] Écouter chaque son sur un périphérique réel et vérifier le toggle de session indépendant de l’alarme.
- [ ] Exécuter séparément les protocoles `tests/ACCEPTATION-LINUX.md`, `tests/ACCEPTATION-WINDOWS.md` et `tests/ACCEPTATION-V1-BADGES.md`.
- [ ] Mesurer RSS/CPU et observer le rendu sur les machines cibles, sans présumer que les cibles sont atteintes.

Aucune case n’est cochée à l’avance. `main` reste inchangé pendant cette campagne.
