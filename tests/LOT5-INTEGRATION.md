# Lot 5 : intégration V2 candidate

## Statut à la rédaction

- Branche locale : `feature/lots5-7`, créée depuis `develop` au commit `6329e386a650b82d750b0fe0c3358e1086342fcb`, fusion de la PR #30.
- La tête distante de `develop` et celle de `feature/lots5-7` ont été relues à ce même commit lors de la préparation de ce candidat.
- Ce dossier décrit un **candidat local non commité et non poussé**. Aucune PR, aucune CI et aucun merge ne couvrent encore les lots 5 à 7.
- Git, Cargo, Rustc, Rustfmt, Clippy et Rustup sont absents de l’environnement local. **Le build et les tests Rust n’ont pas été exécutés.** Les contrôles Python et les lectures de sources de dépendances ne valent ni compilation, ni typage, ni exécution, ni validation Rustfmt ou Clippy.
- Les lots 6 et 7 sont seulement des protocoles de recette préparés. Aucune recette native, interactive, Windows, Linux ou LAN réelle n’a été exécutée.

## Implémentation écrite

### Démarrage et câblage vivant

- `main.rs` ne déclare plus le module V1 `storage`. Après validation du renderer OpenGL et chargement des textures, il ouvre `state.v2` avec `FileStateRepository`, construit `SharedV2`, puis démarre le réseau, le saver et la capture.
- Aucun démarrage V2 ne lit, ne migre, n’archive ou ne supprime `counter.v1`. Le repository conserve un test sentinelle pour vérifier la présence inchangée des fichiers V1.
- `capture.rs` enregistre le clic dans `DomainState` avant toute notification graphique. Le callback ne sérialise ni JSON, ne chiffre rien et n’attend aucun disque. La file d’événements n’est pas nécessaire à la mutation du compteur.
- `ClickerApp` consomme la vue du domaine, les événements typés, le registre réseau et les vues Classement, Inventaire et panneaux. Le widget natif existant reste le widget vivant ; les composants encore autonomes de `widget_view.rs` ne sont pas présentés comme un second widget câblé.
- À la destruction, l’ordre écrit est capture, sauvegarde finale, puis réseau. Le goodbye mDNS et les jointures réseau sont donc demandés après l’arrêt des nouveaux clics et la tentative de sauvegarde finale.

### Domaine, persistance et Reset

- L’ancien `Counter`/`SharedState` V1 est retiré du module compilé. `DomainState` demeure la source de vérité pour les deux compteurs, les métadonnées, l’inventaire et le taux.
- `saver.rs` sérialise sauvegardes, ajustement admin et Reset dans un thread dédié. Le repository travaille hors du verrou du domaine ; les clics pendant une écriture incrémentent la révision et conservent l’état `dirty`.
- Le Reset revérifie le total virtuel vivant dans la même section critique que la transition d’époque. Un clic pendant la persistance appartient à la nouvelle époque et impose une sauvegarde ultérieure. Les anciens tickets et événements sont refusés.
- Le taux conserve 3 600 cases d’une seconde, des deltas signés `i128` et une somme courante. La restauration valide les deltas et les sommes de suffixes ; `LocalState::from_domain` refuse défensivement un taux qui ne tient pas dans le `u64` transporté, sans troncature silencieuse.
- Les opérations génériques V3 d’acquisition, de quantité et de retrait clonent l’inventaire avant validation, préservent les compteurs, refusent les badges et sont bloquées pendant un Reset. Elles n’ajoutent ni achat, ni pouvoir, ni affichage V3 en V2.

### Capture native et arrêt

- Sous Linux, la capture evdev utilise des descripteurs non bloquants, `poll`, un tube d’arrêt par périphérique et la jointure des threads. Aucun `EVIOCGRAB` n’est demandé.
- Sous Windows, le hook `WH_MOUSE_LL` filtre les appuis gauche et droit et ignore les clics injectés signalés par les flags Win32. La politique Linux pour les clics injectés reste à consigner séparément pendant la recette.
- **Résidu Windows documenté :** si `PostThreadMessageW(WM_QUIT)` échoue alors que le thread de hook est encore actif, la jointure n’est pas tentée pour éviter un blocage indéfini. Le verrou logique anti-clic est conservé et le cas est journalisé ; le comportement réel jusqu’à la sortie du processus reste à recetter.

### Réseau, mode local et pseudo

- `SharedV2` publie une projection `LocalState` cohérente avec le domaine. Elle ne contient jamais le compteur réel, les deltas, l’historique ou l’inventaire.
- Si le runtime est absent ou si son instantané réseau échoue, le Classement utilise une projection locale recalculée depuis le domaine, avec exactement une ligne locale. Un double échec réseau puis local est remonté comme erreur au lieu de fabriquer un faux état.
- La santé du runtime distingue les échecs de pairs des pannes de découverte ou du serveur HTTP local. Une erreur fatale de `accept` n’est pas recréée dans le même runtime ; le mode local prend le relais jusqu’à un redémarrage.
- Le pseudo peut être persisté en ligne ou hors ligne sans changer l’`instance_id`. Après une erreur, la relecture de `network.json` distingue échec certain, persistance malgré l’erreur et état incertain. L’écriture et la relecture synchrones dans le thread IHM restent une latence à mesurer.

### Géométrie Compact et vues

- La zone Compact reste **250 × 80 px**, avec marges natives de 64 px. La géométrie de production et ses tests partageant la même fonction donnent une largeur texte de **136 px sans badge** et **78 px avec badge**.
- Ces largeurs sont des résultats arithmétiques de la fonction `compact_layout`, pas une validation du rendu egui, des métriques Lato, du DPI ou du GPU. Le test egui du total `u64::MAX` est écrit mais non exécuté.
- La grille Inventaire conserve quatre colonnes de 64 px et trois espacements de 12 px, soit **292 px** pour la grille. Les 38 PNG sont comparés octet par octet à la base et restent inchangés.

### Règle de pare-feu Windows préparée

`scripts/Show-IwdFirewallRule.ps1` est une prévisualisation par défaut. Il ne crée, ne modifie ni ne supprime aucune règle sans le switch explicite `-Apply` et une session administrateur.

- La règle TCP cible le programme exact, le profil Privé, la direction entrante et `LocalPort Any`, car le port HTTP est dynamique et annoncé en SRV.
- Une règle UDP/5353 séparée est seulement optionnelle avec `-IncludeMdns`.
- Les règles existantes provoquent un refus plutôt qu’un écrasement. Le script n’a **jamais été exécuté ni appliqué**. La création TCP puis optionnelle mDNS n’est pas transactionnelle et devra être revue pendant la recette.

## Dépendances et sérialisation

- `Cargo.toml` ajoute seulement `nix = "=0.23.2"` sous Linux pour `poll`, `fcntl`, `pipe`, `write` et `close`. Dans `Cargo.lock`, le seul changement visible est l’ajout de `"nix 0.23.2"` aux dépendances racines ; le package verrouillé existait déjà.
- Les signatures utilisées de `nix 0.23.2` ont été comparées à ses sources officielles pour `poll`, `PollFd::revents` et `fcntl(F_GETFL/F_SETFL)`. Cette revue de sources ne compile pas le candidat.
- Les deltas `i128` couvrent les ajustements admin sur toute la plage `u64`. Les sources officielles du `serde_json 1.0.107` verrouillé et d’`itoa 1.0.9` ont été vérifiées pour la prise en charge des entiers 128 bits, sans feature supplémentaire. Les allers-retours Rust et les refus de nombres non canoniques sont écrits en tests, mais **non exécutés**.

## Contrôles locaux réellement exécutés

- Le contrôle lexical Python est vert après les dernières modifications : délimiteurs simples, noms de tests dupliqués, marqueurs de conflit, marqueurs `todo!`/`unimplemented!` et espaces finaux. Il ne constitue pas un parseur Rust complet.
- Le manifeste est relu avec `tomllib`. Le diff du lockfile est limité à la dépendance directe `nix` décrite ci-dessus.
- Le diff complet est régénéré en excluant la copie pristine imbriquée. Les anciens suivis LOT0 à LOT4 sont comparés à la base et ne doivent pas changer ; les cases des protocoles LOT5 à LOT7 restent non cochées.
- Les 38 PNG sont comparés par SHA-256 à la base : aucun ajout, suppression ou changement n’est accepté.
- Les largeurs Compact sont recalculées à partir des constantes : 136 px sans badge et 78 px avec badge. La grille Inventaire est recalculée à 292 px. Ces calculs ne mesurent pas les polices réelles.
- Une sauvegarde SHA-256 et un rapport JSON sont produits pour figer le candidat relu. Ils ne sont pas des artefacts de build.

## Tests Rust présents dans le source, non exécutés

Le contrôle lexical compte notamment 32 tests dans `app.rs`, 29 dans `core/v2.rs`, 45 dans `net.rs`, 18 dans `rate.rs`, 7 dans le nouveau `runtime.rs` et 3 dans `saver.rs`. Ces compteurs mélangent les configurations et ne sont **pas** des résultats CI par système d’exploitation.

Les tests écrits couvrent notamment :

- clics concurrents, projection sans compteur réel et repli local ;
- ajustements signés sur toute la plage `u64`, débordements `i128`, expiration et restauration du taux ;
- sérialisation JSON numérique étendue et refus des formes non canoniques ;
- clics pendant sauvegarde et Reset, rollback et conservation du drapeau `dirty` ;
- opérations génériques atomiques et protection des badges ;
- filtrage des clics Linux/Windows, tube d’arrêt et flags injectés ;
- santé réseau, identité temporaire, persistance du pseudo et classification après erreur ;
- géométries natives et ajustement du total maximal avec les métriques egui réelles.

## Limites et validations restantes

- **Build et tests Rust non exécutés**, localement comme sur une CI de ce candidat. Rustfmt et Clippy n’ont pas validé cette tête.
- Aucun démarrage natif, rendu egui, GPU, DPI, audio, périphérique, capture physique ou injectée, sauvegarde réelle ou récupération après crash n’a été observé.
- Aucun vrai LAN, mDNS, pare-feu, goodbye, crash, polling ou chronométrage de présence n’a été testé avec deux instances.
- Le résidu Windows `PostThreadMessageW`, la latence synchrone du pseudo et l’absence de recréation du serveur HTTP après erreur fatale restent des points de recette explicites.
- Les composants `widget_view.rs` encore autonomes sont conservés pour les recettes visuelles avec un `allow(dead_code)` ciblé sur leur module. Ils ne prouvent pas un câblage supplémentaire du widget vivant.
- Les protocoles `LOT6-LINUX.md`, `LOT6-WINDOWS.md`, `LOT6-LAN.md` et `LOT7-REVUE-UTILISATEUR.md` sont préparés, non exécutés. La revue utilisateur reste requise avant toute fusion.

## Portes de validation, toutes ouvertes

- [ ] Exécuter Rustfmt, le build et les tests sur la tête exacte sous Linux stable.
- [ ] Exécuter Rustfmt, le build et les tests sur la tête exacte sous Windows stable.
- [ ] Exécuter Clippy avec les warnings refusés et vérifier la toolchain Rust 1.75 si elle reste supportée.
- [ ] Valider le démarrage après OpenGL et l’absence de lecture ou migration V1 sur machine.
- [ ] Recetter la capture, le Reset vivant, les clics pendant les écritures et la sauvegarde finale sous Linux.
- [ ] Recetter les mêmes flux sous Windows, y compris l’échec résiduel de `PostThreadMessageW`.
- [ ] Recetter persistance, altération, backup, quarantaine et limite de 262 144 octets sur copies jetables.
- [ ] Comparer Compact/Normal, panneaux, Inventaire, Classement, polices et DPI à la maquette native.
- [ ] Prévisualiser puis, seulement après autorisation manuelle, recetter la règle de pare-feu Windows.
- [ ] Exécuter les recettes LAN Linux/Windows puis présenter les résultats et écarts à la revue utilisateur du lot 7.

## Références

- [Commit de base dans develop](https://github.com/kiaraapipi/iwd-strike-counter/commit/6329e386a650b82d750b0fe0c3358e1086342fcb)
- [PR #30, lots 3 et 4 fusionnés](https://github.com/kiaraapipi/iwd-strike-counter/pull/30)
- [CDC 0.37](https://docs.google.com/document/d/1s2Vgz57nxcakFPE5m3rK6riykgYalGvx/edit?usp=drivesdk&ouid=113241019198746957329&rtpof=true&sd=true), sections 3.1, 9.3 lots 5 à 7 et 9.4.
- [Sources nix 0.23.2, poll](https://docs.rs/nix/0.23.2/src/nix/poll.rs.html) et [fcntl](https://docs.rs/nix/0.23.2/src/nix/fcntl.rs.html).
- [Sources serde_json 1.0.107, sérialisation](https://docs.rs/serde_json/1.0.107/src/serde_json/ser.rs.html) et [désérialisation](https://docs.rs/serde_json/1.0.107/src/serde_json/de.rs.html).
- [Source itoa 1.0.9](https://raw.githubusercontent.com/dtolnay/itoa/1.0.9/src/lib.rs).
