# Acceptation Windows du prototype iWD Clicker Counter

**Statut :** protocole à exécuter sur une session Windows interactive. Aucune case n’est cochée dans l’environnement de rédaction.  
**Limite :** les tests unitaires et la compilation CI ne valident ni la souris physique, ni le hook réel, ni le trousseau interactif.

## A. Capture physique

- [ ] Un appui gauche ajoute exactement 1.
- [ ] Un appui droit ajoute exactement 1 au même total.
- [ ] Un double-clic gauche ajoute exactement 2, jamais 1 ni 3.
- [ ] Un double-clic droit ajoute exactement 2, jamais 1 ni 3.
- [ ] Les relâchements, mouvements, la molette et le bouton central n’ajoutent rien.
- [ ] La séquence réellement observée par le hook confirme deux notifications `DOWN` comptées, sans ajout d’un message `DBLCLK`.
- [ ] Après dix ouvertures et fermetures des Options, sans Reset, les clics physiques suivants augmentent encore exactement le total.
- [ ] Des clics pendant le panneau ouvert et pendant sa transition sont enregistrés ; le total affiché rattrape l’état partagé sans action sur Reset.

## B. Clics injectés

L’outil d’injection, le compte de test et le protocole seront approuvés séparément avant toute installation ou exécution.

- [ ] Un clic physique de référence ajoute exactement 1 avant le test d’injection.
- [ ] Un clic gauche injecté n’ajoute rien.
- [ ] Un clic droit injecté n’ajoute rien.
- [ ] Un double-clic injecté n’ajoute rien.
- [ ] Une injection depuis un processus de niveau d’intégrité inférieur n’ajoute rien, si ce cas peut être testé sans affaiblir la sécurité du compte.
- [ ] Un clic physique après les injections ajoute de nouveau exactement 1.
- [ ] Tout clic injecté encore compté est consigné comme un échec, sans contourner le filtre.

## C. Cycle de vie et persistance

- [ ] Le trousseau Windows fonctionne interactivement, sans repli en clair.
- [ ] L’aide indique `--save-interval-secs` avec un défaut de 300 secondes (5 minutes).
- [ ] Après des clics, une sauvegarde périodique est observée sans fermer l’application.
- [ ] Sans changement pendant plus de 5 minutes, aucune réécriture périodique n’est observée.
- [ ] Fermer immédiatement après des clics déclenche la sauvegarde finale, sans attendre le réveil périodique.
- [ ] Fermer sans changement depuis la dernière sauvegarde ne réécrit pas le fichier.
- [ ] La sauvegarde chiffrée et sa copie de récupération conservent le total.
- [ ] Fermer l’application arrête le comptage et le thread de capture.
- [ ] La performance du hook et le positionnement de la fenêtre sont consignés.

## D. Interface normale, déplacement et options

- [ ] La fenêtre fermée mesure **210 × 120 pixels à l’échelle 1**, le panneau **210 × 140 pixels** et la vue ouverte **210 × 260 pixels**, avec les bases logiques **168 × 96**, **168 × 112** et **168 × 208** et la conversion à la mise à l’échelle Windows consignée.
- [ ] Toute l’interface, textes et commandes compris, est agrandie de **25 %** sans second multiplicateur appliqué aux commandes natives.
- [ ] Le total, `CLICS`, `iWD`, Reset et la roue dentée restent visibles et utilisables.
- [ ] **Bug à rejouer :** les Options ne masquent ni le compteur ni la roue ; la croix et la roue restent accessibles et ferment chacune le panneau.
- [ ] Après fermeture des Options, les clics physiques continuent d’augmenter le total sans Reset ni redémarrage.
- [ ] Le visuel provisoire réduit est placé sous le compteur et les messages d’erreur restent lisibles ou accessibles par survol.
- [ ] Les coins arrondis sont transparents autour de la viewport, sans rectangle noir ou blanc résiduel.
- [ ] Glisser la zone `iWD` déplace la fenêtre fermée, puis le bloc complet lorsque le panneau est ouvert, lors de plusieurs essais successifs.
- [ ] Un clic sur la roue dentée la fait devenir rose et tourner de **35°**, sans ouvrir de fenêtre native secondaire.
- [ ] Le panneau se déploie vers le haut en **180 ms**, avec la même largeur, aucun écart et le compteur maintenu à sa position ; la fermeture suit le mouvement inverse.
- [ ] Plusieurs ouvertures et fermetures rapides ne font pas dériver le compteur et ne provoquent pas de scintillement ou de retard visible.
- [ ] Le glissement est indisponible pendant la transition, puis fonctionne depuis `iWD` et depuis la barre `Options` une fois le panneau ouvert.
- [ ] Près du bord supérieur et sur un second écran, la position réelle du panneau est consignée sans supposer de repli automatique sous la fenêtre.
- [ ] Le bouton Reset est rouge `#C8283C`, avec bord `#FF7E92` et survol `#E8374E`, tout en conservant la forme de la maquette et la confirmation intégrée.
- [ ] **Défaut à rejouer :** avec `Toujours au-dessus` coché, cliquer dans une autre application et vérifier si elle passe devant le compteur. Décocher puis recocher la case et consigner séparément l’état visuel et l’effet réel. Ne cocher une correction que si le défaut ne se reproduit plus.
- [ ] Le comportement avec un jeu fenêtré, borderless et plein écran est consigné sans garantie préalable.

**Tant que ce protocole n’est pas exécuté, le backend Windows reste compilé et testé automatiquement, mais pas validé interactivement.**
