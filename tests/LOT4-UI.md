# Lot 4 : IHM native V2 candidate

## Statut à la rédaction

- Branche : `feature/lots3-4`, créée depuis `develop` au commit `517b3ef2274fb24fd4cb67393ad19c1032f9ce09`.
- Ce document est rédigé **avant le push groupé des lots 3 et 4**. Git, Cargo, Rustc, Rustfmt et Rustup sont absents de l’environnement local : aucun code Rust n’a été compilé ou exécuté ici.
- Le workflow `CI` ne se déclenche pas sur un simple push de `feature/*`. Une PR vers `develop` ou un `workflow_dispatch` explicitement autorisé sera nécessaire pour obtenir les preuves de compilation, de tests, de Rustfmt et de Clippy du nouveau commit.
- Les composants sont écrits avec des tests unitaires dans le code source, mais **ne sont pas encore câblés dans l’application vivante**. L’assemblage domaine, repository, réseau et IHM reste au lot 5.

## Implémentation écrite

### Cadre et panneaux

`src/panel.rs` définit la palette, les dimensions, les rayons, les espacements et la transition de 180 ms. `PanelKind` contient `Settings`, `Ranking` et `Inventory` ; `WidgetMode`, dans `widget_view.rs`, contient séparément `Compact` et `Normal`.

- Les panneaux sont mutuellement exclusifs et le nouveau attend la fin de fermeture de l’ancien.
- L’ancien panneau reste dessiné pendant cette transition afin d’éviter un écran vide.
- Le passage en Compact ferme Classement et Inventaire, mais conserve Paramètres, y compris comme destination d’une transition.
- `native_viewport_size` ajoute les marges transparentes de 64 px et `format_integer` groupe les chiffres avec une espace fine insécable.
- Paramètres reste à réutiliser depuis l’IHM existante lors de l’assemblage du lot 5.

### Classement

`src/ranking_view.rs` écrit le titre, les colonnes `place | pseudo | clics/h | clics`, les lignes locales et distantes, les rangs, les totaux et les taux.

- Les pseudos dupliqués reçoivent un suffixe formé des quatre derniers caractères de `instance_id`.
- Le tri utilise le total décroissant puis l’identifiant stable, dans le registre du lot 3.
- Hors ligne, seules les lignes locales explicitement présentes sont conservées et leurs rangs visibles sont recalculés.
- Les réordonnancements interpolent les positions pendant 280 ms ; les apparitions et les départs ont un fondu. Les identifiants stables conservent l’identité des animations.
- Les pairs en attente et les versions incompatibles ont des messages de diagnostic, sans entrer dans le classement.
- Le polling groupé est coordonné par `v2_ui.rs` ; aucun bouton Actualiser ou horodatage de synchronisation n’est ajouté à ce stade.

### Inventaire

`src/inventory_view.rs` écrit une grille de **quatre colonnes de 64 px**, avec des espacements de 12 px, un défilement interne et un overlay de détail **128 px**.

- Les hauteurs de départ sont 220 à 614 px pour la grille et 430 à 614 px pour le détail.
- Le détail se ferme par le bouton, le fond ou Échap.
- Seules les instances possédées aux identifiants stables connus `badge.v2.NN` et `badge-instance.v2.NN` sont affichées ; les objets génériques V3 et les définitions incohérentes sont ignorés par cette vue.
- Les entrées sont triées par `acquired_sequence` et les doublons de badge ne sont dessinés qu’une fois.
- Les 19 descriptions Rust sont comparées au Canvas de référence. Nyarace vaut 1 000 000 et Transcendance 2 000 000 ; les noms des PNG historiques sont inchangés.
- `src/badges.rs` expose les accesseurs `x64()` et `x128()` nécessaires aux vues, sans modifier les octets des PNG originaux.

### Widget et coordination

`src/widget_view.rs` écrit les contrôles Normal et Compact, le rang, le sac conditionnel, la coupe, la roue et le total adaptatif. En Compact, le sac et la coupe sont absents ; le rang et la roue restent. Le sélecteur Compact/Normal et les Paramètres restent à réutiliser lors de l’intégration.

`src/v2_ui.rs` coordonne les panneaux, les transitions, les vues et la cadence de polling : seul un Classement réellement ouvert en Normal accélère le polling.

## Tests écrits, non exécutés localement

Vingt-quatre tests `#[test]` sont présents :

- 6 dans `panel.rs` ;
- 5 dans `ranking_view.rs` ;
- 6 dans `inventory_view.rs` ;
- 3 dans `widget_view.rs` ;
- 4 dans `v2_ui.rs`.

Ils couvrent les géométries, les transitions, les rangs hors ligne, les réordonnancements et fondus de départ, le tri par acquisition, les identifiants d’inventaire, les seuils, les descriptions, le total adaptatif et la cadence de polling.

Le contrôle lexical Python et la comparaison automatisée des descriptions sont verts. Ils ne remplacent **ni la compilation, ni l’exécution des tests, ni Rustfmt, ni Clippy**.

## Limites et validations restantes

- Aucun rendu egui réel, screenshot, test interactif, mesure DPI, GPU ou audio n’a été validé.
- Aucune validation native Linux ou Windows n’est acquise ; les recettes interactives restent aux lots 6 et 7.
- La comparaison visuelle avec la maquette doit être faite après assemblage du lot 5 : dimensions, transitions, overlays, scrolling, états vides et erreur réseau.
- Le câblage vivant des contrôles dans `ClickerApp`, la modification du pseudo depuis Paramètres et le mode local réel restent au lot 5.
- Le lot 4 ne doit pas être déclaré recettes-validées tant que ces contrôles et le câblage vivant ne sont pas terminés.

## Références

- [Commit de base dans develop](https://github.com/kiaraapipi/iwd-strike-counter/commit/517b3ef2274fb24fd4cb67393ad19c1032f9ce09)
- [Workflow CI du dépôt](https://github.com/kiaraapipi/iwd-strike-counter/actions)
- [CDC 0.37](https://docs.google.com/document/d/1s2Vgz57nxcakFPE5m3rK6riykgYalGvx/edit?usp=drivesdk&ouid=113241019198746957329&rtpof=true&sd=true), section 9.3, lot 4.
- Maquette de comparaison : Canvas « iWD Strike Counter - Maquette V2 Classement & Inventaire ».
