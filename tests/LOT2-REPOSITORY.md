# Lot 2 : repository et persistance `state.v2`

**État consolidé au 27 décembre 2026 : correctif `f120778` relu sur GitHub, CI Linux et Windows stable verte. Cette version du suivi est incluse dans le commit groupé de finalisation des lots 0 à 2 autorisé par l’utilisateur.**  
Base lot 1 : [`9c6cffe773c673e7d7cd19df689ea546a90f3b86`](https://github.com/kiaraapipi/iwd-strike-counter/commit/9c6cffe773c673e7d7cd19df689ea546a90f3b86). Tête relue : [PR #29](https://github.com/kiaraapipi/iwd-strike-counter/pull/29), commit [`f1207780019417f1a627edc57e6341a5a2fc715a`](https://github.com/kiaraapipi/iwd-strike-counter/commit/f1207780019417f1a627edc57e6341a5a2fc715a), correctif du commit initial de lot 2 `b8410a4`.  
Référence : [CDC 0.37](https://docs.google.com/document/d/1s2Vgz57nxcakFPE5m3rK6riykgYalGvx/edit?usp=drivesdk&ouid=113241019198746957329&rtpof=true&sd=true), sections 9.2 et 9.3.

## 1. Périmètre et isolation

Fichiers modifiés ou ajoutés dans la copie locale séparée :

- `src/repository.rs` : nouveau repository chiffré et ses tests ;
- `src/core/v2.rs` : restauration stricte du snapshot et achèvement du Reset ;
- `src/rate.rs` : restauration, élagage et recalage de l’historique ;
- `src/inventory.rs` : refus des champs JSON inconnus et documentation ;
- `src/main.rs` : seule déclaration isolée `#[allow(dead_code)] mod repository;` ;
- `tests/LOT2-REPOSITORY.md` : présent suivi.

`storage.rs`, `saver.rs`, `message.rs`, `keystore.rs`, `Cargo.toml`, `Cargo.lock`, la production V1 et `net.rs` sont conservés inchangés. Aucun câblage à l’IHM, à la capture, au saver ou au LAN n’est ajouté. Le repository reste isolé jusqu’au lot 5.

Aucun `counter.v1` n’est lu, migré, archivé ou supprimé. Aucun achat, prix, monnaie, pouvoir V3 ou export de secours n’est ajouté.

## 2. Format persisté

Le fichier contient un en-tête de **66 octets**, intégralement utilisé comme AAD AES-256-GCM, puis le texte chiffré et sa balise de 16 octets.

| Champ | Offset | Taille |
|---|---:|---:|
| Magie `IWDCCv2\0` | 0 | 8 |
| Schéma, little-endian | 8 | 2 |
| Époque, little-endian | 10 | 16 |
| Génération, little-endian | 26 | 8 |
| Séquence, little-endian | 34 | 8 |
| Révision, little-endian | 42 | 8 |
| Nonce frais | 50 | 12 |
| Longueur du texte chiffré, little-endian | 62 | 4 |

- Chiffrement : AES-256-GCM, clé de 32 octets chargée depuis le trousseau pour l’époque, nonce frais à chaque encodage.
- Limite : **262 144 octets de ciphertext, balise comprise, hors en-tête**, soit **262 210 octets pour le fichier complet**.
- Alerte : premier octet entier au-dessus du seuil exact de 80 %, soit **209 716 octets de ciphertext**.
- Le dépassement est détecté après sérialisation et avant toute écriture. Le principal et le backup restent inchangés et le domaine peut continuer à compter en mémoire avec `dirty`.
- Le JSON refuse les champs inconnus, y compris dans les variantes typées des objets. Les métadonnées de l’en-tête et de la charge sont recoupées. Les versions inconnues, longueurs incohérentes, époques non canoniques et séquences nulles sont refusées.

## 3. Comportement du repository

### Chargement et récupération

- `load_or_create` charge et valide cryptographiquement puis fonctionnellement le principal.
- Le backup est également décodé et validé avec le domaine, pas seulement désérialisé.
- Un principal illisible est renommé sous `state.v2.corrupt-<identifiant>` avant restauration contrôlée du backup.
- Si ni le principal ni le backup ne sont utilisables, une erreur est renvoyée et les fichiers sont conservés.
- Après une quarantaine sans backup valide, ni un second chargement ni un appel direct à `save` ne peuvent créer silencieusement un état à zéro. Une intervention manuelle explicite reste nécessaire.
- Les tests utilisent uniquement des dossiers temporaires jetables avec suppression limitée à ces dossiers.

### Sauvegarde

- `StateRepository` expose `load_or_create`, `save`, `reset` et `discard_epoch`.
- L’écriture utilise un fichier temporaire en `create_new`, `write_all`, `sync_all`, une relecture authentifiée, puis `rename` et une synchronisation du dossier sur Unix.
- Le backup reçoit les octets du précédent principal authentifié avant l’écriture du nouveau principal.
- Même époque et génération obligatoires, sans régression de séquence ou de révision.
- Un retry strictement identique est idempotent et ne réécrit pas le fichier.
- Après un échec, une nouvelle séquence peut conserver la même révision uniquement si tout le contenu visible est identique. Une mutation sans incrément de révision est refusée.

### Reset et concurrence logique

- Le Reset impose une nouvelle époque, `generation + 1`, la séquence 1, une révision croissante et un contenu vide : compteurs, inventaire et historique du taux.
- Les clics pendant l’écriture restent dans la nouvelle époque et conservent `dirty`.
- Sur échec certain avant renommage sans clic, le domaine peut restaurer l’ancienne époque avec une sauvegarde conservative à refaire.
- Avec des clics, ou après une erreur de synchronisation post-renommage, le ticket reste ouvert pour retry. `RepositoryError::reset_may_be_persisted` signale ce dernier cas à l’intégration du lot 5.
- Un retry déjà persisté ne réécrit ni fichier ni clé. Il resynchronise le dossier avant de nettoyer l’ancien backup et l’ancienne clé.
- `discard_epoch` refuse de supprimer une clé si le principal vérifiable utilise déjà cette époque.

## 4. Restauration du taux

- Les paires compactes `[unix_seconds, delta]` sont restaurées dans leur ordre persisté.
- Une case dont l’âge Unix atteint exactement 3 600 secondes est élaguée.
- Une horloge Unix future est refusée plutôt que de prolonger silencieusement une case. **Ce choix conservateur doit être validé avec un vrai changement d’horloge système**, car un recul d’horloge peut sinon rendre le principal et le backup refusés.
- Les timestamps monotones reconstruits restent dans le passé ou le présent et conservent un ordre non décroissant. Les anciennes cases peuvent être reculées après une inversion Unix, sans fusion induite avec les nouveaux deltas.
- Un élagage incrémente la révision et laisse l’état `dirty` pour persister le nouvel historique.
- Si une restauration remplit les 3 600 cases sans case expirée, l’ajout d’un nouveau delta retire explicitement la plus ancienne case. Le buffer ne dépasse jamais sa capacité et n’écrase pas silencieusement une case occupée.

## 5. Tests Rust écrits et résultats CI

État statique des quatre modules fonctionnels touchés :

| Module | Tests écrits | Nouveau depuis la base lot 1 |
|---|---:|---:|
| `core/v2.rs` | 24 | 4 |
| `rate.rs` | 14 | 5 |
| `inventory.rs` | 7 | 0 |
| `repository.rs` | 14 | 14 |
| **Total** | **59** | **23** |

La base lot 1 comptait 36 tests dans les trois premiers modules. Le tableau conserve le décompte statique des modules, pas le total exécuté par la CI.

Sur le commit `b8410a4`, le job Windows stable a réellement exécuté **183 tests : 183 réussis, 0 échoué, 0 ignoré**. Ce total inclut toute la production V1 et les modules V2. Le job échoue ensuite sur le lint Clippy `manual_div_ceil`. Linux stable s’arrête au contrôle Rustfmt avant l’étape de tests : aucun décompte de tests Linux n’est donc affirmé. Les jobs Rust 1.75 et Fedora release sont ignorés pour cette PR `feature/*` vers `develop`. ([rapport Windows](https://github.com/kiaraapipi/iwd-strike-counter/pull/29#issuecomment-8121291571), [rapport Rustfmt](https://github.com/kiaraapipi/iwd-strike-counter/pull/29#issuecomment-8121273775), [run CI](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/52114514515))

Sur le correctif `f120778`, [Linux stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/52115194382/job/161147063461) et [Windows stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/52115194382/job/161147063900) sont tous deux en `success` dans le [run 52115194382](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/52115194382). Les étapes Rustfmt, tests et Clippy passent donc sur Linux, et les tests ainsi que Clippy sur Windows. Les jobs Rust 1.75 et Fedora release restent ignorés dans ce contexte de PR.

Les pages publiques confirment le succès mais demandent une connexion pour afficher les journaux, que le connecteur GitHub n’expose pas. Le décompte exact de tests de ce run n’est donc pas affirmé : les 183 tests du run `b8410a4` ne lui sont pas transposés automatiquement.

Les scénarios du repository couvrent : aller-retour et nonces différents, backup précédent, altération et quarantaine, mauvaise clé, troncature et version inconnue, absence de reset silencieux après quarantaine, seuils exacts, dépassement sans blocage du comptage, régression de séquence et retries, backup corrompu, préservation V1, Reset, échec avant écriture, clic pendant Reset et classification d’une erreur post-renommage.

## 6. Contrôles locaux réellement exécutés

- Comparaison du périmètre avec la copie lot 1 : seuls les cinq fichiers source annoncés diffèrent, auquel s’ajoute le présent suivi.
- Contrôle lexical Python des délimiteurs en ignorant commentaires et chaînes, unicité des noms de tests et absence de marqueurs de conflit ou de `todo!`/`unimplemented!`.
- Calcul Python des offsets, de la taille maximale du fichier et du seuil **209 716**.
- Simulation Python du cas limite des 3 600 cases restaurées : une case ancienne retirée, taille conservée à 3 600 et somme attendue de **6 478 207** dans le scénario de test.
- Revue statique des retries, des emprunts et types Rust, des constructions de `LoadOutcome`, de la récupération et des valeurs attendues.
- Relecture du commit distant `b8410a4` : exactement les six fichiers autorisés, contenus identiques aux versions locales avant correctif, et absence de `tests/LOT1-REPRISE.md`.
- Application locale des diffs du [rapport Rustfmt](https://github.com/kiaraapipi/iwd-strike-counter/pull/29#issuecomment-8121273775) et du correctif `manual_div_ceil` du [rapport Windows](https://github.com/kiaraapipi/iwd-strike-counter/pull/29#issuecomment-8121291571), limités à `src/core/v2.rs`, `src/main.rs`, `src/rate.rs` et `src/repository.rs`.
- Nouveau contrôle lexical après correctif : délimiteurs équilibrés, noms de tests uniques et aucun marqueur interdit dans les cinq fichiers source contrôlés.
- Relecture du commit distant `f120778` : exactement les quatre fichiers de code autorisés, contenus distants identiques aux versions locales, et `tests/LOT2-REPOSITORY.md` comme `tests/LOT1-REPRISE.md` inchangés par rapport à `b8410a4` et exclus du commit.

Ces contrôles locaux ne constituent **ni une analyse syntaxique Rust complète, ni Rustfmt, ni Clippy, ni une compilation, ni une exécution des tests Rust**. Cargo, Rustc, Rustfmt et Git sont absents de l’environnement local. Les seuls résultats Rust affirmés sont ceux des checks et rapports CI directement cités.

## 7. Limites et points à valider avant intégration

- [x] Faire passer Rustfmt, Clippy et les tests stable sur Linux et Windows sur le commit `f120778`.
- [ ] Relever les décomptes exacts de tests du run `52115194382` dans les journaux GitHub authentifiés.
- [ ] Exécuter Rust 1.75 lors d’une PR éligible, car ces jobs sont actuellement ignorés.
- [ ] Valider le choix de refus des timestamps Unix futurs avec recul réel de l’horloge, redémarrage et récupération.
- [ ] Injecter une panne après `rename` et vérifier que le lot 5 conserve le ticket de Reset au lieu d’effectuer un rollback aveugle.
- [ ] Sérialiser les appels `save`/`reset` dans le lot 5 : le repository ne fournit ni verrou inter-processus ni transaction sur plusieurs appels.
- [ ] Revoir la synchronisation du dossier Windows, actuellement sans effet comme dans le stockage V1, avant de revendiquer la durabilité du renommage sur Windows.
- [x] Relire et inclure les mises à jour de `tests/LOT1-REPRISE.md` et du présent suivi dans le commit groupé de finalisation autorisé par l’utilisateur.

Les commits `b8410a4` et `f120778` ont été poussés avec des autorisations séparées sur la PR #29, sans merge ni `[skip ci]` à leur création, et leurs CI ont été exécutées. Le correctif `f120778` ne contenait que les quatre fichiers de code autorisés. Le commit groupé de finalisation inclut la présente actualisation et `tests/LOT1-REPRISE.md`. La fusion dans `develop` fait l’objet de l’autorisation utilisateur courante, conditionnée aux checks du commit de finalisation. Aucun tag, release ou `workflow_dispatch` n’a été effectué.
