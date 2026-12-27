# Lot 1 : reprise locale depuis le commit vert

**État au 27 décembre 2026 : base de travail recréée depuis [`4b8973b`](https://github.com/kiaraapipi/iwd-strike-counter/commit/4b8973b9ae21e6e2e00800914c566a65de6e1573), puis deux correctifs locaux non poussés, non compilés et non exécutés.**  
Référence fonctionnelle : [CDC 0.37](https://docs.google.com/document/d/1s2Vgz57nxcakFPE5m3rK6riykgYalGvx/edit?usp=drivesdk&ouid=113241019198746957329&rtpof=true&sd=true), sections 1.4 à 1.6 et 9.2 à 9.4.

## 1. Base de reprise

- La [PR #29](https://github.com/kiaraapipi/iwd-strike-counter/pull/29) reste la référence distante, ouverte et non fusionnée.
- Avant le premier correctif, les **107 fichiers présents** dans la nouvelle copie étaient identiques octet pour octet au commit `4b8973b` : aucun écart de contenu et aucun fichier local supplémentaire.
- Trois fichiers distants restent absents de la copie locale : `.github/v1-badges-dev-result.md`, `assets/sounds/Alarme-3x-atelier.wav.b64` et `assets/sounds/win-scenario.mp3.b64`. Ce sont des fichiers non récupérés, **pas des suppressions voulues**.
- L’ancien complément générique est conservé dans une archive locale séparée. Il n’a pas été réappliqué à cette base.

## 2. Premier incrément local : origine des objets

Fichier modifié : `src/inventory.rs`.

- Ajout de `InventoryError::OriginMismatch`.
- Ajout de `validate_origin`, qui impose :
  - `Badge` avec `BadgeThreshold` ;
  - `Object` avec `Generic`.
- Appel de cette validation dans `Inventory::acquire` avant toute mutation.
- Appel dans `validate_instance_for_definition`, donc également pendant `Inventory::from_snapshot`.
- Ajout de deux tests :
  - `acquisition_rejects_an_origin_that_does_not_match_the_category` ;
  - `snapshot_loading_rejects_an_origin_that_does_not_match_the_category`.

Les tests couvrent les deux incohérences possibles, le refus lors du chargement et l’absence de mutation après une acquisition refusée. `inventory.rs` porte ainsi **7 tests écrits**, contre 5 sur le commit vert. Le total des trois modules est de **29 tests écrits localement**, contre 27 sur le distant.

## 3. Contrôles réellement effectués

- Revue des diffs ciblés par rapport aux blobs distants de `inventory.rs` et `core/v2.rs`.
- Trente et un noms de tests uniques dans les trois modules du lot 1.
- Dans les deux fichiers modifiés, délimiteurs `{}`, `()` et `[]` équilibrés par comptage lexical simple.
- Aucune ligne de plus de 100 colonnes dans les deux fichiers modifiés.
- Présence vérifiée des deux appels à `validate_origin` et de tous les appels à `validate_event`.

Ces contrôles ne constituent **ni une analyse syntaxique Rust complète, ni Rustfmt, ni une compilation, ni une exécution des tests**. Cargo, Rustc, Rustup et Rustfmt sont absents. Aucun push et aucun lancement CI n’ont été effectués pour ces incréments.

## 4. Second incrément local : notifications différées

Fichier modifié : `src/core/v2.rs`.

- `DomainState::validate_event` impose toujours le même schéma, la même époque et la même génération.
- Il accepte désormais une révision passée ou courante, et refuse une révision future avec `DomainError::StaleEvent`.
- Un événement d’une ancienne époque ou génération reste refusé après Reset.
- La validation reste en lecture seule : elle ne réapplique aucun ancien état et ne consomme pas la notification.
- Ajout de deux tests :
  - `delayed_events_remain_valid_until_an_epoch_change` ;
  - `future_events_are_rejected_without_mutation`.

`core/v2.rs` porte ainsi **15 tests écrits**, contre 13 sur le commit vert. Avec les 7 tests d’inventaire et les 9 tests de taux, le total est de **31 tests écrits localement**, contre 27 sur le distant.

L’idempotence de consommation, c’est-à-dire le refus de traiter deux fois la même notification, reste à implémenter par le destinataire avant le câblage des consommateurs.

## 5. Travail lot 1 toujours restant

- Exposer par `DomainState` les opérations génériques d’ajout, de modification et de retrait avec événements typés, validation centralisée et tests d’atomicité.
- Définir l’identifiant et la consommation idempotente des notifications avant leur câblage.
- Compiler, exécuter Rustfmt, les tests et Clippy sur stable et Rust 1.75 avant de déclarer les incréments validés.

Le Reset persistant, le rollback, les clés, l’ordonnancement des écritures et le rechargement du taux restent au **lot 2**. Le repository, le protocole réseau et l’IHM restent aux lots suivants.
