# Développement iWD Strike Counter

## Référence actuelle

- `main` contient la candidate `0.1.0-test.1`, validée par l’utilisateur sur les essais explicitement cochés puis fusionnée par la PR #6 avec le commit `c3c40ff54e87f481cbe2fca0c63f0b8afb035eb3`.
- La base de la présente release est `develop` au commit `ffdf79397db5710fc8021ae08ca9958a8fd4f155`, commit de fusion de la PR #9.
- La fonctionnalité IHM a été développée sur `feature/compact-window-options` depuis le commit `2fb2e0e94a9312d0dfaf3099085c162f6f0f3d6d`, puis intégrée dans `develop` après les checks de sa propre tête `2e10c3a96ac16f5ccf835d0f2456c7b0afa2205c`.
- `release/0.1.0-test.2` est créée depuis ce nouveau `develop`. Elle ne modifie pas le code de la fonctionnalité IHM : `src/app.rs` reste identique à `develop`.
- Linux et Windows sont requis. Les résultats automatisés ne valident ni la capture interactive, ni le déplacement, ni le toujours-au-dessus. Les preuves et les limites sont consignées dans `tests/VALIDATION-CI.md`.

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

## GitFlow obligatoire

- `main` : versions validées uniquement.
- `develop` : intégration du développement courant, alimentée par des PR et des commits de fusion.
- `feature/*` : créée depuis `develop` pour **tout nouveau développement ou toute nouvelle fonctionnalité**, puis fusionnée dans `develop` avec un commit de fusion après revue et checks.
- `release/*` : créée depuis un `develop` déjà intégré pour préparer une version. **Aucun développement de fonctionnalité n’y est autorisé.** Seuls le versionnement, les notes de release, le packaging et les correctifs de release y sont acceptés.
- `hotfix/*` : créée depuis `main` pour une correction urgente, puis fusionnée dans `main` et `develop`.
- Les commits directs de fonctionnalité sur `main`, `develop` ou `release/*` sont interdits. Une release ne part jamais d’une ancienne branche de release ou d’une tête contenant un développement non intégré.

## Correction du chemin de développement

La PR #8 a été ouverte par erreur avec des commits IHM directement sur `release/0.1.0-test.2`. Elle a été fermée sans fusion et son ancienne branche a été supprimée après confirmation de l’utilisateur. Sa tête `8705a734e6c464da0142a30abfba714213ced73a` n’a pas été réutilisée.

Le code IHM a été repris sur `feature/compact-window-options` depuis `develop` au commit `2fb2e0e94a9312d0dfaf3099085c162f6f0f3d6d`. La PR #9 a obtenu ses propres checks Format, Linux et Windows, puis a été fusionnée dans `develop` avec le commit `ffdf79397db5710fc8021ae08ca9958a8fd4f155`. La présente release part uniquement de cette tête intégrée.

## Livraisons de test

Chaque version confiée à l’utilisateur est fournie sous forme d’archive ZIP versionnée, accompagnée de ses notes de version et de son empreinte SHA-256. Les clés, secrets, trousseaux et sauvegardes réelles ne sont jamais inclus.

La candidate `0.1.0-test.1` a été validée par l’utilisateur pour une première version de test sur les essais explicitement cochés, puis fusionnée dans `main` et reportée dans `develop`. Ses essais non réalisés restent des limites, pas des succès.

La candidate `0.1.0-test.2` est préparée sur une branche `release/*` créée depuis le `develop` intégré. Sa PR reste en draft pendant les validations interactives. Les checks de la feature et ceux de la release sont consignés séparément, sans transposition de preuves.
