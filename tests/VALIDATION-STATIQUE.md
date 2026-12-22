# Validation statique du prototype 0.1.0

## Résultat local

Les contrôles suivants ont été exécutés dans l’environnement de rédaction :

- lecture et validation structurelle de `Cargo.toml` ;
- versions directes épinglées vérifiées pour `aes-gcm`, `eframe`, `egui`, `evdev`, `keyring` et `rand` ;
- présence des huit modules Rust déclarés dans `main.rs` ;
- contrôle lexical des délimiteurs et des chaînes Rust, sans déséquilibre détecté ;
- comptage de 21 fonctions marquées `#[test]` : 8 dans `core.rs`, 3 dans `capture.rs`, 6 dans `storage.rs` et 4 dans `main.rs` ;
- validation `bash -n` des quatre scripts shell ;
- vérification de leur shebang Bash ;
- absence de l’ancien champ `suspended` et de tout appel à `grab` dans les sources.

## Limite explicite

**Ces contrôles ne constituent ni une compilation, ni une exécution des tests, ni une validation du typage, des emprunts, de Clippy ou du comportement graphique.** Les outils `cargo`, `rustc` et `rustfmt` sont absents de l’environnement de rédaction.

Le contrôle lexical est volontairement simple : il ne remplace pas le parseur Rust. La première exécution de `bash scripts/build-bazzite.sh` sur Bazzite reste donc indispensable. Ce script applique d’abord `cargo fmt`, ce qui peut modifier la présentation du source avant les contrôles suivants.

## Contrôles encore requis sur la machine cible

- compilation et exécution des 21 tests ;
- ouverture du widget et positionnement réel ;
- capture des boutons gauche et droit sans double comptage ;
- fonctionnement du trousseau Secret Service/KWallet ;
- persistance, récupération, falsification et Reset ;
- absence de vol de focus et mesure des ressources ;
- benchmarks dans le jeu selon le CDC.

Tant que ces étapes ne sont pas exécutées, aucune cible de RAM, de CPU, de taille de paquet, de démarrage ou d’absence de gêne en jeu n’est déclarée atteinte.
