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

## Contrôles qui restent requis sur les machines cibles

- ouverture du widget et positionnement réel ;
- capture des boutons gauche et droit sans double comptage ;
- comportement des doubles-clics et des clics injectés ;
- fonctionnement interactif des trousseaux Linux et Windows ;
- persistance, récupération, falsification et Reset avec les données de test isolées ;
- absence de vol de focus et mesure des ressources ;
- validation sur Bazzite et benchmarks dans le jeu selon le CDC.

Tant que ces étapes ne sont pas exécutées, aucune cible de RAM, de CPU, de taille de paquet, de démarrage ou d’absence de gêne en jeu n’est déclarée atteinte.
