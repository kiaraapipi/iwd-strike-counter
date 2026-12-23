
## Validation du portage de la maquette IHM attachée

### Base et périmètre observé

- PR concernée : [PR #11](https://github.com/kiaraapipi/iwd-strike-counter/pull/11), branche `feature/attached-ihm` vers `develop`.
- Base de la branche : `develop` au commit `ffdf79397db5710fc8021ae08ca9958a8fd4f155`.
- Tête de code vérifiée : `176b7059ba64557f67ffe4ffb6b4fb755ba4f234`.
- Huit fichiers de code et de documentation diffèrent de la base préservée. `Cargo.toml` et `scripts/package_test_release.py` sont inchangés : aucun versionnement ni paquet de release n’appartient à cette PR.
- À cette tête de code, les **32 fichiers** de la copie locale et de la branche distante ont été comparés directement, sans différence de contenu ni fichier supplémentaire.
- La fonction `window_level` et l’option native `.with_always_on_top()` sont inchangées. Le défaut « Toujours au-dessus » signalé par l’utilisateur n’est donc pas présenté comme corrigé.

### Checks observés sur la tête de code `176b7059`

| Job | Commandes prévues par le workflow | Conclusion observée |
| --- | --- | --- |
| [Format Rust](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51281191530/job/158409163950) | `cargo fmt --all -- --check` | **Succès** |
| [Linux stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51281191530/job/158409163746) | `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release` | **Succès** |
| [Windows stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51281191530/job/158409163988) | `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release` | **Succès** |

[Run GitHub Actions complet](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51281191530).

Les premiers runs ont révélé des différences `rustfmt`, des avertissements de littéraux flottants et un test de bornes incorrect. Ils ont été corrigés sur la même branche `feature/*`. Aucun résultat de ces têtes intermédiaires n’est réutilisé comme preuve pour la tête finale.

### Commit documentaire et manifeste

Le présent document et la régénération de `SHA256SUMS.txt` créent une nouvelle tête documentaire. Les trois checks doivent être à nouveau verts sur cette tête avant fusion ; leurs résultats finaux sont consignés dans la PR #11.

Le manifeste couvre les **32 fichiers** autres que lui-même, soit **33 fichiers** au total après l’ajout de ce document. Sa vérification locale est exécutée avec `sha256sum -c SHA256SUMS.txt`.

### Limites explicites

- L’environnement local de rédaction ne contient ni `cargo`, ni `rustc`, ni `rustfmt`. Les résultats ci-dessus sont des observations directes des jobs GitHub, pas une compilation locale.
- Ces checks ne valident ni le rendu natif, ni la transparence des coins, ni la rotation ressentie, ni la fluidité réelle des 180 ms, ni l’ancrage pendant le redimensionnement, ni le glissement sous Linux ou Windows.
- Ils ne valident pas davantage la souris physique, les trousseaux interactifs, la persistance réelle ou le Reset sur les machines cibles.
- Les protocoles `tests/ACCEPTATION-LINUX.md` et `tests/ACCEPTATION-WINDOWS.md` restent à exécuter. Leurs cases interactives demeurent décochées.
- Aucune archive de cette branche de fonctionnalité ne doit être présentée comme une candidate à tester. Une release devra être créée depuis le nouveau `develop` après intégration de cette PR.
