# Roadmap V1 de iWD Strike Counter

## Base validée : 0.1.0-test.1

- Les essais explicitement cochés par l’utilisateur ont réussi sur la première version de test, avec un retour global positif.
- Tous les essais n’ont pas été réalisés ; les essais manquants ne sont pas considérés comme validés.
- L’utilisateur a validé cette première candidate et autorisé sa fusion dans `main`.
- La [PR #6](https://github.com/kiaraapipi/iwd-strike-counter/pull/6) contient le compte rendu détaillé et les retours initiaux.
- La capture Windows, les clics injectés, les performances et tous les comportements graphiques restent soumis aux protocoles d’acceptation.

## Retours IHM à intégrer dans la V1

Ces demandes proviennent directement des essais de `0.1.0-test.1` :

1. La fenêtre passe en arrière-plan lorsqu’on clique ailleurs.
2. Ajouter une option pour la laisser au-dessus des autres fenêtres, y compris pendant un jeu.
3. Ajouter un bouton en forme de roue dentée.
4. Ouvrir les options dans une fenêtre placée juste au-dessus de la fenêtre principale et accolée à elle.
5. Diviser la hauteur principale par deux, avec une hauteur maximale de 72 points logiques au lieu de 144.
6. Réduire la largeur d’environ 33 %, avec une cible de 168 points logiques au lieu de 252.
7. Réduire la place consacrée au visuel et le placer sous le compteur.
8. Permettre de déplacer la fenêtre au lieu de la laisser coincée au centre de l’écran.

## Arbitrage IHM validé dans la maquette

Les demandes ci-dessus sont conservées comme historique. La maquette interactive validée précise ensuite leur rendu :

- la hauteur de 72 points est augmentée de **33 %**, soit 95,76 points arrondis à **96 points** pour réserver la place du futur graphisme ;
- la fenêtre fermée mesure **168 × 96 points logiques** ;
- le panneau mesure **168 × 112 points**, avec la même largeur, sans écart et au-dessus de la fenêtre principale ;
- l’ensemble ouvert mesure **168 × 208 points** dans **une seule viewport native**, sans fenêtre d’options secondaire ;
- les coins sont arrondis, la roue dentée devient rose et s’incline de **35°**, et le panneau se déploie vers le haut en **180 ms** ;
- le bouton Reset utilise des couleurs d’arrêt d’urgence, sans imposer sa forme ;
- le défaut **Toujours au-dessus** reste ouvert : les autres fenêtres peuvent encore passer devant le compteur.

## Candidate 0.1.0-test.3 issue de `develop`

La fonctionnalité initiale a été développée sur `feature/attached-ihm`, puis intégrée dans `develop` par la PR #11 et le commit de fusion `0a517aadcac057bf40f464ae26296e03c8e346b5`. La release part de cette base. Les défauts trouvés pendant les essais sont maintenant traités sur des branches `bugfix/*` destinées à être fusionnées uniquement dans cette release. Les checks de la feature ne remplacent ni les checks de chaque correctif, ni les essais sur les machines cibles.

### Correctifs de la release, tous à valider interactivement

Les preuves automatiques et leurs limites sont consignées dans [tests/VALIDATION-BUGFIX-RELEASE.md](tests/VALIDATION-BUGFIX-RELEASE.md).

- [ ] Interface normale agrandie de **25 %** : **210 × 120 pixels** fermée, panneau **210 × 140** et ensemble ouvert **210 × 260** à l’échelle 1, avec coins arrondis et transparence native.
- [ ] Compteur incrémenté dans les threads de capture, indépendamment de la boucle graphique ; les clics continuent après les ouvertures et fermetures des Options.
- [ ] Options sans masquage du total, de Reset ou de la roue ; croix et roue accessibles pour fermer.
- [ ] Layout adaptatif conservant au moins **54 points logiques** au compteur lorsque la hauteur disponible le permet.
- [ ] Backend Linux `auto|x11|wayland`, panneau attaché sous X11/XWayland et repli intégré sous Wayland natif.
- [ ] Roue dentée vectorielle rose et rotation de **35°**, transition de **180 ms**, Reset rouge `#C8283C`, survol `#E8374E` et bord `#FF7E92`.
- [ ] Option **Toujours au-dessus** limitée à la session sous X11 et Windows, inactive sous Wayland natif ; le défaut initial reste à rejouer avant de déclarer une correction.
- [ ] Visuel provisoire réduit sous le compteur, total formaté en français, formats de données, trousseau, Reset logique et sauvegarde à 300 secondes conservés.
- [ ] Mode **normal/compact** exclu de ces bugfix : future branche `feature/*` seulement après intégration validée de la release dans `develop`.

## Limites à tester avant de cocher ces éléments

- Sous X11/XWayland et Windows, le déplacement et le positionnement initial dépendent du gestionnaire de fenêtres. Sous Wayland natif, le repli intégré désactive le glissement et ne promet pas de position native.
- Les commandes natives `InnerSize` et `OuterPosition` peuvent être appliquées avec un décalage sous X11 et Windows. L’ancrage mémorisé et la réserve minimale de **54 points** doivent être observés pendant toute l’animation, y compris lors d’ouvertures et fermetures répétées.
- La transparence des coins arrondis, le rendu vectoriel, les couleurs et la fidélité à la maquette agrandie doivent être contrôlés sur les deux systèmes. Une compilation CI ne prouve pas ce rendu.
- Le comportement près du bord supérieur, sur plusieurs écrans et pendant un déplacement doit être consigné. Sous Wayland natif, les textes secondaires peuvent être clippés tant que total, Reset, roue et fermeture restent accessibles.
- **Le défaut « Toujours au-dessus » doit être rejoué.** La sélection automatique de X11/XWayland et l’interrupteur inactif sous Wayland natif sont des corrections de conception, pas une preuve d’efficacité. Les essais doivent couvrir X11, Wayland, Windows, le focus, les règles KWin et les jeux plein écran.
- L’option « Toujours au-dessus » est limitée à la session en cours. Sa persistance entre deux lancements reste une évolution possible.
- Les cibles physiques à l’échelle 1 sont **210 × 120**, **210 × 140** et **210 × 260 pixels**. Leur conversion avec la mise à l’échelle réelle de Plasma ou Windows doit être mesurée.

## Évolutions V1 suivantes

- Conserver le cycle de dix visuels et étudier le changement de visuel toutes les **2 000 clics**, sans modifier les paliers sonores provisoires de 1 000 et 10 000 clics.
- Charger les graphismes définitifs et le son lorsque leurs ressources seront validées.
- Mesurer RAM, CPU, FPS, frame times et latence dans les modes fenêtré, borderless et plein écran.
- Conserver les limites documentées : pas de filtrage fiable des clics injectés sous Linux dans ce prototype, pas de branchement à chaud des souris sous Linux et aucun secret ou sauvegarde réelle dans les paquets.

## Versions ultérieures

- **V2 :** compétition en réseau local avec découverte des instances, progression des autres joueurs, snapshots datés et signés, podium, pseudonymes et anti-triche à concevoir.
- **V3 :** pouvoirs liés aux paliers de 1 000 clics, avec coût, durée, cumul, équilibrage et anti-triche à définir.
