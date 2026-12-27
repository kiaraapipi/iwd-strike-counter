# Lot 1 - Domaine V2, compteurs, inventaire et taux

**Document historique figé à la première passe [`280fe50`](https://github.com/kiaraapipi/iwd-strike-counter/commit/280fe50caae6f5d4fdc519b56f4e1e3e71639a61).** Les mentions « local » et « non poussé » ci-dessous décrivent uniquement cette passe. Pour l’état consolidé du lot 1, voir [LOT1-REPRISE](LOT1-REPRISE.md) ; pour la tête stable `f120778` et le lot 2, voir [LOT2-REPOSITORY](LOT2-REPOSITORY.md).  
Référence fonctionnelle : [CDC 0.37](https://docs.google.com/document/d/1s2Vgz57nxcakFPE5m3rK6riykgYalGvx/edit?usp=drivesdk&ouid=113241019198746957329&rtpof=true&sd=true), sections 1.4 à 1.6 et 9.2 à 9.3.

## 1. Périmètre réellement modifié

Ajouts :

- `src/core/v2.rs` : machine d'état V2 sans I/O, deux compteurs, métadonnées d'époque, événements typés, tickets de sauvegarde et de Reset ;
- `src/inventory.rs` : définitions et instances typées, identifiants stables, ordre d'acquisition, quantité, origine, état et sections ;
- `src/rate.rs` : buffer circulaire de 3 600 cases, agrégation par seconde monotone, deltas signés et somme courante ;
- `tests/LOT1-DOMAIN.md` : présente note de périmètre et de preuve.

Déclarations seules :

- `src/core.rs` ajoute `pub mod v2;` ;
- `src/main.rs` déclare `mod inventory;` et `mod rate;`.

Hors présente note, la comparaison récursive avec la copie du lot 0 ne signale aucune autre différence. `app.rs`, `capture.rs`, `saver.rs`, `storage.rs`, `net.rs`, `Cargo.toml`, `Cargo.lock` et `tests/LOT0-CARACTERISATION.md` sont identiques octet pour octet. Le domaine V2 n'est câblé ni à la capture, ni au repository, ni au réseau, ni à l'IHM. La V1 de production n'est pas réécrite.

## 2. Règles implémentées dans cette passe

- Un clic valide prévalide les deux compteurs et la révision, puis applique ensemble compteurs, taux, inventaire et événements. Tout débordement est refusé avant mutation visible.
- L'ajustement admin est signé et ne modifie jamais le compteur réel. Les deltas positifs et négatifs alimentent le taux.
- Les badges sont acquis dans l'ordre des seuils du compteur virtuel. Leur `acquired_sequence` est strictement croissant.
- Une diminution admin ne révoque ni badge ni objet. Le badge courant reste le plus haut badge possédé. Une remontée ne rejoue pas les sons des badges déjà acquis.
- Plusieurs badges franchis dans une même opération produisent leurs événements d'acquisition dans l'ordre, mais un seul `BadgeSound`, pour le plus haut nouveau badge.
- Le taux conserve la somme signée et expose `max(0, somme)`, sans division ni arrondi. La conversion réseau stricte vers `u64` est prévue séparément.
- Les événements de même seconde monotone sont agrégés dans une case. Le temps Unix de la première écriture de la case est conservé pour la future persistance.
- Le buffer est alloué une fois à 3 600 cases. La lecture du taux est O(1), l'expiration est amortie O(1). Le snapshot et le Reset parcourent les cases et ne sont pas des opérations du callback de clic.
- Un clic pendant une sauvegarde conserve `dirty`. L'achèvement d'un ancien ticket ne peut pas effacer le drapeau d'une mutation plus récente.
- Le Reset logique efface les deux compteurs, tout l'inventaire et tout l'historique, change l'époque, incrémente génération et révision, et invalide les anciens tickets et événements.
- Les clics arrivent dans la nouvelle époque pendant le ticket de Reset. Les ajustements admin sont refusés pendant cette transaction.
- Un recul de l'horloge monotone est refusé sans mutation, y compris au début d'un Reset.

## 3. Tests Rust écrits et premier résultat CI

**27 tests sont écrits : 13 domaine, 5 inventaire et 9 taux. Sur le commit `280fe50`, Windows stable a compilé le projet et réussi 151/151 tests, dont les 27 nouveaux. Le job échoue ensuite sur quatre alertes Clippy. Les correctifs locaux correspondants ne sont pas encore poussés ni revérifiés par la CI.**

| Module | Tests | Couverture principale |
|---|---:|---|
| `core/v2.rs` | 13 | atomicité, débordements, admin signé, badges et sons, Reset global, confirmation vivante, clics pendant sauvegarde/Reset, concurrence, expiration, horloges et métadonnées |
| `inventory.rs` | 5 | ordre et aller-retour JSON, doublons atomiques, modification/retrait générique, protection des badges, snapshots invalides et Reset de l'inventaire |
| `rate.rs` | 9 | agrégation, bornes de 60 minutes, buffer circulaire, changements Unix, recul monotone, minimum à zéro, débordements, conversion réseau et Reset |

La concurrence est exercée par quatre threads de 250 clics. Ce test fait partie des tests réussis sous Windows stable au commit `280fe50`.

## 4. Contrôles locaux et suivi CI effectivement obtenus

- Comparaison récursive lot 0/lot 1 et revue des deux diffs de déclarations.
- Empreintes SHA-256 des fichiers protégés identiques entre les deux copies.
- Contrôle lexical simple des délimiteurs et unicité des 27 noms de tests.
- Modèle Python indépendant du buffer : **300 scénarios × 500 opérations, soit 150 000 opérations**, conformes à un modèle naïf de fenêtre glissante.
- Bornes dirigées 3 599/3 600/3 609/3 610 secondes et somme signée avec affichage `max(0, somme)` conformes au modèle.

### Suivi CI du commit `280fe50`

- Les six blobs distants ont été relus avec les empreintes Git attendues après le push.
- [Rapport Linux stable du 27 décembre à 09:38 UTC](https://github.com/kiaraapipi/iwd-strike-counter/pull/29#issuecomment-8117126823) : échec Rustfmt avant compilation. Tous les hunks du bot ont été appliqués localement, puis une application mécanique du rapport sur les fichiers distants a produit une copie strictement identique à la copie locale corrigée.
- [Rapport Windows stable du 27 décembre à 09:39 UTC](https://github.com/kiaraapipi/iwd-strike-counter/pull/29#issuecomment-8117146444) : compilation réussie, **151 tests réussis et aucun échec**, puis quatre erreurs Clippy. Les corrections locales suppriment les trois attributs internes dupliqués et remplacent la boucle de remplissage par `self.buckets.fill(Bucket::EMPTY)`.
- Linux et Windows Rust 1.75 ainsi que Fedora release sont `skipped` par les conditions du workflow pour cette PR `feature/*` vers `develop`. Aucun `workflow_dispatch` manuel n'a été lancé.
- La version locale avec les correctifs Rustfmt et Clippy n'a pas encore été poussée ni retestée par la CI.

Empreintes SHA-256 de la version locale relue avec correctifs :

- `src/core/v2.rs` : `a56149fa4668fe88c5bca995893a998e7b7a6d1953e07ac6eef21e3b7fef0323` ;
- `src/inventory.rs` : `c9e667e52c2f31da3748c98bc3061d101cf2c9294351f932e48cc5bcb8e6127e` ;
- `src/rate.rs` : `d823ffe8bbef2d93e8fba9711c698a724558a7aa311ff8afd196aec6ea8ed246`.

Les contrôles Python et lexicaux locaux ne constituent ni une analyse syntaxique Rust complète, ni une compilation, ni une exécution des tests Rust. Seuls les résultats CI explicitement cités ci-dessus ont été exécutés par GitHub Actions.

## 5. Choix locaux à faire arbitrer

Le CDC fixe les règles fonctionnelles, mais ne fixe pas explicitement tous les comportements de bord suivants :

1. **Admin hors limites :** un résultat inférieur à zéro ou supérieur à `u64::MAX` est refusé atomiquement avec `VirtualUnderflow` ou `VirtualOverflow`. Il n'est pas tronqué.
2. **Borne de la fenêtre :** la fenêtre retenue est `(now - 3600, now]`. Une case est conservée à 3 599 secondes et expire exactement à 3 600 secondes.
3. **Valeurs initiales :** `generation = 0`, `sequence = 0`, `revision = 0` et état initial `dirty`. La première sauvegarde réserve la séquence 1. Un Reset porte la séquence du nouveau snapshot à 1 dans la nouvelle époque.
4. **Époque :** le domaine reçoit un `u128` et ne génère pas lui-même l'aléatoire. La génération cryptographique et son association à la clé restent à câbler.
5. **Validation des événements :** `validate_event` exige la révision visible courante, pas seulement la même époque. La politique de file différée devra être revue lors de l'intégration pour éviter de supprimer des notifications encore utiles.

## 6. Limites et travail restant

- **Reset persistant :** le ticket actuel linéarise la transition logique. `complete_reset(..., false)` conserve la nouvelle époque et laisse l'état `dirty` ; il ne restaure pas l'ancienne époque. Ce comportement ne doit pas être câblé comme gestion finale d'un échec réel. L'atomicité logique plus persistante, le rollback, les clés et l'ordonnancement des écritures sont à traiter au lot 2.
- **Chargement du taux :** le snapshot compact conserve Unix et delta, conformément au CDC. La reconstruction monotone/Unix et l'élagage au chargement sont à implémenter au lot 2.
- **Inventaire générique :** les opérations de base et leur validation existent dans `inventory.rs`, mais elles ne sont pas encore exposées par `DomainState` et n'émettent pas encore leurs événements métier spécifiques. Cet apport reste à compléter pour couvrir entièrement le socle d'événements de la section 1.6.
- **Intégration :** aucun câblage de `capture.rs`, `saver.rs`, `storage.rs`, `net.rs` ou de l'IHM n'est réalisé. Les risques V1 documentés au lot 0 ne sont donc pas corrigés dans la production.
- **Preuve native :** Cargo, Rustc, Rustup et Rustfmt sont absents de l'environnement local. Windows stable a compilé et exécuté les tests au commit `280fe50`, mais Linux stable, Clippy après les correctifs locaux et Rust 1.75 restent à valider. La CI ne valide ni l'IHM interactive, ni le GPU, l'audio, la capture ou le LAN sur machines réelles.

Le commit `280fe50` a été poussé avec autorisation. Aucun lancement manuel de CI, merge, tag, release ou suppression n'a été effectué. Les correctifs Rustfmt et Clippy ainsi que cette mise à jour de note sont locaux et ne sont pas encore poussés.
