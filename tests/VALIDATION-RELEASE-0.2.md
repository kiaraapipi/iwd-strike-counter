# Validation de la candidate `0.2`

## Base et traçabilité

- Branche : `release/0.2`.
- Base `develop` : `0a517aadcac057bf40f464ae26296e03c8e346b5`.
- Préparation de la release : `ebb01727335422c79cd017b478a08f43b74e0c17`.
- Nom utilisateur, aide et artefacts : **0.2**, défini dans `PACKAGE_VERSION`.
- Métadonnée Cargo : **0.2.0**, forme semver complète obligatoire. La CI vérifie la correspondance entre les deux avant le packaging.
- Les preuves de la PR de bugfix sont distinguées dans [VALIDATION-BUGFIX-0.2.md](VALIDATION-BUGFIX-0.2.md).
- Le SHA de la tête de release, les runs et les artefacts effectivement produits sont consignés dans le corps de la PR de release. Les checks et artefacts des candidates `0.1.0-test.2` et `0.1.0-test.3` ne sont pas réutilisés.

## Contrôles automatiques de la release

- [ ] Format Rust réussi sur la tête de la PR `release/0.2` vers `main`.
- [ ] Linux stable réussi sur cette tête, avec tests, Clippy et build release.
- [ ] Windows stable réussi sur cette tête, avec tests, Clippy et build release.
- [ ] Contrôle `--help` réussi avec `iWD Clicker Counter 0.2` et `300, 5 min` sur les deux plateformes.
- [ ] ZIP Linux et Windows téléchargés, enveloppes Actions extraites et empreintes SHA-256 vérifiées.
- [ ] Contenu réel des ZIP inspecté, y compris le README, la roadmap, les notes et le protocole de la plateforme.

## Validation interactive et GitFlow

Les protocoles [ACCEPTATION-LINUX.md](ACCEPTATION-LINUX.md) et [ACCEPTATION-WINDOWS.md](ACCEPTATION-WINDOWS.md) restent à exécuter. Les cases cochées par l’utilisateur feront foi uniquement pour les essais réellement réalisés et décrits.

La PR de release vers `main` reste en **draft** pendant ces essais. Aucune fusion dans `main` ou `develop` n’est autorisée sans validation interactive explicite. Après cette validation et l’intégration dans `develop`, le mode **normal/compact** pourra être traité séparément sur une branche `feature/*` créée depuis le nouveau `develop`.

**La compilation et l’upload d’artefacts ne prouvent ni le rendu, ni le comptage physique, ni le glissement, ni le « toujours au-dessus ».**
