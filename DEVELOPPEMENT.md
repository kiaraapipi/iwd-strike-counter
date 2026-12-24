# Développement iWD Strike Counter

## Référence actuelle

- `main` contient toujours la candidate `0.1.0-test.1` au commit `c3c40ff54e87f481cbe2fca0c63f0b8afb035eb3`. La PR #17 de `release/0.2` vers `main` reste ouverte en draft et n’est pas fusionnée.
- `develop` est au commit `cc59805265e27a7ae419842c365ca90ee69d70fd`, après l’intégration de `release/0.2` par la PR #18.
- `feature/v0.3-ui` est créée depuis ce `develop`. La PR #19 vers `develop` porte l’implémentation Rust/OpenGL et reste en draft jusqu’aux checks de sa nouvelle tête. Elle ne doit pas être confondue avec une release.
- Linux et Windows sont requis. Les checks automatisés ne valident ni la capture interactive, ni le GPU physique, ni le déplacement, ni la transparence, ni l’animation, ni le toujours-au-dessus, ni les ressources. Les preuves historiques 0.2 restent dans `tests/VALIDATION-IHM-ATTACHED.md`, `tests/VALIDATION-RELEASE-0.2.md` et `tests/VALIDATION-BUGFIX-0.2.md`.

## MSRV et dépendances

- La cible reste **Rust 1.75**, avec `rust-version = "1.75"` dans `Cargo.toml`.
- Le `Cargo.lock` de l’application est commité. Les checks Linux et Windows doivent utiliser **Rust 1.75.0** et `--locked` afin de prouver que les versions transitives résolues sont réellement utilisables.
- Une résolution avec le seul Cargo stable ne suffit pas : certaines crates peuvent utiliser l’édition 2024 ou une version de Rust plus récente sans que cela soit détecté par un build stable.
- Toute mise à jour de dépendances doit conserver ces runs verts sur la tête exacte. Tant qu’ils ne le sont pas, la compatibilité Rust 1.75 n’est pas déclarée.

## Politique de capture

- Compter les deux clics d’un double-clic, sans compter les relâchements.
- Sous Windows, le backend ignore les clics portant `LLMHF_INJECTED` ou `LLMHF_LOWER_IL_INJECTED`, ainsi que les données de hook absentes.
- Sous Linux, la politique « ignorer les injectés » n’est pas implémentée : `evdev` ne fournit pas d’indicateur par événement équivalent et un périphérique `uinput` peut déclarer un bus USB. Cette limite est acceptée et documentée, sans affirmation de filtrage fiable.
- Les nœuds `event*` sont ouverts explicitement pour ne pas masquer les erreurs d’accès que `evdev::enumerate()` ignore. Un nœud déclarant `BTN_LEFT` ou `BTN_RIGHT` est capturé même si ses axes de déplacement sont exposés sur un autre nœud. Les captures actives et les ouvertures refusées sont journalisées dans le terminal ; les claviers restent exclus par la règle udev et aucun `EVIOCGRAB` n’est utilisé.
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
- `bugfix/*` : créée depuis la `release/*` concernée pour reproduire et corriger un défaut de cette candidate, puis fusionnée dans cette release uniquement avec un commit de fusion après checks. Elle ne part pas de `develop` et ne fusionne pas directement dans `main` ou `develop`.
- `hotfix/*` : créée depuis `main` pour une correction urgente, puis fusionnée dans `main` et `develop`.
- Les commits de fonctionnalité sur `main`, `develop` ou `release/*` sont interdits. Une release ne part jamais d’une ancienne branche de release ou d’une tête contenant un développement non intégré.

## Correction du chemin de développement

La PR #8 a été ouverte par erreur avec des commits IHM directement sur `release/0.1.0-test.2`. Elle est fermée sans fusion. Sa tête `8705a734e6c464da0142a30abfba714213ced73a` ne doit pas servir de base à une nouvelle release.

Le code IHM initial a été repris sur `feature/compact-window-options` depuis le `develop` de référence, puis intégré par la PR #9. Cette correction historique ne doit pas être confondue avec la présente évolution.

La maquette attachée a été portée sur `feature/attached-ihm` depuis le `develop` intégré `ffdf79397db5710fc8021ae08ca9958a8fd4f155`, puis intégrée dans `develop` par la PR #11. La candidate `0.2` part du commit de fusion `0a517aadcac057bf40f464ae26296e03c8e346b5`. Elle ne réutilise ni la tête invalide de la PR #8, ni les checks ou artefacts de `release/0.1.0-test.2`.

## Livraisons de test

Chaque version confiée à l’utilisateur est fournie sous forme d’archive ZIP versionnée, accompagnée de ses notes de version et de son empreinte SHA-256. Les clés, secrets, trousseaux et sauvegardes réelles ne sont jamais inclus.

La candidate `0.1.0-test.1` a été validée par l’utilisateur pour une première version de test sur les essais explicitement cochés, puis fusionnée dans `main` et reportée dans `develop`. Ses essais non réalisés restent des limites, pas des succès.

La candidate `0.2` a été intégrée dans `develop` par la PR #18. Sa PR #17 vers `main` reste ouverte en draft pendant les validations interactives. L’ancienne PR `0.1.0-test.2` demeure distincte et ses preuves ne sont pas reprises.

La v0.3 est en développement sur `feature/v0.3-ui`. Le 2026-12-24, l’utilisateur a validé le rendu général et demandé les corrections de capture Linux, de roue et de toujours-au-dessus désactivé au démarrage. Il a explicitement autorisé la fusion de la PR #19 dans `develop` puis la création de `release/0.3` après les cinq checks verts sur la nouvelle tête, afin de faire un second test. Cette autorisation ne vaut pas validation interactive des corrections et ne permet ni fusion vers `main`, ni tag, ni publication finale avant son feu vert. Les protocoles Windows et les mesures RSS/CPU resteront obligatoires avant de déclarer une candidate validée.

Pour les prochaines versions, la règle utilisateur est **0.1, 0.2, etc.** : premier chiffre pour le majeur, second pour le mineur incrémenté à chaque test. **1.0** sera créée uniquement sur demande explicite après de nombreux essais. Les anciennes candidates ne sont pas renumérotées.

Pour les versions numériques courtes, `PACKAGE_VERSION` contient le nom utilisateur et des artefacts. `Cargo.toml` utilise la forme semver complète correspondante. Sur `feature/v0.3-ui`, ces valeurs restent **0.2** et **0.2.0**. La future release devra porter **0.3** et **0.3.0**. La CI vérifie cette correspondance et conserve le nom court dans l’aide, les notes et les ZIP.
