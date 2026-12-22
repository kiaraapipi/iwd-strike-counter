# Validation CI du backend Linux et Windows

## Dernière révision dont les checks ont été lus

- Commit de tête de la PR #2 : `83cee55745a1ae569dfd374952d11127ce3f0536`.
- [PR #2 : backend de capture Windows](https://github.com/kiaraapipi/iwd-strike-counter/pull/2).
- Commit de fusion dans `develop` : [`3223db9756c5cf45745f85c5a63fadfafafbaec1`](https://github.com/kiaraapipi/iwd-strike-counter/commit/3223db9756c5cf45745f85c5a63fadfafafbaec1).
- La PR documentaire #3, de tête `941a7f3b6b7448b1a22a8cc94c08df18badb201f`, a également reçu des checks verts avant sa fusion `c0526760fc55c678efe7b6d68cf3ba04bce77e79`.
- Date des checks : 22 décembre 2026.

| Job | Commandes exécutées | Conclusion du job sur les têtes citées |
| --- | --- | --- |
| Format Rust | `cargo fmt --all -- --check` | Succès |
| Linux (stable) | `cargo test --all-targets`, puis `cargo clippy --all-targets -- -D warnings`, puis `cargo build --release` | Succès |
| Windows (stable) | `cargo test --all-targets`, puis `cargo clippy --all-targets -- -D warnings`, puis `cargo build --release` | Succès |

Ces conclusions sont des observations directes des checks GitHub. Elles ne couvrent pas les nouveaux changements de la branche `feature/click-filtering-policy`. Les résultats de cette branche seront consignés après lecture effective de ses checks.

## Politique de capture en cours de validation

- Des tests sont écrits pour compter deux notifications `DOWN` dans les séquences de double-clic, ne pas ajouter les messages `DBLCLK`, et rejeter les indicateurs Windows `LLMHF_INJECTED` et `LLMHF_LOWER_IL_INJECTED`.
- Le filtre Windows rejette aussi une donnée de hook absente. Ce choix fail-closed doit être compilé et testé par la CI avant toute affirmation de réussite.
- Sous Linux, les clics injectés ne sont pas filtrés. La limite est acceptée et documentée, car `InputEvent` ne porte pas d’indicateur équivalent et `uinput` peut déclarer un bus USB.

## Limites de ces preuves

- Les runners automatisés ne constituent ni une session interactive, ni une souris physique, ni une validation sur le PC Bazzite de l’utilisateur.
- La séquence Windows réelle reste à observer pour confirmer que le double-clic produit deux notifications `DOWN` comptées et exactement +2, sans ajout d’un message `DBLCLK`.
- La capture Windows réelle, le filtrage interactif des clics injectés, le trousseau Windows, les performances du hook, la fermeture du thread et le positionnement de la fenêtre restent à valider.
- La validation Linux sur Bazzite, avec le matériel et le trousseau réels, reste nécessaire.
- Aucun binaire n’a été téléchargé depuis les runners et aucun ZIP de test n’a été publié.

## Prochaine validation

Lire les checks de la branche, puis exécuter les protocoles interactifs Linux et Windows avant de choisir une version à livrer.
