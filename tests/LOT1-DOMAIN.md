# Lot 1 - Domaine V2, compteurs, inventaire et taux

**État au 27 décembre 2026 : première passe locale isolée, non compilée et non poussée.**  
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

## 3. Tests Rust écrits

**27 tests sont écrits : 13 domaine, 5 inventaire et 9 taux. Ils ne sont ni compilés, ni exécutés, ni validés par Rustfmt ou Clippy.**

| Module | Tests | Couverture principale |
|---|---:|---|
| `core/v2.rs` | 13 | atomicité, débordements, admin signé, badges et sons, Reset global, confirmation vivante, clics pendant sauvegarde/Reset, concurrence, expiration, horloges et métadonnées |
| `inventory.rs` | 5 | ordre et aller-retour JSON, doublons atomiques, modification/retrait générique, protection des badges, snapshots invalides et Reset de l'inventaire |
| `rate.rs` | 9 | agrégation, bornes de 60 minutes, buffer circulaire, changements Unix, recul monotone, minimum à zéro, débordements, conversion réseau et Reset |

La concurrence est exercée par quatre threads de 250 clics dans le test Rust écrit. Ce test n'a pas encore été exécuté.

## 4. Contrôles effectivement exécutés dans l'environnement Vibe

- Comparaison récursive lot 0/lot 1 et revue des deux diffs de déclarations.
- Empreintes SHA-256 des fichiers protégés identiques entre les deux copies.
- Contrôle lexical simple des délimiteurs et unicité des 27 noms de tests.
- Modèle Python indépendant du buffer : **300 scénarios × 500 opérations, soit 150 000 opérations**, conformes à un modèle naïf de fenêtre glissante.
- Bornes dirigées 3 599/3 600/3 609/3 610 secondes et somme signée avec affichage `max(0, somme)` conformes au modèle.

Empreintes SHA-256 de la version relue :

- `src/core/v2.rs` : `0b8b63d31fea4ff41c1f9299367f4bde42812ce9280a37f0a459ac06773ef04b` ;
- `src/inventory.rs` : `7ce2d81097f9f0896cfb333d03596f77698b10e3a57786a3289f643dddf6598d` ;
- `src/rate.rs` : `38f66035351a744a83a344bfe73802f9cc0ac510939d681521e7c99de6661836`.

Ces contrôles ne constituent ni une analyse syntaxique Rust complète, ni une compilation, ni une exécution des tests Rust.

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
- **Preuve native :** Cargo, Rustc, Rustup et Rustfmt sont absents. Il faut exécuter Rustfmt, la compilation stable et Rust 1.75, les tests et Clippy avant de déclarer le lot 1 validé. Linux, Windows, GPU, audio, capture et LAN ne sont pas validés par cette passe.

Aucun push, lancement manuel de CI, merge, tag, release ou suppression n'a été effectué dans cette passe.
