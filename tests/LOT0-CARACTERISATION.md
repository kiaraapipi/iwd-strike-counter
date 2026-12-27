# Lot 0 : base et caractérisation du Reset V1

> **Situation consolidée pour la finalisation des lots 0 à 2 :** les cinq tests de cette passe sont inclus dans la tête `f120778`, dont les jobs Linux et Windows stable sont verts dans le [run 52115194382](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/52115194382). Les 18 recettes interactives ci-dessous restent non cochées, et les jobs Rust 1.75 ignorés sur la PR ne valent pas validation. Le texte historique conserve l’état de rédaction initial.

**Date de rédaction :** 27 décembre 2026.  
**Périmètre autorisé :** lot 0 ; push sur `feature/v2-lan-network-rebased` et CI GitHub autorisés par l’utilisateur le 27 décembre 2026, sans merge, tag, release ou suppression de données utilisateur.  
**Statut :** lot commencé, non terminé. Cette version est figée avant le push CI ; aucun test Rust n’a été compilé ou exécuté dans l’environnement local de rédaction. Les résultats CI seront consignés séparément après lecture des checks.

## 1. Base de référence relue

- Branche distante : `feature/v2-lan-network-rebased`.
- [PR #29](https://github.com/kiaraapipi/iwd-strike-counter/pull/29) : ouverte, en brouillon, non fusionnée, `mergeable_state: clean`.
- Tête : `6db4b5417fbb415fc48337ec3d51a530b1adacc7`.
- Base `develop` : `2ca0be26131794fe2f878bef3890f65e98723b21`.
- Fichiers de la PR : `src/main.rs` et `src/net.rs`, un commit, 2 422 ajouts et 3 suppressions.
- Checks : aucun check run et aucun status remonté ; l’état combiné est `pending`.
- Aucun check vert n’est donc revendiqué.

La copie de travail a été créée séparément des fichiers de référence. Les empreintes Git ont été comparées au commit de tête pour les fichiers présents parmi les sources, les tests, la documentation, le packaging, les scripts, les fichiers racine, les polices, les workflows et les 38 PNG. Ces contenus correspondent. Les modes de fichiers de la copie locale ne constituent pas une preuve de fidélité Git.

Trois fichiers distants n’ont pas pu être récupérés par le connecteur :

- `.github/v1-badges-dev-result.md`, rapport de développement non requis par le code applicatif ;
- `assets/sounds/Alarme-3x-atelier.wav.b64`, requis pour l’alarme ;
- `assets/sounds/win-scenario.mp3.b64`, requis pour le badge Ultime.

Aucun substitut, fichier vide ou asset reconstitué n’a été créé. La base locale n’est donc pas complète pour une compilation. Les binaires Git, Cargo, Rustc, Rustup et Rustfmt sont absents. Aucun dépôt Git local n’a pu être initialisé ; la copie de travail conserve seulement les fichiers et les différences présentes.

## 2. Tests automatisés ajoutés

Tous les tests de cette section sont **ajoutés mais non exécutés**. Leur présence ne prouve ni compilation, ni réussite, ni format Rust validé.

### Clavier et géométrie

Nouveau test dans `src/app.rs` :

- `reset_keyboard_has_eleven_non_overlapping_keys_and_a_full_height_confirm` : onze touches sans chevauchement, zéro large et CONFIRMER sur toute la hauteur du clavier.

Tests existants conservés et intégrés à la caractérisation :

- `validated_dimensions_are_exact` ;
- `reset_layout_extends_the_panel_without_moving_the_counter` ;
- `reset_tray_matches_the_validated_mockup_and_clips_closed` ;
- `reset_display_compresses_from_six_to_twenty_digits` ;
- `reset_confirmation_requires_the_exact_current_total`.

### Ordre capture, CONFIRMER et comparaison

Nouveaux tests dans `src/app.rs` :

- `captured_click_updates_the_live_total_used_by_confirmation` : utilise le vrai `capture::record_click`, vérifie le passage de 504 à 505 et la comparaison sur cette valeur vivante. Il vérifie une précondition logique, pas l’ordre réel des événements natifs. L’absence de clic manuel ajouté dans `confirm_reset` est un constat statique distinct.
- `lot0_characterization_capture_can_arrive_after_the_confirmation_read` : **caractérisation d’un risque actuel, pas un critère de validation**. Il matérialise une capture arrivée après la lecture du total, alors que la valeur lue reste ancienne.

Nouveau test dans `src/saver.rs` :

- `lot0_characterization_click_during_reset_is_currently_overwritten` : **caractérisation d’un risque actuel, pas un critère de validation**. Un trousseau de test bloque la suppression de l’ancienne clé pendant `storage.reset`, un clic est capturé, puis le test est conçu pour observer l’écrasement actuel par `apply_reset`.

Ces deux caractérisations de concurrence devront être replacées par des tests d’acceptation exigeant le séquencement validé au lot 1. Elles ne doivent pas être utilisées pour figer les défauts comme comportement souhaitable.

### Sons et alarme

Nouveau test dans `src/app.rs` :

- `every_badge_threshold_selects_only_its_own_sound_transition` : pour chacun des 19 seuils, sélectionne le son du palier franchi et refuse un son sur total identique ou diminution.

Tests existants conservés :

- `badge_sound_transition_handles_jumps_and_replays` ;
- `rarity_maps_to_the_requested_sound` ;
- `embedded_wav_has_a_riff_wave_header` ;
- `embedded_cover_alarm_has_a_riff_wave_header` ;
- `embedded_mp3s_have_a_valid_header` ;
- `embedded_sounds_decode_to_nonempty_samples` ;
- `cover_alarm_starts_on_opening_and_stops_on_every_close` ;
- `silent_board_is_safe_without_an_output_device`.

Aucun de ces tests ne valide une écoute réelle, l’absence de boucle perçue ou l’arrêt audio sur une machine Linux ou Windows.

## 3. Contrôles statiques réellement exécutés

Un script Python local a été exécuté le 27 décembre 2026. Il a confirmé les points suivants, sans compiler ni exécuter le code Rust :

- seuls `src/app.rs`, `src/saver.rs` et le présent rapport diffèrent de la copie de référence ; aucun fichier n’a été supprimé ;
- les deux diffs Rust sont des insertions seules, avec 93 lignes dans `app.rs` et 79 dans `saver.rs` ; la relecture ciblée les situe dans les modules `#[cfg(test)]` ;
- chacun des cinq nouveaux noms de test apparaît exactement une fois comme fonction ;
- un comptage simple trouve un nombre égal de parenthèses, crochets et accolades ouvrants et fermants ; ce contrôle numérique n’est ni un parseur Rust ni une preuve syntaxique ;
- les 18 cases du protocole sont non cochées et le rapport ne contient ni tiret cadratin ni tiret demi-cadratin ;
- les deux fichiers audio Base64 disponibles ont été décodés en mémoire : `homm3-levelup.wav` fait 149 910 octets et `win-battle.mp3` 88 860 octets, avec des SHA-256 identiques aux références et des en-têtes RIFF/WAVE et ID3 reconnus. Les deux autres fichiers restent absents. Aucune écoute, aucun décodage de samples Rodio et aucune validation audio native n’ont été réalisés ;
- des recherches textuelles ont retrouvé les invariants scriptés sur la lecture du total, l’envoi du Reset, l’absence de `register_click` dans `confirm_reset`, la fermeture du couvercle, l’indépendance textuelle de l’alarme au toggle, l’ordre `storage.reset` puis `apply_reset` et les constantes de dimensions. Ces présences textuelles ne démontrent pas le comportement dynamique.

## 4. Constats statiques à traiter au lot 1

1. `ClickerApp::confirm_reset` lit le total partagé, relâche le verrou, compare puis envoie `SaveCommand::Reset`. Une capture peut arriver entre la lecture et la transaction. Réciproquement, cet extrait ne garantit pas que le clic CONFIRMER capturé a déjà incrémenté le total avant la lecture. Les tests ajoutés matérialisent les deux ordres logiques possibles, sans exécuter ni démontrer l’ordonnancement natif réel. L’ordre atomique exigé n’est donc pas démontré.
2. `saver::reset` lit l’ancienne époque, exécute `storage.reset` hors du verrou partagé, puis appelle `apply_reset`. Un clic capturé pendant l’écriture est actuellement remplacé par le snapshot de Reset.
3. Le chemin nominal n’ajoute pas de clic manuel dans l’IHM : `record_click` incrémente l’état partagé avant la notification graphique. Cette revue statique ne supprime pas le risque de course ci-dessus.
4. Une confirmation incorrecte retourne avant l’envoi de `SaveCommand::Reset`, conserve `confirming` et ne demande pas l’arrêt de l’alarme.
5. `clear_reset_flow` referme le couvercle et demande l’arrêt de l’alarme. `close_options` utilise ce chemin, y compris après un Reset réussi.
6. `play_cover_alarm` ne consulte pas `tier_enabled` : l’alarme est structurellement indépendante du toggle des sons de badges. Cela reste à vérifier à l’oreille.
7. Les constantes lues correspondent aux cibles V1 : Paramètres 360 × 614 px, confirmation 360 × 752 px, tiroir 240 px, 20 chiffres, marge 64 px, viewports 488 × 1082 px en Normal et 488 × 960 px en Compact avec confirmation.

Aucun de ces constats n’a été corrigé pendant le lot 0. Aucun comportement de production n’a été modifié : les modifications de `app.rs` et `saver.rs` ajoutent uniquement du code dans leurs modules `#[cfg(test)]`.

## 5. Protocole interactif à exécuter plus tard

Les cases ci-dessous restent volontairement non cochées. Exécuter Linux et Windows séparément, avec un dossier `--data-dir` jetable et sans ouvrir le vrai `counter.v1` en écriture.

### A. Total vivant et clavier

- [ ] Noter le total `T` à l’apparition du clavier, sans autre clic parasite.
- [ ] Saisir `N` chiffres sans correction. Avec la capture active et sans autre clic, vérifier que la cible au moment de CONFIRMER est `T + N + 1`.
- [ ] Vérifier que chaque chiffre, BACKSPACE et CONFIRMER ajoute exactement un clic capturé, jamais un second clic IHM.
- [ ] Vérifier qu’une correction par BACKSPACE modifie à la fois la saisie et le total vivant à anticiper.
- [ ] Vérifier les zéros initiaux, la limite de 20 chiffres, le refus d’une valeur vide, incorrecte ou supérieure à `u64::MAX`.
- [ ] Après une valeur incorrecte, vérifier que le flux reste ouvert, que le total conserve le clic CONFIRMER et que l’alarme n’est pas arrêtée par cette erreur.
- [ ] Réussir le Reset et vérifier le total zéro, la fermeture des Options, la nouvelle époque et l’absence de double comptage.

### B. Concurrence à observer et journaliser

- [ ] Répéter des clics juste avant, pendant et juste après CONFIRMER en relevant le total lu, le total persisté et le total après Reset.
- [ ] Répéter des clics pendant une sauvegarde et pendant la transaction Reset avec un mécanisme de test approuvé qui ralentit le stockage.
- [ ] Vérifier qu’aucun clic n’est perdu, compté deux fois ou rattaché à une ancienne époque.
- [ ] Conserver les journaux et ne pas cocher ce point sur la seule réussite du chemin nominal.

### C. Annulation, sons et alarme

- [ ] `open here`, la croix et la roue ferment le flux selon les règles V1, conservent le total hors Reset et arrêtent l’alarme.
- [ ] Ouvrir la confirmation n’arrête pas l’alarme.
- [ ] Écouter les trois sons de badges et `Alarme-3x-atelier.wav` sur le périphérique réel, y compris la fin naturelle sans boucle et chaque chemin d’arrêt.
- [ ] Vérifier que le toggle des sons de badges ne coupe pas l’alarme.

### D. Dimensions et DPI

- [ ] Mesurer les zones utiles et viewports à l’échelle 1, puis avec le DPI réellement configuré.
- [ ] Vérifier le tiroir à `y = 512 px`, `open here` visible, l’absence de recouvrement et le compteur ancré.
- [ ] Consigner séparément les résultats Linux et Windows, sans déduire l’un de l’autre.

## 6. Commandes restantes, non exécutées ici

Après récupération des deux enveloppes audio manquantes et installation des toolchains stable et 1.75 :

```bash
for f in assets/sounds/*.b64; do
  base64 -d "$f" > "${f%.b64}"
done
# Vérifier les quatre SHA-256 de référence avant toute compilation.
cargo +stable fmt --all -- --check
cargo +stable test --all-targets --locked
cargo +1.75.0 test --all-targets --locked
cargo +stable clippy --all-targets --locked -- -D warnings
```

## 7. Réseau différé et limite du lot 0

La revue de `net.rs` conserve pour les lots 3 à 6 les écarts déjà identifiés : protocole 1, total `clicks` unique, polling actuel 1 s fermé et 500 ms ouvert, absence des champs V2, du double compteur, du taux, de l’inventaire et de l’IHM. Aucune modification réseau n’a été faite pendant le lot 0.

Le lot 0 ne peut pas être déclaré terminé tant que la base complète, la toolchain, la compilation, les tests et les recettes Linux/Windows restent non exécutés. Les questions V3 bourse, marchand et pouvoirs ne bloquent pas ce lot.
