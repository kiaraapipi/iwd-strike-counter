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

## Candidate 0.1.0-test.2

La fonctionnalité a été intégrée dans `develop` par la [PR #9](https://github.com/kiaraapipi/iwd-strike-counter/pull/9), avec le commit de fusion `ffdf79397db5710fc8021ae08ca9958a8fd4f155`. Cette release part de cette base et ne contient que le versionnement, les notes, le packaging et les documents de validation.

Sur la tête feature `2e10c3a96ac16f5ccf835d0f2456c7b0afa2205c`, le [run `51270449671`](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51270449671) a obtenu trois succès pour Format, Linux et Windows. Les checks propres à la release restent à lire séparément. Les éléments ci-dessous sont implémentés, mais **aucun n’est coché comme validé interactivement**.

- [ ] Fenêtre principale limitée à **168 × 72 points logiques**.
- [ ] Visuel provisoire réduit et placé **sous le compteur**.
- [ ] Déplacement de la fenêtre en glissant la zone **iWD** de la barre supérieure.
- [ ] Bouton **⚙** dans la barre supérieure.
- [ ] Fenêtre d’options secondaire, alignée sur le bord droit de la fenêtre principale et placée au-dessus lorsque l’espace le permet, avec repli compact intégré si les fenêtres secondaires natives sont indisponibles.
- [ ] Repli du panneau sous la fenêtre principale lorsqu’il n’y a pas assez de place au-dessus.
- [ ] Option **Toujours au-dessus**, appliquée à la fenêtre principale et à ses options pendant la session, avec une case cochée au lancement dont l’effet reste à confronter au comportement réel.
- [ ] Réinitialisation compacte conservée dans la fenêtre principale.
- [ ] Compteur, capture, formats de données, trousseau et sauvegarde à 300 secondes inchangés.

## Limites à tester avant de cocher ces éléments

- Le déplacement et le positionnement initial dépendent du gestionnaire de fenêtres. Leur comportement réel doit être consigné sous KDE Wayland, X11 et Windows.
- L’option « Toujours au-dessus » envoie une demande au système. Elle ne garantit pas le résultat sous Wayland, dans tous les gestes de focus ou face à un jeu plein écran. Chaque configuration doit être observée.
- Le panneau d’options utilise une fenêtre native secondaire lorsque la plateforme le permet, avec un repli intégré sinon. L’attachement réel à la fenêtre principale doit être vérifié après déplacement.
- L’option « Toujours au-dessus » est limitée à la session en cours dans cette candidate. Sa persistance entre deux lancements reste une évolution possible.
- Les dimensions sont exprimées en points logiques. Leur conversion en pixels physiques avec la mise à l’échelle de l’écran doit être mesurée.

## Évolutions V1 suivantes

- Conserver le cycle de dix visuels et étudier le changement de visuel toutes les **2 000 clics**, sans modifier les paliers sonores provisoires de 1 000 et 10 000 clics.
- Charger les graphismes définitifs et le son lorsque leurs ressources seront validées.
- Mesurer RAM, CPU, FPS, frame times et latence dans les modes fenêtré, borderless et plein écran.
- Conserver les limites documentées : pas de filtrage fiable des clics injectés sous Linux dans ce prototype, pas de branchement à chaud des souris sous Linux et aucun secret ou sauvegarde réelle dans les paquets.

## Versions ultérieures

- **V2 :** compétition en réseau local avec découverte des instances, progression des autres joueurs, snapshots datés et signés, podium, pseudonymes et anti-triche à concevoir.
- **V3 :** pouvoirs liés aux paliers de 1 000 clics, avec coût, durée, cumul, équilibrage et anti-triche à définir.
