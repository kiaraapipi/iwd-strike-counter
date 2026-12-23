# Roadmap V1 de iWD Strike Counter

## Base validée et état Git

- La candidate `0.1.0-test.1` a été validée sur les essais explicitement cochés, puis fusionnée dans `main` par la [PR #6](https://github.com/kiaraapipi/iwd-strike-counter/pull/6). Les essais non réalisés ne sont pas considérés comme validés.
- `release/0.2` a été intégrée dans `develop` par la [PR #18](https://github.com/kiaraapipi/iwd-strike-counter/pull/18), avec le commit de fusion `cc59805265e27a7ae419842c365ca90ee69d70fd`.
- Le développement v0.3 est porté par `feature/v0.3-ui`, créée depuis cette base, et par la [PR #19](https://github.com/kiaraapipi/iwd-strike-counter/pull/19), encore en draft.
- Les anciennes dimensions **210 × 120**, **210 × 140** et **210 × 260** appartenaient à la candidate 0.2. Elles ne sont plus la référence de la v0.3.

## Référence IHM v0.3 validée dans la maquette

- Normal : **360 × 202 px**, avec total lisible, libellé `CLICS`, signature **iWD!**, roue dentée et graphisme sous le compteur.
- Compact : **250 × 80 px**, avec uniquement le total en très grand et la roue de **38 px**, alignés horizontalement et centrés verticalement.
- Paramètres : **360 × 560 px**, attachés au-dessus dans la même viewport native, sans déplacer le compteur. En Compact, le panneau déborde de **55 px** de chaque côté.
- Seule la roue ouvre les paramètres. Le sélecteur **Compact / Normal** se trouve dans les paramètres, et le Reset y reste protégé.
- Dix représentations abstraites en Normal uniquement, avec un cycle de **2 000 clics**. Les images définitives ne sont pas attendues pour cette version.
- Reset couvert par un couvercle en verre épais, deux charnières apparentes et un bouton **open here** de **104 × 32 px**. Rotation 3D de **0 à 105°** en **700 ms**, perspective **900**, puis confirmation par saisie de la valeur courante exacte.
- Toutes les animations sont jouées, y compris lorsque le système demande une réduction des animations.
- Nom visible **iWD Strike Counter**, sans migration spontanée des identifiants techniques ou des sauvegardes.

## Implémentation écrite sur `feature/v0.3-ui`

Ces points décrivent le code présent, pas leur validation sur machine :

- layouts Compact, Normal et Paramètres, ancrage du compteur et débord Compact de 55 px ;
- sélecteur de mode, roue seule pour ouvrir les Options et transitions demandées ;
- quatre graisses **Lato 400/700/800/900**, replis de graisses et chiffres tabulaires ;
- roue, Power et coche vectoriels originaux, sans reprise des assets **nucleo-sharp** ;
- dix graphismes abstraits et cycle logique de 2 000 clics ;
- couvercle OpenGL, quatre shaders GLSL 3.30, flou à 17 échantillons en deux passes, rotation 3D, gyrophare et confirmation du Reset ;
- hauteur du formulaire calculée à partir des textes Lato, avec largeur maximale de 300 px ;
- suspension de la capture pendant la confirmation sensible uniquement ;
- nom visible, toujours-au-dessus demandé au lancement et diagnostic OpenGL 3.3 / GLSL 3.30 ;
- conservation de la capture, du stockage chiffré, des sauvegardes à 300 secondes et des paliers logiques 1 000/10 000.

## Arbitrages visuels avant de pouvoir déclarer la maquette reproduite

La reproduction n'est pas déclarée pixel-identique. Les limites sont détaillées dans [docs/v0.3-rendering-spike.md](docs/v0.3-rendering-spike.md) :

- la copie du framebuffer peut ne pas capturer le bureau derrière les zones transparentes, contrairement au `backdrop-filter` CSS ;
- les ombres externes DWM/KWin ne sont pas explicitement supprimées et les ombres CSS peuvent dépasser la viewport validée ;
- le flou à 17 échantillons et le tri par profondeur moyenne approchent le flou CSS et `preserve-3d`, sans équivalence pixel par pixel démontrée ;
- les vignettes, dégradés, ombres internes et compositions alpha restent à comparer visuellement ;
- le positionnement, le glissement et le toujours-au-dessus ne sont pas garantis sous Wayland natif.

Chaque point doit être corrigé puis comparé sur machine, ou faire l’objet d’une dérogation explicite. Les ombres externes nécessitent en plus un arbitrage sur les marges transparentes ou les effets du gestionnaire de fenêtres.

## Validations restant à exécuter

- [ ] Checks Format, Linux et Windows verts sur la tête exacte de la PR #19.
- [ ] `Cargo.lock` compatible commité et builds **Rust 1.75.0 --locked** verts sous Linux et Windows.
- [ ] Arbitrages visuels réglés et comparaison interactive à la maquette sur Bazzite.
- [ ] Diagnostic OpenGL, GPU, pilote, compositeur, DPI et backend réel consignés.
- [ ] Dimensions physiques, transparence, ancrage, glissement et écrans multiples validés.
- [ ] Capture physique, double-clics, clics pendant les Options et reprise après confirmation validés.
- [ ] Cycle des dix visuels aux limites 2 000 clics validé, sans graphisme en Compact.
- [ ] Couvercle, charnières, gyrophare, Reset incorrect, annulation et Reset réussi validés.
- [ ] Toutes les animations observées même avec le réglage système de réduction des animations.
- [ ] Persistance, copie de récupération, nouvelle époque et suppression de l’ancienne clé validées.
- [ ] Toujours-au-dessus testé dès le lancement, après commutation et avec d’autres fenêtres ou jeux.
- [ ] Mémoire maximale et CPU moyen mesurés au repos, pendant le comptage et pendant les animations.
- [ ] Cibles **RSS ≤ 40 Mo** et **CPU ≤ 0,5 %** comparées aux mesures, sans présomption de réussite.
- [ ] Protocole Windows interactif exécuté avant de déclarer Windows validé.

Les protocoles détaillés sont [tests/ACCEPTATION-LINUX.md](tests/ACCEPTATION-LINUX.md) et [tests/ACCEPTATION-WINDOWS.md](tests/ACCEPTATION-WINDOWS.md).

## Porte de préparation de `release/0.3`

Après la fin de la liste convenue, les arbitrages requis et des checks verts sur la tête exacte, l’intégration de la PR #19 puis la préparation d’une candidate sont autorisées. Le chemin GitFlow est :

1. checks verts, y compris Rust 1.75 avec `--locked`, et revue de `feature/v0.3-ui` ;
2. fusion de la PR #19 dans `develop` ;
3. création de `release/0.3` depuis le nouveau `develop` ;
4. sur cette release uniquement : **0.3.0**, `PACKAGE_VERSION` **0.3**, notes de version, packaging et correctifs de release ;
5. ZIP versionnés et SHA-256 produits par la CI, puis essais interactifs et mesures avant de déclarer la candidate validée.

Aucune fonctionnalité ne doit être déplacée sur `release/*`, et aucun ZIP de test ne doit être présenté comme validé depuis la seule branche de fonctionnalité. Toute fusion vers `main` demande une validation interactive séparée.

## Limites transverses conservées

- Sous Linux, `evdev` ne fournit pas un filtrage fiable des clics injectés et les souris ne sont pas réénumerées à chaud.
- Sous Wayland natif, positionnement, glissement et toujours-au-dessus dépendent des capacités du compositeur. Une règle KWin `keepAbove` peut être nécessaire.
- `DisabledAudio` ne joue aucun son. Les événements 1 000/10 000 restent logiques tant que les ressources audio ne sont pas fournies.
- Les mesures du processus ne couvrent ni FPS, ni frame times, ni latence en jeu. Sous Windows, `WorkingSet64` n’est pas assimilé silencieusement au RSS Linux.
- V2 reste la compétition en réseau local avec découverte des instances, progression, snapshots datés et signés, podium, pseudonymes et anti-triche à concevoir.
- V3 reste les pouvoirs liés aux paliers, avec coût, durée, cumul, équilibrage et anti-triche à définir.
