# Développement iWD Strike Counter

## Référence actuelle

- `main` conserve la base historique du prototype Linux `0.1.0` et recevra les versions validées.
- `develop` contient la copie de travail de référence. Les correctifs du trousseau et de Clippy ne sont pas encore validés par une compilation dans l’environnement de rédaction.
- Linux et Windows sont requis. Windows n’est ni implémenté ni validé à ce stade.

## GitFlow

- `main` : base historique et versions validées.
- `develop` : intégration du développement courant.
- `feature/*` : créée depuis `develop`, puis fusionnée dans `develop` avec un commit de fusion.
- `release/*` : créée depuis `develop` pour préparer une version à tester, puis fusionnée dans `main` et `develop` après validation.
- `hotfix/*` : créée depuis `main` pour une correction urgente, puis fusionnée dans `main` et `develop`.

## Livraisons de test

Chaque version confiée à l’utilisateur sera fournie sous forme d’archive ZIP versionnée, accompagnée de ses notes de version et de son empreinte SHA-256. Les clés, secrets, trousseaux et sauvegardes réelles ne seront jamais inclus.
