# Lot 1 : reprise locale depuis le commit vert

**État au 27 décembre 2026 : [`72918cb`](https://github.com/kiaraapipi/iwd-strike-counter/commit/72918cb6ff2c299a5a1849adfe7f4e0616586c51) poussé, avec Linux stable et Windows stable verts. Les jobs Rust 1.75 et Fedora release restent ignorés par les conditions actuelles du workflow.**  
**Incrément suivant : opérations génériques écrites localement dans `core/v2.rs`, non compilées et non poussées.**  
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

Ces contrôles ne constituent **ni une analyse syntaxique Rust complète, ni Rustfmt, ni une compilation, ni une exécution des tests**. Cargo, Rustc, Rustup et Rustfmt sont absents. Ils ont été effectués avant le premier push ; les résultats CI obtenus ensuite sont consignés en section 6.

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

L’idempotence de consommation, c’est-à-dire le refus de traiter deux fois la même notification, reste à spécifier selon la section 1.6 du CDC avant le câblage des consommateurs. La validation actuelle ne prétend donc pas dédupliquer les notifications.

## 5. Travail lot 1 toujours restant

- Faire compiler, formater et exécuter par la CI l’incrément générique local décrit en section 7.
- Spécifier l’identifiant et la consommation idempotente des notifications avant leur câblage. Le CDC laisse explicitement ce point à spécifier et ne l’inclut pas dans la sortie minimale du lot 1.

Le socle fonctionnel prévu pour le lot 1 est ainsi écrit localement, sous réserve de compilation et d’exécution. Le Reset persistant, le rollback, les clés, l’ordonnancement des écritures et le rechargement du taux restent au **lot 2**. Le repository, le protocole réseau et l’IHM restent aux lots suivants. Linux et Windows Rust 1.75 ainsi que Fedora release sont `skipped` par les conditions actuelles du workflow : ils ne constituent ni une validation ni un échec de cette version.

## 6. Suivi CI des commits `7f790b3` et `72918cb`

- Push groupé autorisé des trois fichiers dans [`7f790b32579659aca9cbbbd7f4031a06d8e39877`](https://github.com/kiaraapipi/iwd-strike-counter/commit/7f790b32579659aca9cbbbd7f4031a06d8e39877), sans merge. Les trois contenus distants ont été relus et correspondent exactement aux fichiers locaux envoyés.
- Run CI #139, `52104915473` : [Windows stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/52104915473/job/161114311961) est `success` à 11:59:09 UTC. Son étape `Run Windows tests and Clippy` exécute `cargo test --all-targets --locked` puis `cargo clippy --all-targets --locked -- -D warnings`. Le décompte exact des tests n’a pas été lisible sans connexion GitHub et n’est donc pas affirmé.
- [Linux stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/52104915473/job/161114311711) est en échec à 11:57:51 UTC sur `cargo fmt --all -- --check`. L’étape `Mark formatting step as failed` arrête le job avant les tests Linux.
- Le [rapport Rustfmt](https://github.com/kiaraapipi/iwd-strike-counter/pull/29#issuecomment-8119743869) contient trois hunks : deux `assert_eq!` dans `core/v2.rs` et la signature de `validate_origin` dans `inventory.rs`.
- Les trois remplacements exacts du rapport ont été appliqués, puis poussés après autorisation dans [`72918cb6ff2c299a5a1849adfe7f4e0616586c51`](https://github.com/kiaraapipi/iwd-strike-counter/commit/72918cb6ff2c299a5a1849adfe7f4e0616586c51), avec le présent suivi. Les contenus distants ont été relus et correspondent aux fichiers locaux envoyés.
- Run CI `52108584015` du commit `72918cb` : [Linux stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/52108584015/job/161126067753) est `success` à 12:29:42 UTC et [Windows stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/52108584015/job/161126068275) est `success` à 12:30:28 UTC. Linux et Windows Rust 1.75 ainsi que Fedora release sont `skipped`.
- La PR #29 reste ouverte et non fusionnée, avec `72918cb` pour tête au moment de cette lecture. Aucune nouvelle modification n’a été poussée après ce run.

## 7. Incrément local non poussé : opérations génériques du domaine

Seul `src/core/v2.rs` change pour le code. `inventory.rs` et `rate.rs` restent identiques à la version poussée `72918cb`.

- `DomainState::acquire_object` impose `ItemOrigin::Generic` et `InventorySection::Objects`, puis émet `ObjectAcquired`.
- `DomainState::set_object_quantity` émet `ObjectQuantityChanged` avec l’ancienne et la nouvelle quantité. Une quantité identique ne produit aucun événement et ne change ni la révision ni `dirty`.
- `DomainState::remove_object` émet `ObjectRemoved`. Les badges restent protégés par les erreurs d’inventaire existantes.
- Les trois opérations clonent la petite collection d’inventaire pour prévalider, vérifient le débordement de révision avant de committer, puis incrémentent la révision et marquent l’état `dirty`.
- **Choix local de sûreté à faire valider :** ces opérations génériques sont refusées pendant un Reset en cours avec `ResetInFlight`, comme l’ajustement admin. Les clics, eux, restent acceptés dans la nouvelle époque.
- Cinq tests sont ajoutés : événements et conservation des compteurs, erreurs atomiques et protection des badges, refus pendant Reset, débordement de révision et mutation pendant une sauvegarde.

`core/v2.rs` porte ainsi **20 tests écrits**, contre 15 dans `72918cb`. Avec les 7 tests d’inventaire et les 9 tests de taux, le total est de **36 tests écrits localement**, contre 31 dans la version poussée.

Contrôles réellement effectués sur ce nouvel incrément : revue du diff, équilibrage lexical des délimiteurs, unicité des 20 noms de tests du module et absence de ligne de plus de 100 colonnes. **Rustfmt, Cargo, la compilation et l’exécution des tests n’ont pas été disponibles localement.**

Cet incrément n’ajoute ni achat, ni monnaie, ni prix, ni pouvoir V3, ni repository, ni réseau, ni IHM. Il n’implémente pas non plus l’idempotence des consommateurs.
