# Développement iWD Strike Counter

## Référence actuelle

- `main` contient la candidate `0.1.0-test.1`, validée pour une première version de test puis fusionnée par la PR #6 avec le commit `c3c40ff54e87f481cbe2fca0c63f0b8afb035eb3`.
- `develop` contient le report GitFlow de cette candidate, fusionné par la PR #7 avec le commit `2fb2e0e94a9312d0dfaf3099085c162f6f0f3d6d`. C’est la base de `0.1.0-test.2`.
- Linux et Windows sont requis. Les résultats automatisés ne valident ni la capture interactive, ni le déplacement, ni le toujours-au-dessus. Les preuves et les limites sont consignées dans `tests/VALIDATION-CI.md`.
- La copie locale de `0.1.0-test.2` n’a pas été compilée dans l’environnement de rédaction. Seuls les checks GitHub de sa tête pourront confirmer le typage, le formatage, Clippy, les tests et les compilations.

## Politique de capture

- Compter les deux clics d’un double-clic, sans compter les relâchements.
- Sous Windows, le backend ignore les clics portant `LLMHF_INJECTED` ou `LLMHF_LOWER_IL_INJECTED`, ainsi que les données de hook absentes.
- Sous Linux, la politique « ignorer les injectés » n’est pas implémentée : `evdev` ne fournit pas d’indicateur par événement équivalent et un périphérique `uinput` peut déclarer un bus USB. Cette limite est acceptée et documentée, sans affirmation de filtrage fiable.
- Sous Windows, les deux appuis d’un double-clic sont comptés via deux notifications `DOWN`. Les messages `DBLCLK` ne sont pas ajoutés, afin d’éviter un double comptage du second appui. La séquence réelle reste à valider pour garantir exactement +2.

## Politique de sauvegarde

- Le défaut est de **300 secondes (5 minutes)**. `--save-interval-secs` conserve la possibilité de choisir un intervalle de 1 à 3600 secondes.
- Sur chaque réveil périodique, `save_if_dirty` ne produit un snapshot que si `dirty` est vrai. Un clic accepté positionne cet indicateur et un échec de sauvegarde le rétablit.
- `Shutdown` et la déconnexion du canal appellent aussi `save_if_dirty` : une fermeture normale tente donc une dernière sauvegarde si nécessaire, sans réécriture si tout est déjà sauvegardé.
- Un crash ou un arrêt forcé ne garantit pas cette dernière tentative. La fenêtre de perte peut atteindre l’intervalle configuré, plus l’écriture en cours. Le Reset reste immédiat et séparé.

## GitFlow

- `main` : base historique et versions validées.
- `develop` : intégration du développement courant.
- `feature/*` : créée depuis `develop`, puis fusionnée dans `develop` avec un commit de fusion.
- `release/*` : créée depuis `develop` pour préparer une version à tester, puis fusionnée dans `main` et `develop` après validation.
- `hotfix/*` : créée depuis `main` pour une correction urgente, puis fusionnée dans `main` et `develop`.

## Livraisons de test

Chaque version confiée à l’utilisateur est fournie sous forme d’archive ZIP versionnée, accompagnée de ses notes de version et de son empreinte SHA-256. Les clés, secrets, trousseaux et sauvegardes réelles ne sont jamais inclus.

La candidate `0.1.0-test.1` a été validée interactivement pour une première version de test, puis fusionnée dans `main` et reportée dans `develop`. Ses essais non réalisés restent des limites, pas des succès.

La candidate `0.1.0-test.2` est préparée sur `release/0.1.0-test.2` depuis le `develop` reporté. Ses ZIP Linux et Windows doivent être générés comme artefacts GitHub Actions avec leurs empreintes. Ils ne sont ni signés ni validés interactivement. La pull request de release reste en draft et `main` reste inchangé pendant ces nouveaux tests.
