# Roadmap V1 de iWD Strike Counter

## Chantier courant, `release/V1`

### Arbitrages des 2026-12-24 et 2026-12-26

- Conserver les **19 badges** et leurs seuils : **Nyarace à 1 000 000** et **iWD Transcendance à 2 000 000**. Le badge affiché est celui du plus haut palier atteint, sans cycle. Sous **500 clics**, le palier 00 n’a ni badge ni nom.
- Conserver les zones utiles **250 × 80** et **360 × 202 px**. Les Paramètres mesurent **360 × 614 px** ; pendant la confirmation du Reset, le panneau s’étend à **360 × 752 px** et son tiroir de **240 px** commence à **y = 512 px**, soit **102 px plus haut**, sans recouvrir `open here`. Les viewports ouvertes sont **488 × 944** en Normal et **488 × 822** en Compact ; avec confirmation, elles atteignent **488 × 1082** et **488 × 960**.
- En Compact avec badge : **badge 64 px | total adaptatif | roue 38 px**, centrés verticalement. En Normal : badge **128 px** à gauche, total à droite centré verticalement, `CLICS` juste en dessous et nom en bas à droite.
- Rangs 1 à 11 Classiques sans halo ajouté, rangs 12 à 18 Ultra Collector avec lumière blanche animée et intensité progressive, rang 19 Ultime avec double halo rose.
- Le mode admin est compilé depuis `develop`, `feature/*` et `release/*`, jamais depuis `main`, `master` ou une source sans branche éligible. Pour une PR, la branche source fait foi. `--allow-total-edit` exige un `--data-dir` explicite vers un dossier neuf et jetable.
- La capture native reste active partout et reste l’unique source d’incrémentation : chaque clic physique compte exactement une fois, y compris dans les Options admin, sur la roue, la croix, `open here`, Reset et le clavier mécanique. L’IHM n’ajoute plus de clic manuel et ne suspend plus la capture pendant ces écrans. Les clics dans les Options admin comptent aussi, y compris Appliquer et la fermeture ; ce comportement reste à valider interactivement.
- La confirmation du Reset compare la saisie au total vivant au moment où CONFIRMER est traité. Pendant la confirmation, la croix et la roue ferment les Paramètres et annulent le flux ; seules les écritures en cours verrouillent ces fermetures.
- Jouer `homm3-levelup.wav` pour les badges **Classiques**, `win-battle.mp3` pour les **Ultra Collector** et `win-scenario.mp3` pour l’**Ultime**. Les transitions du total partagé vivant déclenchent le son, pour un clic natif comme pour une saisie admin. Une saisie directe qui saute plusieurs paliers, ou plusieurs paliers coalescés entre deux rafraîchissements, ne joue que le son du plus haut. Une diminution ou un total identique ne joue rien.
- Conserver sous le sélecteur Compact/Normal l’interrupteur **« Activer les sons de passage de palier »**, actif par défaut pour la session et indépendant de l’alarme du couvercle.
- Les deux anciennes alarmes et leurs boucles sont supprimées. `Alarme-3x-atelier.wav`, qui contient déjà trois alarmes, est lu **une seule fois** à l’ouverture par `open here`, sans boucle. Il est interrompu lors de toute fermeture effective du couvercle ou du flux Reset, notamment lorsque `open here` ferme le couvercle, lorsque les Options sont fermées, ce qui referme tout le flux, et après un Reset réussi. Ouvrir la confirmation ou échouer le Reset ne demande pas l’arrêt de l’alarme ; la lecture en cours suit son cours sans boucle. Ce comportement est implémenté, mais reste à valider à l’oreille sur Linux et Windows.
- En Normal, toute la bande haute disponible, hormis la roue et sa petite marge, lance le déplacement. Une ligne discrète la sépare de la zone basse, qui reste affichage seul et ne lance aucun glissement. Le Compact conserve son comportement antérieur.
- Conserver les anciens paliers logiques de **1 000** et **10 000 clics** sans leur ajouter de son.
- Valider les correctifs, les badges, les sons et le Reset sur machines Linux et Windows avec [tests/ACCEPTATION-V1-BADGES.md](tests/ACCEPTATION-V1-BADGES.md). Le compteur figé sous Linux reste un diagnostic evdev séparé : les ouvertures refusées et le nœud réellement capturé doivent être relevés avant toute modification des droits. Aucun push sans revue du diff et accord explicite, aucun merge sans autorisation séparée.

Les sections suivantes conservent l’historique et la référence v0.3 ; leurs anciens cycles de dix visuels décrivent cette base, pas le chantier courant.

## Base validée et état Git

- La candidate `0.1.0-test.1` a été validée sur les essais explicitement cochés, puis fusionnée dans `main` par la [PR #6](https://github.com/kiaraapipi/iwd-strike-counter/pull/6). Les essais non réalisés ne sont pas considérés comme validés.
- `release/0.2` a été intégrée dans `develop` par la [PR #18](https://github.com/kiaraapipi/iwd-strike-counter/pull/18), avec le commit de fusion `cc59805265e27a7ae419842c365ca90ee69d70fd`.
- Le développement v0.3 de `feature/v0.3-ui` a été intégré dans `develop` par la [PR #19](https://github.com/kiaraapipi/iwd-strike-counter/pull/19) après les cinq checks verts sur sa tête exacte.
- La candidate `release/0.3` a ensuite été fusionnée dans `main` par la [PR #20](https://github.com/kiaraapipi/iwd-strike-counter/pull/20) après le feu vert explicite. La [PR #21](https://github.com/kiaraapipi/iwd-strike-counter/pull/21) a synchronisé `develop` depuis `main`, base de la présente branche `feature/badges`.
- Les anciennes dimensions **210 × 120**, **210 × 140** et **210 × 260** appartenaient à la candidate 0.2. Elles ne sont plus la référence de la v0.3.

## Référence IHM v0.3 validée dans la maquette

- Normal : **360 × 202 px**, avec total lisible, libellé `CLICS`, signature **iWD!**, roue dentée et graphisme sous le compteur.
- Compact : **250 × 80 px**, avec uniquement le total en très grand et la roue de **38 px**, alignés horizontalement et centrés verticalement.
- Paramètres : **360 × 560 px**, attachés au-dessus dans la même viewport native, sans déplacer le compteur. En Compact, le panneau déborde de **55 px** de chaque côté dans la zone utile.
- Les zones utiles sont complétées par **64 px transparents par côté** pour les ombres. Les viewports natives attendues sont **488 × 330** en Normal fermé, **378 × 208** en Compact fermé, **488 × 890** en Normal ouvert et **488 × 768** en Compact ouvert.
- La position initiale conserve **16 px entre le compteur visible et les bords droit et inférieur de l’écran**. Les marges transparentes peuvent dépasser de l’écran.
- Seule la roue ouvre les paramètres. Le sélecteur **Compact / Normal** se trouve dans les paramètres, et le Reset y reste protégé.
- Dix représentations abstraites en Normal uniquement, avec un cycle de **2 000 clics**. Les images définitives ne sont pas attendues pour cette version.
- Reset couvert par un couvercle en verre épais, deux charnières apparentes et un bouton **open here** de **104 × 32 px**. Rotation 3D de **0 à 105°** en **700 ms**, perspective **900**, puis confirmation par saisie de la valeur courante exacte.
- Toutes les animations sont jouées, y compris lorsque le système demande une réduction des animations.
- Nom visible **iWD Strike Counter**, sans migration spontanée des identifiants techniques ou des sauvegardes.

## Implémentation intégrée dans `release/0.3`

Ces points décrivent le code présent, pas leur validation sur machine :

- layouts Compact, Normal et Paramètres, marges transparentes de 64 px, ancrage du compteur visible et débord Compact utile de 55 px ;
- position initiale calculée sur le compteur visible pour conserver 16 px avec les bords de l’écran, les marges transparentes pouvant dépasser ;
- sélecteur de mode, roue seule pour ouvrir les Options et transitions demandées ;
- quatre graisses **Lato 400/700/800/900**, replis de graisses et chiffres tabulaires ;
- roue, Power et coche vectoriels originaux, sans reprise des assets **nucleo-sharp** ;
- dix graphismes abstraits et cycle logique de 2 000 clics ;
- couvercle OpenGL, quatre shaders GLSL 3.30, flou à 17 échantillons en deux passes, rotation 3D, gyrophare et confirmation du Reset ;
- hauteur du formulaire calculée à partir des textes Lato, avec largeur maximale de 300 px ;
- suspension de la capture pendant la confirmation sensible uniquement ;
- nom visible, toujours-au-dessus **désactivé au lancement** sur demande utilisateur du 2026-12-24 et diagnostic OpenGL 3.3 / GLSL 3.30 ;
- conservation de la capture, du stockage chiffré, des sauvegardes à 300 secondes et des paliers logiques 1 000/10 000.

## Arbitrages utilisateur enregistrés

- Le 2026-12-24, valider le rendu général tout en demandant trois corrections : capture Linux, roue moins proche d’un gouvernail et toujours-au-dessus désactivé au démarrage. Après les cinq checks verts, l’utilisateur autorise la fusion dans `develop` et `release/0.3` pour un second test, pas la publication finale sur `main`.
- Ajouter des marges transparentes plutôt que recadrer les ombres. L’implémentation retient **64 px par côté**, au-delà des débordements mesurés de 42 px latéralement, 56 px vers le haut et 60 px vers le bas.
- Privilégier **X11/XWayland** pour les tests Bazzite, puis tester Wayland natif séparément.
- Pour les essais V1, retenir une option de lancement avec dossier jetable explicite, intégrée à `feature/badges`, et une saisie du total accompagnée du badge et de son animation. Ne jamais utiliser une copie de la sauvegarde réelle.
- Le 2026-12-24, déplacer le compteur Normal à droite du badge sur son axe horizontal, réduire et descendre le nom, fixer les deux derniers seuils à 1 000 000 et 2 000 000, animer les halos avec une progression de luminosité et réserver le mode admin aux builds `develop`/`feature/*`. Le comportement de BG3 en plein écran reste un point technique séparé, non validé.
- Le 2026-12-24, après le retour interactif sur le build de badges, recentrer le chiffre Normal verticalement sur la fenêtre plutôt que sur le badge, placer `CLICS` juste en dessous et adapter la police à la longueur du total.
- Figer les dix graphismes abstraits actuels pour la v0.3.
- Jouer toutes les animations même lorsque le système demande leur réduction.

## Corrections écrites et validations visuelles restantes

La reproduction n'est pas déclarée pixel-identique. Les limites sont détaillées dans [docs/v0.3-rendering-spike.md](docs/v0.3-rendering-spike.md) :

- le couvercle et la confirmation sont prévus dans un panneau opaque et copient le framebuffer applicatif déjà dessiné. Une capture du bureau n’est pas a priori nécessaire, mais cet invariant et le flou restent à comparer visuellement ;
- les marges transparentes de 64 px sont écrites pour les ombres externes. Leur rendu et l’absence de clipping restent à valider, ainsi que le comportement natif DWM/KWin ;
- le flou à 17 échantillons et le tri par profondeur moyenne approchent le flou CSS et `preserve-3d`, sans équivalence pixel par pixel démontrée ;
- les vignettes, dégradés, ombres internes et compositions alpha restent à comparer visuellement ;
- le positionnement, le glissement et le toujours-au-dessus ne sont pas garantis sous Wayland natif.

Chaque point doit être corrigé puis comparé sur machine, ou faire l’objet d’une dérogation explicite.

## Portes automatisées avant intégration

La tête exacte de la PR #19 a obtenu les checks **Format**, **Linux stable**, **Windows stable**, **Linux Rust 1.75** et **Windows Rust 1.75**, tous avec le `Cargo.lock` commité et `--locked` pour les builds, avant sa fusion. La candidate `release/0.3` doit obtenir ces mêmes cinq checks sur sa propre tête avant la distribution de ses ZIP. Les résultats datés restent dans les checks des PR plutôt que dans ce document, pour ne pas les rendre obsolètes à chaque commit.

## Validations interactives de référence v0.3

- [ ] Corrections de capture, de roue et de toujours-au-dessus comparées interactivement sur Bazzite avec X11/XWayland lors du second test de `release/0.3`.
- [ ] Diagnostic OpenGL, GPU, pilote, compositeur, DPI et backend réel consignés.
- [ ] Dimensions utiles et natives, marges de 64 px, transparence, absence de clipping, ancrage, glissement et écrans multiples validés.
- [ ] Comportement de clic des marges transparentes consigné, sans interception invisible non arbitrée.
- [ ] Capture physique, double-clics, clics pendant les Options et reprise après confirmation validés.
- [ ] Cycle des dix visuels aux limites 2 000 clics validé, sans graphisme en Compact.
- [ ] Couvercle, charnières, gyrophare, Reset incorrect, annulation et Reset réussi validés.
- [ ] Toutes les animations observées même avec le réglage système de réduction des animations.
- [ ] Persistance, copie de récupération, nouvelle époque et suppression de l’ancienne clé validées.
- [ ] Toujours-au-dessus vérifié désactivé au lancement, puis testé dès sa première activation et avec d’autres fenêtres ou jeux.
- [ ] Mémoire maximale et CPU moyen mesurés au repos, pendant le comptage et pendant les animations.
- [ ] Cibles **RSS ≤ 40 Mo** et **CPU ≤ 0,5 %** comparées aux mesures, sans présomption de réussite.
- [ ] Protocole Windows interactif exécuté avant de déclarer Windows validé.

Les protocoles détaillés sont [tests/ACCEPTATION-LINUX.md](tests/ACCEPTATION-LINUX.md) et [tests/ACCEPTATION-WINDOWS.md](tests/ACCEPTATION-WINDOWS.md).

## Chemin autorisé pour `release/0.3` le 2026-12-24

L’utilisateur a explicitement autorisé l’intégration puis une candidate de second test après les corrections de capture, de roue et de toujours-au-dessus. Le chemin GitFlow est :

1. corrections sur `feature/v0.3-ui`, cinq checks verts avec Rust 1.75 et `--locked`, puis revue de la tête exacte ;
2. fusion de la PR #19 dans `develop` ;
3. création de `release/0.3` depuis le nouveau `develop` ;
4. sur cette release uniquement : **0.3.0**, `PACKAGE_VERSION` **0.3**, notes de version, packaging et correctifs de release ;
5. ZIP versionnés et SHA-256 produits par la CI, puis second essai interactif des trois corrections et mesures restantes.

Cette autorisation ne déclare aucune correction validée sur machine. Aucune fonctionnalité ne doit être déplacée sur `release/*`. Toute fusion vers `main`, tout tag et toute publication finale demandent le feu vert explicite de l’utilisateur après le second test.

## Limites transverses conservées

- Sous Linux, `evdev` ne fournit pas un filtrage fiable des clics injectés et les souris ne sont pas réénumerées à chaud.
- Sous Wayland natif, positionnement, glissement et toujours-au-dessus dépendent des capacités du compositeur. Une règle KWin `keepAbove` peut être nécessaire. Le niveau natif `AlwaysOnTop` ne garantit rien contre un jeu en plein écran exclusif ; BG3 en borderless doit être testé séparément.
- Les événements logiques 1 000/10 000 sont conservés sans son ajouté ; les sons de badges utilisent les transitions du total partagé et `SoundBoard`.
- Les mesures du processus ne couvrent ni FPS, ni frame times, ni latence en jeu. Sous Windows, `WorkingSet64` n’est pas assimilé silencieusement au RSS Linux.
- V2 reste la compétition en réseau local avec découverte des instances, progression, snapshots datés et signés, podium, pseudonymes et anti-triche à concevoir.
- V3 reste les pouvoirs liés aux paliers, avec coût, durée, cumul, équilibrage et anti-triche à définir.
