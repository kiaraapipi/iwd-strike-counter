# Validation CI du backend Linux et Windows

## Candidate 0.1.0-test.2 : origine des preuves

- La fonctionnalité IHM a été développée sur `feature/compact-window-options` et intégrée par la [PR #9](https://github.com/kiaraapipi/iwd-strike-counter/pull/9). Sa tête `2e10c3a96ac16f5ccf835d0f2456c7b0afa2205c` a obtenu trois succès directs : [Format Rust](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51270449671/job/158373711596), [Linux stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51270449671/job/158373711815) et [Windows stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51270449671/job/158373710994).
- Le [commit de fusion `ffdf79397db5710fc8021ae08ca9958a8fd4f155`](https://github.com/kiaraapipi/iwd-strike-counter/commit/ffdf79397db5710fc8021ae08ca9958a8fd4f155) est la base exacte de la présente release sur `develop`.
- La branche `release/0.1.0-test.2` ne change que le versionnement, l’aide, la documentation, les notes, le packaging et les validations. **Ses propres checks Format, Linux, Windows et ses jobs de packaging doivent être lus sur sa tête de release.** Les succès de la feature ne sont pas transposés.
- La PR #8 et l’ancienne tête `8705a734e6c464da0142a30abfba714213ced73a` appartiennent à un chemin GitFlow invalide. Leur branche a été supprimée et aucun de leurs résultats n’est réutilisé ici.
- Artefacts attendus après les jobs de release verts : `iwd-strike-counter-0.1.0-test.2-linux-x86_64-files` et `iwd-strike-counter-0.1.0-test.2-windows-x86_64-files`. Le connecteur disponible ne permet pas de lister, télécharger ou inspecter les artefacts Actions : leur présence et leur contenu doivent être vérifiés dans GitHub, sans prétendre les avoir contrôlés ici.

## Sauvegarde par défaut à 5 minutes

- Commit initial : `7a485a6952e7614ea7c2c8933d19a6a79c3e6913`.
- [PR #5 : sauvegarde par défaut toutes les 5 minutes](https://github.com/kiaraapipi/iwd-strike-counter/pull/5).
- Date des checks : 22 décembre 2026.

| Job | Commandes exécutées | Conclusion lue sur `7a485a6` |
| --- | --- | --- |
| [Format Rust](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51187781745/job/158098708731) | `cargo fmt --all -- --check` | **Succès** |
| [Linux (stable)](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51187781745/job/158098708184) | `cargo test --all-targets`, puis `cargo clippy --all-targets -- -D warnings`, puis `cargo build --release` | **Succès** |
| [Windows (stable)](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51187781745/job/158098709020) | `cargo test --all-targets`, puis `cargo clippy --all-targets -- -D warnings`, puis `cargo build --release` | **Succès** |

Ces conclusions sont des observations directes des checks GitHub. Le test `defaults_are_five_minute_saves` vérifie que la configuration par défaut utilise `Duration::from_secs(300)`. Le test `command_line_overrides_are_parsed` conserve la substitution par 10 secondes. Les tests existants sur l’état `dirty` et les clics survenant pendant une sauvegarde restent inchangés.

La présente consignation documentaire crée une nouvelle tête. Ses trois checks doivent être verts avant fusion ; leurs résultats sont visibles dans la PR #5. Ces preuves automatiques ne valident ni le délai réel observé sur une machine, ni l’absence de réécriture interactive, ni la sauvegarde finale à la fermeture.

## Révision fonctionnelle vérifiée

- Commit : `e137b19b7b5b024ca78f1e346011fddb028775f7`.
- [PR #4 : politique de filtrage des clics](https://github.com/kiaraapipi/iwd-strike-counter/pull/4).
- Date des checks : 22 décembre 2026.

| Job | Commandes exécutées | Conclusion lue sur `e137b19` |
| --- | --- | --- |
| [Format Rust](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51183727845/job/158084610515) | `cargo fmt --all -- --check` | **Échec** : deux différences `rustfmt`, corrigées dans le commit suivant |
| [Linux (stable)](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51183727845/job/158084610379) | `cargo test --all-targets`, puis `cargo clippy --all-targets -- -D warnings`, puis `cargo build --release` | **Succès** |
| [Windows (stable)](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51183727845/job/158084609972) | `cargo test --all-targets`, puis `cargo clippy --all-targets -- -D warnings`, puis `cargo build --release` | **Succès** |

Ces conclusions sont des observations directes des checks GitHub. Le correctif de formatage ne change pas la logique. La tête finale de la PR doit obtenir trois succès avant fusion ; ses résultats sont consignés dans la PR #4.

## Historique précédent

La PR #2 avait déjà obtenu des checks verts sur `83cee55745a1ae569dfd374952d11127ce3f0536`, puis la PR documentaire #3 sur `941a7f3b6b7448b1a22a8cc94c08df18badb201f`. Ces résultats historiques ne remplacent pas ceux de la présente branche.

## Politique de capture testée automatiquement

- Les tests comptent deux notifications `DOWN` dans les séquences de double-clic et n’ajoutent pas les messages `DBLCLK`.
- Les tests rejettent les indicateurs Windows `LLMHF_INJECTED` et `LLMHF_LOWER_IL_INJECTED`, ainsi qu’une donnée de hook absente.
- Ces tests, Clippy et les builds release ont réussi dans les jobs Linux et Windows de `e137b19`.
- Sous Linux, les clics injectés ne sont pas filtrés. La limite est acceptée et documentée, car `InputEvent` ne porte pas d’indicateur équivalent et `uinput` peut déclarer un bus USB.

## Limites de ces preuves

- Les runners automatisés ne constituent ni une session interactive, ni une souris physique, ni une validation sur le PC Bazzite de l’utilisateur.
- La séquence Windows réelle reste à observer pour confirmer que le double-clic produit deux notifications `DOWN` comptées et exactement +2, sans ajout d’un message `DBLCLK`.
- La capture Windows réelle, le filtrage interactif des clics injectés, le trousseau Windows, les performances du hook, la fermeture du thread et le positionnement de la fenêtre restent à valider.
- La validation Linux sur Bazzite, avec le matériel et le trousseau réels, reste nécessaire.
- Aucun binaire n’a été téléchargé depuis les runners et aucun ZIP de test n’a été publié.

## Prochaine validation

Exécuter les protocoles interactifs Linux et Windows avant de choisir une version à livrer.
