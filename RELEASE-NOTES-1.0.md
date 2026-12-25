# Notes de version 1.0

## Base et statut

- Candidate `release/V1` préparée sur instruction explicite de l’utilisateur. Il s’agit d’une campagne de validation, pas d’une publication finale validée.
- La branche contient le sommet V1 de `develop` après la [PR #26](https://github.com/kiaraapipi/iwd-strike-counter/pull/26), le commit `193ac67f0ba9e64dea142dedbcbe5e28d7ca4b7b`, puis la candidate 1.0 et ses correctifs de release.
- `PACKAGE_VERSION` porte **1.0**. `Cargo.toml` et l’entrée de l’application dans `Cargo.lock` portent **1.0.0**.
- Le périmètre est uniquement V1 : `src/net.rs`, `mod net` et le code de classement LAN de la PR V2 #22 sont absents.
- Aucune fusion vers `main`, aucun tag et aucune publication ne sont créés automatiquement. Ils demanderont une validation interactive séparée.
- Les checks automatisés ne valident ni le GPU physique, ni le rendu visuel, ni la capture réelle, ni le positionnement, ni le toujours-au-dessus, ni la sortie audio, ni les ressources sur les machines cibles.

## Contenu V1 implémenté à tester

Ces éléments décrivent le code intégré. Ils ne sont pas déclarés validés sur machine avant les retours d’acceptation.

- **Badges :** les 19 badges V1, leurs seuils et leurs déclinaisons 64/128 px, avec collection remise à zéro par le Reset.
- **Reset :** le nouveau processus mécanique avec couvercle, confirmation et conservation des protections contre les remises à zéro accidentelles.
- **Sons de palier :** `homm3-levelup.wav` pour Classique, `win-battle.mp3` pour Ultra Collector et `win-scenario.mp3` pour Ultime, avec le toggle « Activer les sons de passage de palier » actif par défaut pour la session.
- **Alarme du Reset :** `softer-danger-alarm.mp3` à l’ouverture du couvercle, arrêt à la fermeture et lecture laissée jusqu’au bout après un Reset réussi.
- **Référence visuelle :** les acquis de la version 0.3 restent la référence, sous réserve des arbitrages V1 déjà consignés dans la roadmap et les protocoles d’acceptation.

## Préparation des ressources audio et reproductibilité

Le dépôt conserve les quatre fichiers sources en Base64 et un `Cargo.lock` commité. Chacun des quatre jobs Linux/Windows, stable/Rust 1.75, effectue avant le cache et les checks :

1. le décodage des fichiers `.b64` vers les noms inclus par `src/audio.rs` ;
2. la vérification des quatre SHA-256 attendus ;
3. `cargo metadata --locked`, qui vérifie que le lockfile commité satisfait les métadonnées sans le régénérer.

Le job Fedora 45 release effectue ces mêmes opérations dans son conteneur jetable avant ses checks. Les commandes de tests, Clippy et compilation utilisent également `--locked` : les jobs partagent ainsi la même résolution de dépendances au lieu de régénérer chacun leur lockfile. Cette préparation ne committe ni les binaires décodés ni de nouveau lockfile et ne supprime aucun `.b64`. Pour une compilation locale, il faut reproduire le décodage et la vérification des ressources, puis conserver l’option `--locked`.

## Vérifications automatisées demandées

- **Linux stable :** format Rust, shaders, scripts, tests, Clippy, build de release et packaging.
- **Windows stable :** syntaxe PowerShell, shaders, tests, Clippy, build de release et packaging.
- **Linux et Windows Rust 1.75 :** métadonnées MSRV, tests et builds de release.
- **Fedora 45 release :** format, shaders, scripts, tests et Clippy stable, vérifications Rust 1.75, build de release et packaging.

Les pushes `release/*` et les PR de release non draft déclenchent ces cinq jobs et publient les ZIP comme artefacts, sans autoriser leur fusion. Pendant la campagne, la PR #27 reste en draft pour éviter un double run et le push de la tête de release fournit le commit de test. Chaque nouvelle tête, y compris un commit de fusion avec `main`, doit obtenir son propre run vert avant acceptation.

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
