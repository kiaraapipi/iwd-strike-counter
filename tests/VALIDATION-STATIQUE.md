# Validation statique locale initiale

## Résultat local initial

Les contrôles suivants ont été exécutés dans l’environnement de rédaction sur la référence initiale :

- lecture et validation structurelle de `Cargo.toml` ;
- versions directes épinglées vérifiées pour `aes-gcm`, `eframe`, `egui`, `evdev`, `keyring` et `rand` ;
- présence des huit modules Rust déclarés dans `main.rs` à ce jalon ;
- contrôle lexical des délimiteurs et des chaînes Rust, sans déséquilibre détecté ;
- comptage de 21 fonctions marquées `#[test]` dans la référence initiale ;
- validation `bash -n` des quatre scripts shell ;
- vérification de leur shebang Bash ;
- absence de l’ancien champ `suspended` et de tout appel à `grab` dans les sources initiales.

## Limite explicite

**Ces contrôles initiaux ne constituaient ni une compilation, ni une exécution des tests, ni une validation du typage, des emprunts, de Clippy ou du comportement graphique.** Les outils `cargo`, `rustc` et `rustfmt` sont absents de l’environnement local de rédaction.

Les résultats automatisés obtenus ensuite sur le backend Linux/Windows sont consignés dans `tests/VALIDATION-CI.md`. Ils ne remplacent pas les essais sur les machines cibles.

## Contrôles locaux de la candidate 0.1.0-test.2

Le 23 décembre 2026, **39 contrôles statiques locaux ont réussi** sur la copie de travail après régénération du manifeste :

- version `0.1.0-test.2` dans Cargo et dans l’aide, base `develop` exacte `ffdf79397db5710fc8021ae08ca9958a8fd4f155` et défaut de 300 secondes conservé ;
- `src/app.rs` et les deux protocoles d’acceptation identiques au `develop` intégré, `Cargo.toml` et `src/main.rs` limités au versionnement, packager limité à l’ajout de la roadmap ;
- périmètre final limité aux dix fichiers de release autorisés, sans développement de fonctionnalité ;
- huit modules déclarés présents, aucun déséquilibre lexical détecté et quatre tests unitaires IHM présents ;
- constantes 168 × 72, déplacement par `StartDrag`, niveau de fenêtre, viewport d’options avec repli compact et visuel placé après le compteur dans le code ;
- `bash -n` réussi pour les quatre scripts shell et compilation Python du packager ;
- absence de tirets cadratins ou demi-cadratins, de ZIP, `.pyc`, `counter.v1`, `.env` et des anciennes preuves du chemin invalide ;
- SHA de `main` exact, roadmap et notes présentes, base propre documentée et toutes les cases de validation interactive décochées ;
- 32 empreintes SHA-256 vérifiées pour 33 fichiers, manifeste exclu de lui-même.

Le packager a aussi passé **22 contrôles** hors du dépôt avec des **binaires factices** Linux et Windows : deux constructions déterministes par plateforme, intégrité ZIP, chemins sûrs, empreintes externe et interne, fichiers requis et roadmap identique. Ces archives internes ne sont pas des livrables et ne sont jamais publiées.

**Constat direct des outils locaux : ces contrôles ne compilent pas Rust et ne prouvent ni le typage, ni le formatage `rustfmt`, ni Clippy, ni le comportement graphique.** Les checks propres à la tête de `release/0.1.0-test.2` doivent apporter les preuves automatiques de la release. Les succès du run feature `51270449671` ne leur sont pas transposés, et les protocoles interactifs restent nécessaires.

## Contrôles qui restent requis sur les machines cibles

- ouverture du widget et positionnement réel ;
- capture des boutons gauche et droit sans double comptage ;
- comportement des doubles-clics et des clics injectés ;
- fonctionnement interactif des trousseaux Linux et Windows ;
- persistance, récupération, falsification et Reset avec les données de test isolées ;
- absence de vol de focus et mesure des ressources ;
- validation sur Bazzite et benchmarks dans le jeu selon le CDC.

Tant que ces étapes ne sont pas exécutées, aucune cible de RAM, de CPU, de taille de paquet, de démarrage ou d’absence de gêne en jeu n’est déclarée atteinte.
