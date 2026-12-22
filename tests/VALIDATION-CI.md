# Validation CI du backend Linux et Windows

## Révision vérifiée

- Commit de tête de la branche de fonctionnalité : `83cee55745a1ae569dfd374952d11127ce3f0536`.
- [PR #2 : backend de capture Windows](https://github.com/kiaraapipi/iwd-strike-counter/pull/2).
- Commit de fusion dans `develop` : [`3223db9756c5cf45745f85c5a63fadfafbaec1`](https://github.com/kiaraapipi/iwd-strike-counter/commit/3223db9756c5cf45745f85c5a63fadfafafbaec1).
- Date des checks : 22 décembre 2026.

## Résultats rapportés par GitHub Actions

| Job | Commandes exécutées | Conclusion du job |
| --- | --- | --- |
| Format Rust | `cargo fmt --all -- --check` | Succès |
| Linux (stable) | `cargo test --all-targets`, puis `cargo clippy --all-targets -- -D warnings`, puis `cargo build --release` | Succès |
| Windows (stable) | `cargo test --all-targets`, puis `cargo clippy --all-targets -- -D warnings`, puis `cargo build --release` | Succès |

Ces conclusions sont des observations directes des checks GitHub. La conclusion `success` d’un job signifie que toutes ses étapes obligatoires ont réussi.

## Limites de ces preuves

- Les runners automatisés ne constituent ni une session interactive, ni une souris physique, ni une validation sur le PC Bazzite de l’utilisateur.
- La capture Windows réelle, le trousseau Windows interactif, les performances du hook, la fermeture du thread et le positionnement de la fenêtre restent à valider.
- Les messages `WM_LBUTTONDBLCLK` et `WM_RBUTTONDBLCLK` sont actuellement ignorés par le filtre. Le comportement attendu des doubles-clics reste à confirmer.
- La politique des clics injectés reste à trancher.
- La validation Linux sur Bazzite, avec le matériel et le trousseau réels, reste nécessaire.
- Aucun binaire n’a été téléchargé depuis les runners et aucun ZIP de test n’a été publié.

## Prochaine validation

Exécuter le protocole interactif sur les machines cibles, consigner les écarts et trancher les doubles-clics ainsi que les clics injectés avant de choisir une version à livrer.
