# Développement iWD Strike Counter

## Référence actuelle

- `main` conserve la base historique du prototype Linux `0.1.0` et recevra les versions validées.
- `develop` contient la copie de travail de référence, incluant le backend Windows issu de la PR #2.
- Linux et Windows sont requis. Sur le commit `83cee55745a1ae569dfd374952d11127ce3f0536`, la CI a réussi les tests, Clippy et les compilations en mode release sur les deux systèmes.
- Ces résultats automatisés ne valident pas la capture interactive Windows. Les preuves et les limites sont consignées dans `tests/VALIDATION-CI.md`.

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

La candidate `0.1.0-test.1` est préparée sur `release/0.1.0-test.1`. Ses ZIP Linux et Windows sont générés comme artefacts GitHub Actions avec leurs empreintes. Ils ne sont ni signés ni validés interactivement. La pull request de release reste en draft et `main` reste inchangé pendant les tests.
