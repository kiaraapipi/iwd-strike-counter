# Développement iWD Strike Counter

## Référence actuelle

- `main` conserve la base historique du prototype Linux `0.1.0` et recevra les versions validées.
- `develop` contient la copie de travail de référence, incluant le backend Windows issu de la PR #2.
- Linux et Windows sont requis. Sur le commit `83cee55745a1ae569dfd374952d11127ce3f0536`, la CI a réussi les tests, Clippy et les compilations en mode release sur les deux systèmes.
- Ces résultats automatisés ne valident pas la capture interactive Windows. Les preuves et les limites sont consignées dans `tests/VALIDATION-CI.md`.

## GitFlow

- `main` : base historique et versions validées.
- `develop` : intégration du développement courant.
- `feature/*` : créée depuis `develop`, puis fusionnée dans `develop` avec un commit de fusion.
- `release/*` : créée depuis `develop` pour préparer une version à tester, puis fusionnée dans `main` et `develop` après validation.
- `hotfix/*` : créée depuis `main` pour une correction urgente, puis fusionnée dans `main` et `develop`.

## Livraisons de test

Chaque version confiée à l’utilisateur sera fournie sous forme d’archive ZIP versionnée, accompagnée de ses notes de version et de son empreinte SHA-256. Les clés, secrets, trousseaux et sauvegardes réelles ne seront jamais inclus. Aucun ZIP n’est publié à ce stade.
