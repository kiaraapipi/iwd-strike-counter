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

La fonctionnalité a été développée sur `feature/attached-ihm`, puis intégrée dans `develop` par la PR #11 et le commit de fusion `0a517aadcac057bf40f464ae26296e03c8e346b5`. La présente branche `release/0.1.0-test.3` part de cette base et ne modifie pas `src/app.rs`. Les éléments ci-dessous sont écrits dans le code, mais toutes les cases interactives restent décochées. Les checks de la feature ne remplacent ni les checks de cette release, ni les essais sur les machines cibles.

- [ ] Fenêtre principale de **168 × 96 points logiques**, avec coins arrondis et transparence native.
- [ ] Visuel provisoire réduit et placé **sous le compteur**, avec total formaté en français.
- [ ] Déplacement du bloc entier en glissant **iWD** ou la barre **Options**, hors transition animée.
- [ ] Roue dentée vectorielle rose et rotation de **35°** pendant l’ouverture.
- [ ] Panneau attaché de **168 × 112 points** au-dessus, déploiement et fermeture en **180 ms**, sans déplacer le compteur une fois la transition terminée.
- [ ] Reset rouge `#C8283C`, survol `#E8374E` et bord `#FF7E92`, avec confirmation compacte conservée.
- [ ] Option **Toujours au-dessus** limitée à la session, avec le défaut signalé explicitement conservé comme non résolu tant que les essais réels ne sont pas concluants.
- [ ] Compteur, capture, formats de données, trousseau, Reset logique et sauvegarde à 300 secondes inchangés.

## Limites à tester avant de cocher ces éléments

- Le déplacement et le positionnement initial dépendent du gestionnaire de fenêtres. Leur comportement réel doit être consigné sous KDE Wayland, X11 et Windows.
- Les commandes natives `InnerSize` et `OuterPosition` peuvent être appliquées avec un décalage. L’ancrage mémorisé doit être observé pendant toute l’animation, y compris lors d’ouvertures et fermetures répétées.
- La transparence des coins arrondis, le rendu vectoriel, les couleurs et la fidélité à la maquette doivent être contrôlés sur les deux systèmes. Une compilation CI ne prouve pas ce rendu.
- Le comportement près du bord supérieur, sur plusieurs écrans et pendant un déplacement doit être consigné ; aucun repli automatique sous la fenêtre n’est implémenté.
- **L’option « Toujours au-dessus » n’est pas corrigée dans cette candidate.** Elle envoie toujours la même demande `ViewportCommand::WindowLevel`. Le défaut doit être reproduit puis corrigé séparément, avec des essais sous Wayland, X11 et Windows, dans les gestes de focus et face à un jeu plein écran.
- L’option « Toujours au-dessus » est limitée à la session en cours dans cette implémentation. Sa persistance entre deux lancements reste une évolution possible.
- Les dimensions sont exprimées en points logiques. Leur conversion en pixels physiques avec la mise à l’échelle de l’écran doit être mesurée.

## Évolutions V1 suivantes

- Conserver le cycle de dix visuels et étudier le changement de visuel toutes les **2 000 clics**, sans modifier les paliers sonores provisoires de 1 000 et 10 000 clics.
- Charger les graphismes définitifs et le son lorsque leurs ressources seront validées.
- Mesurer RAM, CPU, FPS, frame times et latence dans les modes fenêtré, borderless et plein écran.
- Conserver les limites documentées : pas de filtrage fiable des clics injectés sous Linux dans ce prototype, pas de branchement à chaud des souris sous Linux et aucun secret ou sauvegarde réelle dans les paquets.

## Versions ultérieures

- **V2 :** compétition en réseau local avec découverte des instances, progression des autres joueurs, snapshots datés et signés, podium, pseudonymes et anti-triche à concevoir.
- **V3 :** pouvoirs liés aux paliers de 1 000 clics, avec coût, durée, cumul, équilibrage et anti-triche à définir.
