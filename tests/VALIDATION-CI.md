# Validation CI du backend Linux et Windows

## Candidates de test et nouvelle tête 0.1.0-test.2

- `0.1.0-test.1` a reçu une validation interactive partielle, suffisante à l’utilisateur pour une première version de test. La PR #6 l’a fusionnée dans `main` avec le commit `c3c40ff54e87f481cbe2fca0c63f0b8afb035eb3`. Les essais non réalisés ne sont pas des succès.
- Son report dans `develop` par la PR #7 a obtenu trois succès sur le run `51265528346` : [Format](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51265528346/job/158357604171), [Linux](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51265528346/job/158357604626) et [Windows](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51265528346/job/158357604538). Le commit de fusion est `2fb2e0e94a9312d0dfaf3099085c162f6f0f3d6d`.
- `0.1.0-test.2` part de ce commit. **Ses propres checks de Format, Linux et Windows doivent être lus sur sa tête de release.** Les succès de `0.1.0-test.1` ne sont pas transposés à la nouvelle IHM.
- Sur la tête initiale `7cce7435b139f6ad774d09b2c50c663d32817c8a`, les jobs [Linux](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51267189114/job/158363046339) et [Windows](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51267189114/job/158363045758) ont réussi. Le job [Format](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51267189114/job/158363046525) a signalé des différences `rustfmt`, corrigées avant la tête suivante. Cette tête initiale ne doit pas être présentée comme entièrement verte.
- Les artefacts Actions de test.1 n’ont pas pu être téléchargés ou inspectés avec le connecteur GitHub disponible. La même limite s’applique à test.2 : les noms et la présence des artefacts doivent être vérifiés dans l’interface GitHub, sans prétendre avoir contrôlé leurs binaires ici.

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
- Pour les jalons historiques ci-dessus, aucun binaire n’a été téléchargé depuis les runners. Cette phrase ne décrit pas les artefacts Actions ultérieurs des candidates de test.

## Prochaine validation

Exécuter les protocoles interactifs Linux et Windows avant de choisir une version à livrer.
